use super::*;
use std::sync::atomic::Ordering;

const CLIENT: &str = concat!(
    "Ravenotch v",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/xzhrael/ravenotch)"
);

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Song {
    title: String,
    artist: String,
    album: String,
    duration: i64,
}

fn key(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn clean_title(title: &str) -> &str {
    let mut title = title.trim();
    while title.ends_with([')', ']']) {
        let Some(i) = title.rfind(['(', '[']) else {
            break;
        };
        let tag = key(&title[i..]);
        if !matches!(
            tag.as_str(),
            "officialmusicvideo"
                | "officialvideo"
                | "officialaudio"
                | "officiallyricvideo"
                | "officiallyricsvideo"
                | "lyricvideo"
                | "lyricsvideo"
                | "musicvideo"
                | "audio"
                | "lyrics"
                | "lyric"
                | "lirik"
                | "videoklipresmi"
                | "hd"
                | "4k"
                | "mv"
                | "officialmv"
                | "visualizer"
                | "officialvisualizer"
        ) {
            break;
        }
        title = title[..i].trim_end();
    }
    title
}

impl Song {
    fn from_track(t: &media::Track, automatic: bool) -> Option<Self> {
        let source = t.source.to_lowercase();
        let spotify = source.contains("spotify");
        let youtube = source.contains("youtube");
        let browser = [
            "chrome",
            "msedge",
            "microsoftedge",
            "firefox",
            "brave",
            "opera",
            "vivaldi",
            "arc.exe",
        ]
        .iter()
        .any(|s| source.contains(s));
        let mut artist = t.artist.trim();
        let mut title = t.title.trim();
        if !spotify && (youtube || browser) {
            let original = title;
            title = clean_title(title);
            let channel = artist.to_ascii_lowercase();
            let topic = channel.ends_with(" - topic");
            let vevo = channel.ends_with("vevo");
            let parts = [" - ", " – ", " — ", " | "]
                .iter()
                .find_map(|sep| title.split_once(sep));
            let removed = &original[title.len()..];
            let music = topic
                || vevo
                || !matches!(key(removed).as_str(), "" | "hd" | "4k" | "hd4k" | "4khd")
                || t.album.eq_ignore_ascii_case("YouTube Music")
                || parts.is_some_and(|(a, _)| !artist.is_empty() && key(a) == key(artist));
            if automatic
                && !music
                && !source.contains("youtubemusic")
                && !source.contains("youtube music")
            {
                return None;
            }
            if topic {
                artist = artist[..artist.len() - 8].trim_end();
            }
            if vevo {
                artist = artist[..artist.len() - 4].trim_end();
            }
            if let Some((a, b)) = parts {
                if !topic || key(a) == key(artist) {
                    artist = a.trim();
                    title = b.trim();
                }
            }
        } else if automatic && !spotify {
            return None;
        }
        if key(title).is_empty()
            || key(artist).is_empty()
            || title.len() > 256
            || artist.len() > 160
            || (automatic
                && (t.duration > 1200
                    || (1..30).contains(&t.duration)
                    || title.contains("://")
                    || artist.contains("://")))
        {
            return None;
        }
        Some(Self {
            title: title.into(),
            artist: artist.into(),
            album: t.album.clone(),
            duration: t.duration,
        })
    }

    fn best(&self, items: &[Value]) -> Option<Value> {
        let title = key(&self.title);
        let artist = key(&self.artist);
        let album = key(&self.album);
        items
            .iter()
            .filter_map(|v| {
                if key(clean_title(v["trackName"].as_str()?)) != title || v["instrumental"] == true
                {
                    return None;
                }
                let candidate = v["artistName"].as_str()?;
                let exact = key(candidate) == artist;
                if !exact
                    && !self
                        .artist
                        .split([',', ';'])
                        .any(|s| key(s) == key(candidate))
                    && !candidate.split([',', ';']).any(|s| key(s) == artist)
                {
                    return None;
                }
                let duration = v["duration"].as_f64().unwrap_or(0.).round() as i64;
                let delta = if self.duration > 0 && duration > 0 {
                    self.duration.abs_diff(duration)
                } else {
                    3
                };
                if delta > 15 {
                    return None;
                }
                let synced = v["syncedLyrics"]
                    .as_str()
                    .is_some_and(|s| s.trim_start().starts_with('['));
                if !synced
                    && !v["plainLyrics"]
                        .as_str()
                        .is_some_and(|s| !s.trim().is_empty())
                {
                    return None;
                }
                let same_album =
                    !album.is_empty() && key(v["albumName"].as_str().unwrap_or_default()) == album;
                let score = i32::from(exact) * 10
                    + i32::from(same_album) * 5
                    + i32::from(synced && delta <= 3) * 20
                    - delta as i32 * 2;
                Some((score, v, delta))
            })
            .max_by_key(|(score, _, _)| *score)
            .map(|(_, v, delta)| {
                let mut result =
                    json!({"syncedLyrics":v["syncedLyrics"],"plainLyrics":v["plainLyrics"]});
                if delta > 3 {
                    if result["plainLyrics"]
                        .as_str()
                        .is_none_or(|s| s.trim().is_empty())
                    {
                        result["plainLyrics"] = json!(parse_lines(
                            result["syncedLyrics"].as_str().unwrap_or_default()
                        )
                        .into_iter()
                        .map(|(_, s)| s)
                        .collect::<Vec<_>>()
                        .join("\n"));
                    }
                    result["syncedLyrics"] = Value::Null;
                }
                result
            })
    }

    fn lookup(&self) -> Result<Value, String> {
        let primary = self
            .artist
            .split([',', ';'])
            .next()
            .unwrap_or(&self.artist)
            .trim();
        let args = [
            ("track_name", self.title.clone()),
            ("artist_name", primary.to_owned()),
        ];
        let data = fetch("https://lrclib.net/api/search", &args, CLIENT)?;
        self.best(data.as_array().map(Vec::as_slice).unwrap_or_default())
            .ok_or_else(|| "No matching lyrics. Try a local LRC or text file.".into())
    }
}

impl App {
    pub fn enable_auto_lyrics(&mut self) {
        self.state["lyrics"] = json!(true);
        self.state["autoLyrics"] = json!(true);
        self.web.lyric_checked = false;
        self.show_lyrics = true;
    }
    pub fn auto_lyrics(&mut self, ctx: &Context) {
        if self.state["lyrics"] != true
            || self.state["autoLyrics"] != true
            || !self.track.playing
            || self.web.local_lyrics
            || self.web.lyric_checked
            || self.web.loading[2]
            || !self.lyric_lines.is_empty()
        {
            return;
        }
        self.find_lyrics(ctx, true);
    }

    pub(super) fn find_lyrics(&mut self, ctx: &Context, automatic: bool) {
        if self.web.loading[2] || self.state["lyrics"] != true {
            return;
        }
        self.web.lyric_checked = true;
        let Some(song) = Song::from_track(&self.track, automatic) else {
            if !automatic {
                self.web.error[2] = "The player needs to share a title and artist.".into();
            }
            return;
        };
        if let Some(lines) = self.web.cached_lyrics(&song) {
            self.lyric_lines.clone_from(lines);
            self.web.error[2].clear();
            return;
        }
        let wait = LRC_WAIT.load(Ordering::Relaxed).saturating_sub(now());
        let busy = self.web.lyric_requests >= 2;
        if automatic {
            let start = Instant::now();
            let due = *self
                .web
                .lyric_due
                .get_or_insert(start + Duration::from_millis(150));
            if due > start || busy || wait > 0 {
                self.web.lyric_checked = false;
                if !busy {
                    ctx.request_repaint_after(if wait > 0 {
                        Duration::from_millis(500)
                    } else {
                        due - start
                    });
                }
                return;
            }
        }
        if busy || wait > 0 {
            self.web.error[2] = "Please wait before retrying LRCLIB.".into();
            return;
        }
        self.web.error[2].clear();
        self.web.loading[2] = true;
        self.web.lyric_requests += 1;
        self.web.lyric_song = Some(song.clone());
        let id = self.web.seq[2];
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        LRC_WAIT.fetch_max(now() + 2, Ordering::Relaxed);
        std::thread::spawn(move || {
            let result = song.lookup();
            let _ = tx.send(Event::Web(2, id, result));
            ctx.request_repaint();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn track(source: &str, title: &str, artist: &str) -> media::Track {
        media::Track {
            source: source.into(),
            title: title.into(),
            artist: artist.into(),
            duration: 233,
            playing: true,
            ..Default::default()
        }
    }

    #[test]
    fn cache_is_session_only_and_distinguishes_recordings() {
        let mut web = Online::default();
        let song = Song::from_track(&track("Spotify", "First Light", "Aster"), true).unwrap();
        let lines = parse_lines("[00:01]Test");
        web.lyric_song = Some(song.clone());
        web.cache_lyrics(&lines);
        web.reset(2);
        assert_eq!(web.cached_lyrics(&song), Some(&lines));
        let mut other = song.clone();
        other.duration += 20;
        assert!(web.cached_lyrics(&other).is_none());
        web.clear_lyric_cache();
        assert!(web.cached_lyrics(&song).is_none());
    }

    #[test]
    fn music_metadata_only() {
        let expected = Song::from_track(
            &track("SpotifyAB.SpotifyMusic_xyz!Spotify", "First Light", "Aster"),
            true,
        )
        .unwrap();
        for (source, title, artist) in [
            (
                "chrome.exe",
                "Aster - First Light (Official Music Video)",
                "Some Label",
            ),
            ("msedge.exe", "First Light", "Aster - Topic"),
            ("YouTube Music", "First Light", "Aster"),
            ("firefox.exe", "First Light [Lyrics]", "AsterVEVO"),
            ("Chrome", "Aster - First Light", "Aster"),
        ] {
            assert_eq!(
                Song::from_track(&track(source, title, artist), true).as_ref(),
                Some(&expected)
            );
        }
        for (source, title, artist) in [
            ("Chrome", "An ordinary video", "Aster"),
            ("Chrome", "Travel guide [4K]", "Some channel"),
            ("Chrome", "Tutorial - Part one", "Some channel"),
            ("VLC", "Private (Official Audio)", "Aster"),
            ("Spotify.exe", "Advertisement", ""),
        ] {
            assert!(Song::from_track(&track(source, title, artist), true).is_none());
        }
    }

    #[test]
    fn rank_and_avoid_incorrect_timing() {
        let song = Song::from_track(&track("Spotify.exe", "First Light", "Aster"), true).unwrap();
        let mut records = vec![
            json!({"artistName":"Other","trackName":"First Light","duration":233,"syncedLyrics":"[00:03]Other"}),
            json!({"artistName":"Aster","trackName":"First Light (Live)","duration":233,"syncedLyrics":"[00:03]Live"}),
            json!({"artistName":"Aster","trackName":"First Light","duration":281,"plainLyrics":"Too long"}),
        ];
        assert!(song.best(&records).is_none());
        records.push(json!({"artistName":"Aster","trackName":"First Light","duration":244,"syncedLyrics":"[00:03]Text"}));
        let plain = song.best(&records).unwrap();
        assert_eq!(plain["plainLyrics"], "Text");
        assert!(plain["syncedLyrics"].is_null());
        records.push(json!({"artistName":"Aster","trackName":"First Light","duration":233,"plainLyrics":"Text"}));
        records.push(json!({"artistName":"Aster","trackName":"First Light","duration":232,"syncedLyrics":"[00:04]Text"}));
        assert_eq!(song.best(&records).unwrap()["syncedLyrics"], "[00:04]Text");
    }

    #[test]
    #[ignore = "Queries LRCLIB with public example metadata"]
    fn live_example() {
        let t = track(
            "Chrome",
            "Borislav Slavov - I Want to Live (Official Audio)",
            "Soundtrack",
        );
        let result = Song::from_track(&t, true).unwrap().lookup().unwrap();
        assert!(parse_lines(result["syncedLyrics"].as_str().unwrap())
            .iter()
            .any(|(time, _)| *time > 0));
    }
}
