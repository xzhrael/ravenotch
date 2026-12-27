use super::*;
use crate::icons::Icon;
use media::Command;
mod lyrics;
type LyricLines = Vec<(i64, String)>;
#[derive(Default)]
pub struct Online {
    input: String,
    city: String,
    changing_city: bool,
    output: String,
    pub local_lyrics: bool,
    lyric_requests: usize,
    lyric_cache: Vec<(lyrics::Song, LyricLines)>,
    lyric_song: Option<lyrics::Song>,
    centered_line: Option<usize>,
    lyric_due: Option<Instant>,
    lyric_checked: bool,
    pub pending: Option<Instant>,
    seq: [u64; 3],
    loading: [bool; 3],
    error: [String; 3],
    cities: Vec<Value>,
    forecast: Value,
    show_daily: bool,
    updated: i64,
}
impl Online {
    fn accept_response(&mut self, n: usize, id: u64) -> bool {
        if n == 2 {
            self.lyric_requests = self.lyric_requests.saturating_sub(1);
        }
        if self.seq[n] != id {
            return false;
        }
        self.loading[n] = false;
        true
    }
    pub fn cancel_city_search(&mut self) -> bool {
        if !self.changing_city {
            return false;
        }
        self.changing_city = false;
        self.cities.clear();
        self.reset(1);
        true
    }
    pub fn reset(&mut self, n: usize) {
        self.seq[n] += 1;
        self.loading[n] = false;
        self.error[n].clear();
        if n == 0 {
            self.output.clear();
            self.pending = None;
        }
        if n == 2 {
            self.lyric_song = None;
            self.centered_line = None;
            self.lyric_due = None;
            self.lyric_checked = false;
        }
    }
    pub fn clear_lyric_cache(&mut self) {
        self.lyric_cache.clear();
    }
    fn cache_lyrics(&mut self, lines: &LyricLines) {
        if let Some(song) = self.lyric_song.take() {
            self.lyric_cache.insert(0, (song, lines.clone()));
            self.lyric_cache.truncate(16);
        }
    }
    fn cached_lyrics(&self, song: &lyrics::Song) -> Option<&LyricLines> {
        self.lyric_cache
            .iter()
            .find(|(key, _)| key == song)
            .map(|(_, lines)| lines)
    }
}
fn http() -> &'static ureq::Agent {
    static AGENT: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(12)))
            .http_status_as_error(false)
            .tls_config(
                ureq::tls::TlsConfig::builder()
                    .provider(ureq::tls::TlsProvider::NativeTls)
                    .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                    .build(),
            )
            .build()
            .new_agent()
    })
}
fn fetch(url: &str, params: &[(&str, String)], agent: &str) -> Result<Value, String> {
    let mut req = http().get(url).header("User-Agent", agent);
    for (k, v) in params {
        req = req.query(*k, v);
    }
    let mut res = req
        .call()
        .map_err(|_| "Connection failed. Check your network and retry.")?;
    if !res.status().is_success() {
        return Err(match res.status().as_u16() {
            404 => "No match. Check the track details or open a local file.".into(),
            429 | 503 => {
                let wait = res
                    .headers()
                    .get("Retry-After")
                    .and_then(|s| s.to_str().ok()?.parse::<i64>().ok())
                    .unwrap_or(60);
                if url.contains("lrclib") {
                    LRC_WAIT.store(
                        now().saturating_add(wait).saturating_add(2),
                        std::sync::atomic::Ordering::Relaxed,
                    );
                }
                format!("Service busy. Retry in {} seconds.", wait.saturating_add(2))
            }
            _ => "Service unavailable. Try again later.".into(),
        });
    }
    let text = res
        .body_mut()
        .read_to_string()
        .map_err(|_| "Download interrupted. Retry.")?;
    serde_json::from_str(&text).map_err(|_| "Unexpected response. Retry later.".into())
}
static LRC_WAIT: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
fn parse_lines(s: &str) -> Vec<(i64, String)> {
    let mut out = vec![];
    for line in s.lines() {
        let mut rest = line.trim_start_matches('\u{feff}');
        let mut times = vec![];
        while let Some((tag, text)) = rest.strip_prefix('[').and_then(|s| s.split_once(']')) {
            let Some((m, sec)) = tag.split_once(':') else {
                break;
            };
            if let (Ok(m), Ok(s)) = (m.parse::<f64>(), sec.parse::<f64>()) {
                times.push(((m * 60. + s) * 1000.).round() as i64);
            }
            rest = text;
        }
        if rest.trim().is_empty() {
            continue;
        }
        if times.is_empty() {
            out.push((-1, rest.into()))
        } else {
            for t in times {
                out.push((t, rest.into()));
            }
        }
    }
    out.sort_by_key(|p| p.0);
    out
}
fn conditions(code: &Value) -> &'static str {
    match code.as_u64() {
        Some(0) => "Clear",
        Some(1) => "Mostly clear",
        Some(2) => "Partly cloudy",
        Some(3) => "Overcast",
        Some(45 | 48) => "Fog",
        Some(51 | 53 | 55) => "Drizzle",
        Some(56 | 57) => "Icy drizzle",
        Some(61) => "Light rain",
        Some(63) => "Rain",
        Some(65) => "Heavy rain",
        Some(66 | 67) => "Freezing rain",
        Some(71 | 73 | 75 | 77) => "Snow",
        Some(80..=82) => "Showers",
        Some(85 | 86) => "Snow showers",
        Some(95) => "Thunderstorms",
        Some(96 | 99) => "Hailstorms",
        _ => "Unavailable",
    }
}
fn city_label(c: &Value) -> String {
    let mut label = c["name"].as_str().unwrap_or("").to_owned();
    if let Some(admin) = c["admin1"].as_str().filter(|s| !s.is_empty()) {
        label.push_str(", ");
        label.push_str(admin);
    }
    if let Some(cc) = c["country_code"].as_str().filter(|s| !s.is_empty()) {
        label.push(' ');
        label.push_str(cc);
    }
    label
}
impl App {
    fn request(&mut self, ui: &Ui, n: usize, url: &'static str, args: Vec<(&'static str, String)>) {
        self.web.reset(n);
        self.web.loading[n] = true;
        let id = self.web.seq[n];
        let tx = self.tx.clone();
        let ctx = ui.ctx().clone();
        std::thread::spawn(move || {
            let result = fetch(url, &args, concat!("Ravenotch/", env!("CARGO_PKG_VERSION")));
            let _ = tx.send(Event::Web(n, id, result));
            ctx.request_repaint();
        });
    }
    pub fn received(&mut self, n: usize, id: u64, result: Result<Value, String>) {
        if !self.web.accept_response(n, id) {
            return;
        }
        let v = match result {
            Ok(v) => v,
            Err(e) => {
                self.web.error[n] = e;
                return;
            }
        };
        match n {
            0 => {
                if v["responseStatus"] == 200 {
                    self.web.output = v["responseData"]["translatedText"]
                        .as_str()
                        .unwrap_or("")
                        .into();
                }
                if self.web.output.is_empty() {
                    self.web.error[0] =
                        "Translation unavailable. Check your daily quota or retry later.".into();
                }
            }
            1 if v["daily"].is_object() => {
                self.web.forecast = v;
                self.web.updated = now();
            }
            1 => {
                self.web.cities = v["results"].as_array().cloned().unwrap_or_default();
                if self.web.cities.is_empty() {
                    self.web.error[1] = "City not found. Try another spelling.".into();
                }
            }
            _ => {
                let lyrics = v["syncedLyrics"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .or(v["plainLyrics"].as_str())
                    .unwrap_or("");
                self.lyric_lines = parse_lines(lyrics);
                if self.lyric_lines.is_empty() {
                    self.web.error[2] = "No lyrics for this recording. Try a local file.".into();
                } else {
                    self.web.cache_lyrics(&self.lyric_lines);
                }
            }
        }
    }
    fn consent(&mut self, ui: &mut Ui, key: &str, text: &str) -> bool {
        if self.state[key] == true {
            return true;
        }
        theme::empty_state(ui, Icon::Lock, "Permission needed", text, 8.);
        ui.add_space(14.);
        ui.vertical_centered(|ui| {
            if widgets::fired(&widgets::button(ui, "Allow access", Kind::Primary)) {
                self.state[key] = json!(true);
            }
        });
        false
    }
    fn status(&self, ui: &mut Ui, n: usize) {
        if self.web.loading[n] {
            ui.add_space(2.);
            widgets::loading(
                ui,
                ["Translating…", "Checking weather…", "Finding lyrics…"][n],
            );
        }
        if !self.web.error[n].is_empty() {
            ui.add_space(4.);
            theme::notice_plain(ui, &self.web.error[n]);
        }
    }
    pub fn translate(&mut self, ui: &mut Ui) {
        if !self.consent(
            ui,
            "translation",
            "After a one-second pause, text here goes to MyMemory for translation. Avoid private information. Anonymous use is limited to 5,000 characters a day.",
        ) {
            return;
        }
        theme::large_title(ui, "Translate");
        ui.add_space(8.);
        let mut rev = self.state["reverse"] == true;
        let mut changed = false;
        let width = ui.available_width();
        let (bar, _) = ui.allocate_exact_size(vec2(width, 36.), Sense::hover());
        let pill_w = ((width - 48.) * 0.5).floor();
        let left = Rect::from_min_size(pos2(bar.left(), bar.top() + 1.), vec2(pill_w, 34.));
        let right = Rect::from_min_size(
            pos2(bar.right() - pill_w, bar.top() + 1.),
            vec2(pill_w, 34.),
        );
        let p = ui.painter().clone();
        for r in [left, right] {
            p.rect_filled(r, 8, CARD);
            p.rect_stroke(
                r,
                8,
                Stroke::new(1_f32, Color32::from_white_alpha(12)),
                StrokeKind::Inside,
            );
        }
        ui.put(
            left,
            Label::new(strong(
                if rev { "Indonesian" } else { "English" },
                13.5,
                TEXT,
            )),
        );
        ui.put(
            right,
            Label::new(strong(
                if rev { "English" } else { "Indonesian" },
                13.5,
                TEXT,
            )),
        );
        if widgets::round_button_at(
            ui,
            Rect::from_center_size(bar.center(), Vec2::splat(34.)),
            Icon::Swap,
            "Swap languages",
            CARD_HI,
            TEXT,
        ) {
            rev = !rev;
            self.state["reverse"] = json!(rev);
            changed = true;
        }
        ui.add_space(10.);
        let resp = widgets::text_area(
            ui,
            "translate-in",
            &mut self.web.input,
            "Enter text",
            width,
            3,
            500,
        );
        changed |= resp.changed();
        ui.add_space(4.);
        let count = self.web.input.len();
        let mut cleared = false;
        let mut again = false;
        widgets::row(ui, 32., |ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(9.);
                ui.label(plain(
                    format!("{count} / 500 bytes"),
                    12.,
                    if count > 500 { RED } else { TEXT_2 },
                ));
                ui.add_space(8.);
                if count > 0 {
                    if widgets::fired(&widgets::button(ui, "Clear", Kind::Plain)) {
                        cleared = true;
                    }
                    if count <= 500
                        && !self.web.loading[0]
                        && self.web.pending.is_none()
                        && widgets::fired(&widgets::button(ui, "Translate again", Kind::Plain))
                    {
                        again = true;
                    }
                }
            });
        });
        if cleared {
            self.web.input.clear();
            self.web.reset(0);
        }
        if again {
            self.web.pending = Some(Instant::now());
        }
        if changed {
            self.web.reset(0);
            if self.web.input.len() > 500 {
                self.web.error[0] = "Shorten the text to 500 bytes.".into();
            } else if !self.web.input.trim().is_empty() {
                self.web.pending = Some(Instant::now());
            }
        }
        if let Some(start) = self.web.pending {
            let wait = Duration::from_secs(1).saturating_sub(start.elapsed());
            if wait.is_zero() {
                self.request(
                    ui,
                    0,
                    "https://api.mymemory.translated.net/get",
                    vec![
                        ("q", self.web.input.clone()),
                        ("langpair", if rev { "id|en" } else { "en|id" }.into()),
                    ],
                );
            } else {
                ui.ctx().request_repaint_after(wait);
            }
        }
        if self.web.loading[0] || !self.web.error[0].is_empty() {
            ui.add_space(6.);
            self.status(ui, 0);
        }
        ui.add_space(10.);
        let mut copy = false;
        widgets::card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(strong("Translation", 12., TEXT_2));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if !self.web.output.is_empty()
                        && widgets::fired(&widgets::button(ui, "Copy translation", Kind::Tinted))
                    {
                        copy = true;
                    }
                });
            });
            ui.add_space(6.);
            if self.web.output.is_empty() {
                ui.label(plain("Translation appears here.", 14.5, TEXT_3));
            } else {
                ui.add(Label::new(plain(self.web.output.clone(), 17., TEXT)).wrap());
            }
        });
        if copy {
            ui.ctx().copy_text(self.web.output.clone());
        }
        ui.add_space(8.);
        ui.label(plain(
            "MyMemory  ·  Anonymous use is limited to 5,000 characters per day",
            11.5,
            TEXT_3,
        ));
    }
    pub fn weather_symbol(&self, p: &Painter, center: Pos2, size: f32) {
        let current = &self.web.forecast["current"];
        let code = current["weather_code"].as_u64();
        if self.state["weather"] == true && self.state["city"].is_object() && code.is_some() {
            icons::weather(p, center, size, code, current["is_day"] != 0);
        } else {
            icons::draw(p, Icon::CloudSun, center, size * 0.7, TEXT_2);
        }
    }
    pub fn weather_summary(&mut self, ui: &Ui) -> (String, String) {
        if self.state["weather"] != true || !self.state["city"].is_object() {
            return ("Choose a city".into(), "Weather".into());
        }
        let city = self.state["city"].clone();
        self.refresh_forecast(ui, &city, false);
        let location = city["name"].as_str().unwrap_or("").to_owned();
        let temp = self.web.forecast["current"]["temperature_2m"]
            .as_f64()
            .map(|v| format!("{v:.0}°C"))
            .unwrap_or_else(|| {
                if self.web.loading[1] {
                    "Loading…".into()
                } else {
                    "Unavailable".into()
                }
            });
        (location, temp)
    }
    pub fn weather(&mut self, ui: &mut Ui) {
        if self.state["weather"] != true {
            widgets::row(ui, 76., |ui| {
                theme::icon(ui, Icon::CloudSun, 50., ACCENT_TEXT);
                let w = ui.available_width() - 135.;
                ui.allocate_ui_with_layout(vec2(w,76.),Layout::top_down(Align::Min),|ui|{
                    ui.label(strong("Five-day forecast",18.,TEXT));
                    ui.label(plain("Open-Meteo receives your city search and coordinates. Its server logs may retain coordinates for up to 90 days.",13.,TEXT_2));
                });
                if widgets::fired(&widgets::button(ui, "Allow access", Kind::Primary)) {
                    self.state["weather"] = json!(true);
                }
            });
            Self::attribution(ui);
            return;
        }
        let has_city = self.state["city"].is_object();
        if has_city && !self.web.changing_city {
            let city = self.state["city"].clone();
            self.refresh_forecast(ui, &city, false);
            self.web
                .forecast_card(ui, city["name"].as_str().unwrap_or_default());
            self.status(ui, 1);
            if self.web.forecast_footer(ui) {
                self.refresh_forecast(ui, &city, true);
            }
            return;
        }
        let mut search = false;
        ui.label(strong(
            if has_city {
                "Change city"
            } else {
                "Choose your city"
            },
            18.,
            TEXT,
        ));
        ui.add_space(6.);
        let avail = ui.available_width();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.;
            let btn_w = if has_city { 132. } else { 86. };
            let resp = widgets::field(
                ui,
                "weather-city",
                &mut self.web.city,
                "Search city",
                (avail - btn_w - 8.).max(120.),
                90,
            );
            if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                search = true;
            }
            if widgets::fired(&widgets::button(ui, "Search", Kind::Secondary)) {
                search = true;
            }
            if has_city
                && widgets::fired(&widgets::icon_button(
                    ui,
                    Icon::Close,
                    "Cancel city search",
                    34.,
                ))
            {
                self.web.cancel_city_search();
                search = false;
            }
        });
        if search && !self.web.city.trim().is_empty() {
            self.web.cities.clear();
            self.request(
                ui,
                1,
                "https://geocoding-api.open-meteo.com/v1/search",
                vec![("name", self.web.city.trim().into()), ("count", "5".into())],
            );
        }
        let cities = self.web.cities.clone();
        if !cities.is_empty() {
            ui.add_space(8.);
            let mut pick: Option<Value> = None;
            widgets::grouped(ui, |ui| {
                for pair in cities.chunks(2) {
                    ui.columns(2, |cols| {
                        for (ui, c) in cols.iter_mut().zip(pair) {
                            let label = city_label(c);
                            if city_row(ui, &label) {
                                pick = Some(json!({
                                    "name": label,
                                    "lat": c["latitude"],
                                    "lon": c["longitude"],
                                }));
                            }
                        }
                    });
                }
            });
            if let Some(city) = pick {
                self.state["city"] = city;
                self.web.changing_city = false;
                self.web.cities.clear();
                self.web.forecast = Value::Null;
                self.web.updated = 0;
                self.web.reset(1);
            }
        }
        if self.web.loading[1] || !self.web.error[1].is_empty() {
            ui.add_space(6.);
            self.status(ui, 1);
        }
        if cities.is_empty() && !self.web.loading[1] && self.web.error[1].is_empty() {
            widgets::row(ui, 46., |ui| {
                theme::icon(ui, Icon::CloudSun, 32., ACCENT_TEXT);
                ui.label(plain(
                    "Choose a city for the five-day forecast.",
                    14.,
                    TEXT_2,
                ));
            });
        }
        Self::attribution(ui);
    }
    fn refresh_forecast(&mut self, ui: &Ui, city: &Value, refresh: bool) {
        let age = (now() - self.web.updated).max(0) as u64;
        ui.ctx()
            .request_repaint_after(Duration::from_secs(60 - age % 60));
        if !self.web.loading[1]
            && !self.web.changing_city
            && self.web.cities.is_empty()
            && ((self.web.error[1].is_empty() && now() - self.web.updated >= 1800) || refresh)
        {
            self.request(
                ui,
                1,
                "https://api.open-meteo.com/v1/forecast",
                vec![
                    ("latitude", city["lat"].to_string()),
                    ("longitude", city["lon"].to_string()),
                    ("timezone", "auto".into()),
                    ("current", "temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code,is_day".into()),
                    ("hourly", "temperature_2m,weather_code,is_day,precipitation_probability".into()),
                    ("forecast_hours", "18".into()),
                    (
                        "daily",
                        "weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,sunrise,sunset,wind_speed_10m_max"
                            .into(),
                    ),
                    ("forecast_days", "5".into()),
                ],
            );
        }
    }
}
impl Online {
    fn forecast_footer(&mut self, ui: &mut Ui) -> bool {
        let mut refresh = false;
        widgets::row(ui, 36., |ui| {
            ui.allocate_ui_with_layout(
                vec2(210., 36.),
                Layout::left_to_right(Align::Center),
                App::attribution,
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                refresh = ui
                    .add_enabled_ui(!self.loading[1], |ui| {
                        widgets::fired(
                            &widgets::icon_button(ui, Icon::Reset, "Refresh forecast", 34.)
                                .on_hover_text("Refresh forecast"),
                        )
                    })
                    .inner;
                if widgets::fired(
                    &widgets::icon_button(ui, Icon::Search, "Change city", 34.)
                        .on_hover_text("Change city"),
                ) {
                    self.changing_city = true;
                    self.city.clear();
                    self.reset(1);
                }
                if self.updated > 0 {
                    let age = (now() - self.updated).max(0) / 60;
                    ui.label(plain(
                        if age == 0 {
                            "Updated just now".into()
                        } else {
                            format!("Updated {age} min ago")
                        },
                        12.,
                        TEXT_3,
                    ));
                }
            });
        });
        refresh
    }

    fn forecast_card(&mut self, ui: &mut Ui, city: &str) {
        let current = &self.forecast["current"];
        let metric = |key: &str, unit: &str| {
            current[key]
                .as_f64()
                .map(|v| format!("{v:.0}{unit}"))
                .unwrap_or_else(|| "N/A".into())
        };
        let (hero, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), 68.), Sense::hover());
        let p = ui.painter();
        let temperature = metric("temperature_2m", "°C");
        let condition = conditions(&current["weather_code"]);
        let feels = format!("Feels like {}", metric("apparent_temperature", "°"));
        let humidity = metric("relative_humidity_2m", "%");
        let wind = metric("wind_speed_10m", " km/h");
        let origin = hero.left_center() + vec2(12., -23.);
        let icon = hero.right_center() - vec2(42., 0.);
        let text_width = if self.updated > 0 {
            let temp = p.text(
                icon - vec2(43., 0.),
                Align2::RIGHT_CENTER,
                &temperature,
                semi(36.),
                TEXT,
            );
            icons::weather(
                p,
                icon,
                54.,
                current["weather_code"].as_u64(),
                current["is_day"] != 0,
            );
            (temp.left() - origin.x - 16.).max(0.)
        } else {
            hero.width() - 24.
        };
        let name = city.split(',').next().unwrap_or(city);
        p.galley(
            origin,
            widgets::fitted(p, name, semi(22.), TEXT, text_width),
            TEXT,
        );
        if self.updated == 0 {
            return;
        }
        let hourly = &self.forecast["hourly"];
        let start = hourly["time"]
            .as_array()
            .and_then(|times| {
                let stamp = current["time"].as_str()?.get(..13)?;
                times
                    .iter()
                    .position(|v| v.as_str().is_some_and(|s| s.starts_with(stamp)))
            })
            .unwrap_or(0);
        let subtitle = hourly["precipitation_probability"][start]
            .as_u64()
            .map(|v| format!("{condition}  ·  Chance of precipitation: {v}%"))
            .unwrap_or_else(|| condition.into());
        p.galley(
            origin + vec2(0., 29.),
            widgets::fitted(p, &subtitle, regular(13.), TEXT_2, text_width),
            TEXT_2,
        );
        let info =
            format!("{city}\n{temperature}, {subtitle}\n{feels}. Humidity {humidity}, wind {wind}");
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &info));
        response.on_hover_text(info);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 126.), Sense::hover());
        let p = ui.painter().clone();
        p.line_segment([r.min, r.right_top()], Stroke::new(1_f32, SEPARATOR));
        let mut switch = ui.new_child(
            UiBuilder::new()
                .max_rect(Rect::from_min_max(
                    pos2(r.right() - 164., r.top() + 7.),
                    pos2(r.right() - 8., r.top() + 35.),
                ))
                .layout(Layout::right_to_left(Align::Center)),
        );
        let mut range = usize::from(self.show_daily);
        if let Some(i) = widgets::segments(
            &mut switch,
            "weather-range",
            &["Hourly", "5 days"],
            &mut range,
            13.,
            7,
        ) {
            self.show_daily = i == 1;
        }
        let daily = self.show_daily;
        let (series, first, limit, title) = if daily {
            (&self.forecast["daily"], 0, 5, "5-day forecast")
        } else {
            (hourly, start, 6, "Hourly forecast")
        };
        p.text(
            r.min + vec2(16., 18.),
            Align2::LEFT_CENTER,
            title,
            semi(13.),
            TEXT_2,
        );
        let times = series["time"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        let available = times.len().saturating_sub(first);
        let stride = if !daily && available >= 16 { 3 } else { 1 };
        let count = available.div_ceil(stride).min(limit);
        if count == 0 {
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                "Forecast unavailable. Try refreshing.",
                regular(14.),
                TEXT,
            );
            return;
        }
        let step = (r.width() - 12.) / count as f32;
        for n in 0..count {
            let i = first + n * stride;
            let stamp = times[i].as_str().unwrap_or_default();
            let label = if daily {
                stamp
                    .parse::<NaiveDate>()
                    .ok()
                    .map(|d| d.format("%a %d").to_string())
            } else {
                stamp
                    .split_once('T')
                    .and_then(|(_, s)| s.get(..5))
                    .map(str::to_owned)
            }
            .unwrap_or_else(|| "N/A".into());
            let value = |key: &str, unit: &str| {
                series[key][i]
                    .as_f64()
                    .map(|v| format!("{v:.0}{unit}"))
                    .unwrap_or_else(|| "N/A".into())
            };
            let code = &series["weather_code"][i];
            let (temp, detail) = if daily {
                let time = |key: &str| {
                    series[key][i]
                        .as_str()
                        .and_then(|s| s.split_once('T')?.1.get(..5))
                        .unwrap_or("N/A")
                };
                (
                    format!(
                        "{} / {}",
                        value("temperature_2m_min", "°"),
                        value("temperature_2m_max", "°")
                    ),
                    format!(
                        "Precipitation {}\nSunrise {} · Sunset {}\nPeak wind {}",
                        value("precipitation_probability_max", "%"),
                        time("sunrise"),
                        time("sunset"),
                        value("wind_speed_10m_max", " km/h")
                    ),
                )
            } else {
                (
                    value("temperature_2m", "°"),
                    format!("Precipitation {}", value("precipitation_probability", "%")),
                )
            };
            let x = r.left() + 6. + step * (n as f32 + 0.5);
            let at = |y| pos2(x, r.top() + y);
            if n > 0 {
                p.line_segment(
                    [
                        at(42.) - vec2(step / 2., 0.),
                        at(112.) - vec2(step / 2., 0.),
                    ],
                    Stroke::new(1_f32, Color32::from_white_alpha(32)),
                );
            }
            p.text(
                at(47.),
                Align2::CENTER_CENTER,
                &label,
                regular(12.5),
                TEXT_2,
            );
            icons::weather(
                &p,
                at(75.),
                30.,
                code.as_u64(),
                daily || series["is_day"][i] != 0,
            );
            p.text(at(104.), Align2::CENTER_CENTER, &temp, semi(15.), TEXT);
            let info = format!("{label} · {} · {temp}\n{detail}", conditions(code));
            let resp = ui.interact(
                Rect::from_center_size(at(77.), vec2(step, 82.)),
                ui.id().with(("forecast", daily, n)),
                Sense::hover(),
            );
            resp.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &info));
            resp.on_hover_text(info);
        }
    }
}
impl App {
    fn attribution(ui: &mut Ui) {
        ui.add_space(2.);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            ui.label(plain("Data", 12., TEXT_3));
            ui.hyperlink_to(
                RichText::new("Open-Meteo")
                    .font(regular(12.))
                    .color(ACCENT_TEXT),
                "https://open-meteo.com/",
            );
            ui.label(plain("·", 12., TEXT_3));
            ui.hyperlink_to(
                RichText::new("CC BY 4.0")
                    .font(regular(12.))
                    .color(ACCENT_TEXT),
                "https://creativecommons.org/licenses/by/4.0/",
            );
        });
    }
    pub fn playing(&mut self, ui: &mut Ui) {
        let old = self.source.clone();
        if self.track.apps.len() > 1 || !self.source.is_empty() {
            let apps = self.track.apps.clone();
            let preview = if self.source.is_empty() {
                "Automatic"
            } else {
                self.source.as_str()
            };
            let current = self.source.clone();
            let mut picked: Option<String> = None;
            ui.horizontal(|ui| {
                ui.label(plain("Player", 13., TEXT_2));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    widgets::select(ui, "player-source", 230., preview, apps.len() + 1, |ui| {
                        if widgets::option(ui, "Automatic", current.is_empty()) {
                            picked = Some(String::new());
                            return true;
                        }
                        for s in &apps {
                            if widgets::option(ui, s, current == *s) {
                                picked = Some(s.clone());
                                return true;
                            }
                        }
                        false
                    });
                });
            });
            if let Some(p) = picked {
                self.source = p;
            }
        }
        if old != self.source {
            let _ = self.player.send(Command::Source(self.source.clone()));
        }
        if !self.track.error.is_empty() {
            ui.add_space(4.);
            theme::notice_plain(ui, &self.track.error);
            ui.add_space(6.);
            if widgets::fired(&widgets::button(ui, "Retry", Kind::Secondary)) {
                let _ = self.player.send(Command::Refresh);
            }
        }
        if self.track.title.is_empty() {
            widgets::row(ui, 68., |ui| {
                theme::tile(ui, Icon::Music, PINK, 48.);
                ui.vertical(|ui| {
                    ui.label(strong("Nothing playing", 17., TEXT));
                    ui.label(plain(
                        "Start a song or video in a compatible player.",
                        13.,
                        TEXT_2,
                    ));
                });
            });
            return;
        }
        let ms = self.track.position_ms
            + if self.track.playing {
                ui.ctx()
                    .request_repaint_after(Duration::from_millis(if self.show_lyrics {
                        250
                    } else {
                        1000
                    }));
                self.last_pos.elapsed().as_millis() as i64
            } else {
                0
            };
        if self.show_lyrics {
            let width = ui.available_width();
            let gap = 16.;
            let left = ((width - gap) * 0.35).round();
            ui.allocate_ui_with_layout(
                vec2(width, 188.),
                Layout::left_to_right(Align::Min),
                |ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    ui.allocate_ui_with_layout(
                        vec2(left, 188.),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 0.;
                            self.player_panel(ui, ms, true);
                        },
                    );
                    ui.allocate_ui_with_layout(
                        vec2(width - left - gap, 188.),
                        Layout::top_down(Align::Min),
                        |ui| {
                            self.lyrics_panel(ui, ms);
                        },
                    );
                },
            );
        } else {
            self.player_panel(ui, ms, false);
        }
    }

    fn player_panel(&mut self, ui: &mut Ui, ms: i64, split: bool) {
        let ctx = ui.ctx().clone();
        let playing_now = self.playback_icon_state();
        let duration = self.track.duration;
        let controls = self.track.controls;
        let anim =
            ctx.animate_value_with_time("track".into(), 1., if self.motion { 0.38 } else { 0. });
        let playing = ctx.animate_bool_with_time_and_easing(
            "playing".into(),
            playing_now,
            if self.motion { 0.28 } else { 0. },
            emath::easing::cubic_out,
        );
        let height = if split { 108. } else { 72. };
        widgets::row(ui, height, |ui| {
            let title = &self.track.title;
            let artist = &self.track.artist;
            let album = &self.track.album;
            ui.multiply_opacity(0.35 + 0.65 * anim);
            let width = ui.available_width() - if split { 0. } else { 156. };
            let (hero, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
            let p = ui.painter().clone();
            let side = (if split { 54. } else { 62. }) + anim * 4. + playing * 4.;
            let center = if split {
                pos2(hero.center().x, hero.top() + 32.)
            } else {
                pos2(hero.left() + 36., hero.center().y)
            };
            let cover_rect = Rect::from_center_size(center, Vec2::splat(side));
            if let Some(cover) = &self.cover {
                let size = cover.size_vec2();
                let uv = Vec2::splat(size.min_elem()) / size;
                Image::new(cover)
                    .uv(Rect::from_center_size(pos2(0.5, 0.5), uv))
                    .corner_radius(14)
                    .paint_at(ui, cover_rect);
                p.rect_stroke(
                    cover_rect,
                    CornerRadius::same(14),
                    Stroke::new(0.7_f32, Color32::from_white_alpha(36)),
                    StrokeKind::Inside,
                );
            } else {
                p.rect_filled(cover_rect, CornerRadius::same(14), CARD_HI);
                icons::draw(&p, Icon::Music, cover_rect.center(), 32., TEXT_2);
            }
            if split {
                response.on_hover_text(
                    [title, artist, album]
                        .into_iter()
                        .filter(|s| !s.is_empty())
                        .map(String::as_str)
                        .collect::<Vec<_>>()
                        .join("\n"),
                );
                let subtitle = if artist.is_empty() { album } else { artist };
                for (text, font, color, y) in [
                    (title, semi(15.), TEXT, 69.),
                    (subtitle, regular(12.5), TEXT_2, 89.),
                ] {
                    let galley = widgets::fitted(&p, text, font, color, width);
                    p.galley(
                        pos2(hero.center().x - galley.size().x * 0.5, hero.top() + y),
                        galley,
                        color,
                    );
                }
                return;
            }
            let text_x = hero.left() + 85.;
            let text_w = (hero.right() - text_x).max(80.);
            let mut y = hero.center().y
                - 11.
                - if artist.is_empty() { 0. } else { 10. }
                - if album.is_empty() { 0. } else { 9. };
            for (text, font, color) in [
                (title.as_str(), semi(18.), TEXT),
                (artist.as_str(), regular(14.), TEXT_2),
                (album.as_str(), regular(12.5), TEXT_2),
            ] {
                if text.is_empty() {
                    continue;
                }
                let galley = widgets::fitted(&p, text, font, color, text_w);
                let h = galley.size().y;
                p.galley(pos2(text_x, y), galley, color);
                y += h + 2.;
            }
            self.transport(ui);
        });
        if duration > 0 {
            let mut pos = ms as f32;
            let max = (duration * 1000) as f32;
            widgets::row(ui, 32., |ui| {
                let label_width = if duration >= 6000 { 54. } else { 40. };
                ui.spacing_mut().item_spacing.x = if split { 2. } else { 8. };
                let full = ui.available_width() - 2. * label_width - if split { 4. } else { 96. };
                let (left, _) = ui.allocate_exact_size(vec2(label_width, 20.), Sense::hover());
                let seek = ui
                    .add_enabled_ui(controls[3], |ui| {
                        widgets::slider(ui, &mut pos, 0., max, full)
                    })
                    .inner;
                if (seek.changed() && !seek.dragged()) || seek.drag_stopped() {
                    let _ = self.player.send(Command::Seek(pos.round() as i64 / 1000));
                }
                let current = (pos / 1000.) as i64;
                let (right, _) = ui.allocate_exact_size(vec2(label_width, 20.), Sense::hover());
                for (rect, label) in [
                    (left, clock(current)),
                    (right, format!("-{}", clock((duration - current).max(0)))),
                ] {
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        label,
                        regular(12.),
                        TEXT_2,
                    );
                }
                if !split {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.lyrics_toggle(ui)
                    });
                }
            });
        }
        if split {
            widgets::row(ui, 48., |ui| {
                let controls_width = 42. * 2. + 48. + 2. * ui.spacing().item_spacing.x;
                ui.add_space((ui.available_width() - controls_width).max(0.) * 0.5);
                self.transport(ui);
            });
        } else if duration <= 0 {
            widgets::row(ui, 32., |ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    self.lyrics_toggle(ui)
                });
            });
        }
    }

    fn lyrics_toggle(&mut self, ui: &mut Ui) {
        if widgets::fired(&widgets::chip(ui, "Lyrics", self.show_lyrics)) {
            self.show_lyrics = !self.show_lyrics;
            self.web.centered_line = None;
        }
    }

    pub fn transport(&mut self, ui: &mut Ui) {
        if let Some(cmd) =
            Self::transport_buttons(ui, self.playback_icon_state(), self.track.controls)
        {
            self.send_transport(ui.ctx(), cmd);
        }
    }
    fn transport_buttons(ui: &mut Ui, playing_now: bool, controls: [bool; 4]) -> Option<Command> {
        let mut clicked = None;
        for (i, (icon, label, cmd)) in [
            (Icon::Previous, "Previous track", Command::Previous),
            (
                if playing_now { Icon::Pause } else { Icon::Play },
                if playing_now { "Pause" } else { "Play" },
                Command::Play,
            ),
            (Icon::Next, "Next track", Command::Next),
        ]
        .into_iter()
        .enumerate()
        {
            let b = ui
                .add_enabled_ui(controls[i], |ui| {
                    if i == 1 {
                        widgets::round_button(ui, icon, label, 48., TEXT, BG)
                    } else {
                        widgets::icon_button(ui, icon, label, 42.)
                    }
                })
                .inner;
            if widgets::fired(&b) {
                clicked = Some(cmd);
            }
        }
        clicked
    }

    fn lyrics_panel(&mut self, ui: &mut Ui, ms: i64) {
        ui.spacing_mut().item_spacing.x = 6.;
        let mut open_file = false;
        ui.horizontal(|ui| {
            self.lyrics_toggle(ui);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::fired(&widgets::button(ui, "Open file", Kind::Plain)) {
                    open_file = true;
                }
            });
        });
        if open_file {
            self.focused = false;
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("Lyrics", &["lrc", "txt"])
                .pick_file()
            {
                self.web.reset(2);
                self.lyric_lines = fs::read_to_string(path)
                    .map(|s| parse_lines(&s))
                    .unwrap_or_default();
                self.web.local_lyrics = !self.lyric_lines.is_empty();
                if self.lyric_lines.is_empty() {
                    self.web.error[2] = "Choose a UTF-8 text or LRC file.".into();
                }
            }
        }
        ScrollArea::vertical()
            .scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden)
            .id_salt(("lyrics-list", self.web.seq[2]))
            .max_height(156.)
            .animated(self.motion)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.lyric_lines.is_empty() {
                    ui.add_space(6.);
                    self.status(ui, 2);
                    ui.add_space(4.);
                    if self.state["autoLyrics"] != true {
                        let notice = "LRCLIB receives song titles and artists. Auto lyrics checks \
                        Spotify and likely YouTube music. Other browser media may match.";
                        ui.label(plain(notice, 13., TEXT_2));
                    } else if self.web.lyric_due.is_some()
                        && !self.web.lyric_checked
                        && self.track.playing
                    {
                        ui.label(plain("Waiting to check LRCLIB…", 13., TEXT_2));
                    } else if !self.web.loading[2] && self.web.error[2].is_empty() {
                        ui.label(plain(
                            "Play a song on Spotify or YouTube, or search for this track manually.",
                            13.,
                            TEXT_2,
                        ));
                    }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.;
                        if self.state["autoLyrics"] != true
                            && widgets::fired(&widgets::button(
                                ui,
                                "Enable auto lyrics",
                                Kind::Primary,
                            ))
                        {
                            self.enable_auto_lyrics();
                            ui.ctx().request_repaint();
                        }
                        if !self.web.loading[2]
                            && widgets::fired(&widgets::button(ui, "Find lyrics", Kind::Plain))
                        {
                            self.state["lyrics"] = json!(true);
                            self.find_lyrics(ui.ctx(), false);
                        }
                    });
                } else {
                    self.web.render_lyrics(ui, &self.lyric_lines, ms);
                }
            });
    }
}

impl Online {
    fn render_lyrics(&mut self, ui: &mut Ui, lines: &[(i64, String)], ms: i64) {
        let end = lines.partition_point(|(time, _)| *time <= ms);
        let active = end.checked_sub(1).filter(|&i| lines[i].0 >= 0);
        let synced = lines.last().is_some_and(|line| line.0 >= 0);
        ui.spacing_mut().item_spacing.y = 11.;
        if synced {
            ui.add_space(64.);
        }
        for (i, (_, line)) in lines.iter().enumerate() {
            let current = active == Some(i);
            let rich = if current {
                strong(line.trim(), 18., TEXT)
            } else if !synced {
                plain(line.trim(), 15., TEXT)
            } else if active.is_some_and(|a| a.abs_diff(i) > 1) {
                plain(line.trim(), 15., TEXT_3)
            } else {
                plain(line.trim(), 15., TEXT_2)
            };
            let resp = ui.add(Label::new(rich).wrap());
            if synced && i == active.unwrap_or(0) && self.centered_line != Some(i) {
                resp.scroll_to_me(Some(Align::Center));
                self.centered_line = Some(i);
            }
        }
        if synced {
            ui.add_space(64.);
        }
    }
}

fn city_row(ui: &mut Ui, label: &str) -> bool {
    let ctx = ui.ctx().clone();
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 40.), Sense::click());
    let key =
        resp.has_focus() && ui.input(|i| i.key_pressed(Key::Space) || i.key_pressed(Key::Enter));
    let clicked = widgets::fired(&resp) || key;
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if resp.clicked() && !key {
        resp.surrender_focus();
    }
    let p = ui.painter().clone();
    let hover = tween(&ctx, resp.id.with("hover"), resp.hovered(), 0.1);
    if hover > 0.01 {
        p.rect_filled(
            rect.shrink2(vec2(4., 1.)),
            RADIUS_BUTTON,
            Color32::from_white_alpha((hover * 14.) as u8),
        );
    }
    if resp.has_focus() {
        p.rect_stroke(
            rect.shrink2(vec2(4., 1.)),
            RADIUS_BUTTON,
            Stroke::new(2_f32, ACCENT),
            StrokeKind::Inside,
        );
    }
    paint_tile(
        &p,
        Rect::from_center_size(pos2(rect.left() + 25., rect.center().y), Vec2::splat(24.)),
        Icon::Search,
        ACCENT,
    );
    let galley = widgets::fitted(&p, label, regular(14.), TEXT, width - 72.);
    p.galley(
        pos2(rect.left() + 46., rect.center().y - galley.size().y * 0.5),
        galley,
        TEXT,
    );
    icons::draw(
        &p,
        Icon::ChevronRight,
        pos2(rect.right() - 18., rect.center().y),
        12.,
        TEXT_3,
    );
    let name = label.to_owned();
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &name));
    clicked
}

#[cfg(test)]
fn click(ctx: &Context, pos: Pos2, mut show: impl FnMut(&mut Ui)) {
    for press in [None, Some(true), Some(false), None] {
        let mut raw = RawInput::default();
        raw.events.push(egui::Event::PointerMoved(pos));
        if let Some(pressed) = press {
            raw.events.push(egui::Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::default(),
            });
        }
        let _ = ctx.run(raw, |ctx| {
            CentralPanel::default().show(ctx, &mut show);
        });
    }
}
#[test]
fn transport_dispatches_one_toggle_per_click() {
    let ctx = Context::default();
    theme::install(&ctx, false);
    let mut playing = false;
    let mut clicks = 0;
    for enabled in [true, false, true] {
        click(&ctx, pos2(80., 30.), |ui| {
            widgets::row(ui, 48., |ui| {
                if let Some(cmd) = App::transport_buttons(ui, playing, [enabled; 4]) {
                    assert!(matches!(cmd, Command::Play));
                    playing = !playing;
                    clicks += 1;
                }
            });
        });
    }
    assert_eq!(clicks, 2);
    assert!(!playing);
}

#[test]
fn changing_tracks_discards_pending_lyrics() {
    let mut web = Online {
        lyric_requests: 1,
        lyric_checked: true,
        ..Default::default()
    };
    let previous = web.seq[2];
    web.reset(2);
    web.lyric_requests += 1;
    web.loading[2] = true;
    assert!(!web.accept_response(2, previous));
    assert!(web.loading[2] && !web.lyric_checked);
    assert_eq!(web.lyric_requests, 1);
    assert!(web.accept_response(2, web.seq[2]));
    assert_eq!(web.lyric_requests, 0);
}

#[test]
fn forecast_handles_partial_data_and_flat_temperatures() {
    let ctx = Context::default();
    theme::install(&ctx, false);
    let mut web = Online {
        forecast: json!({
            "current":{"time":"2026-12-27T23:15","temperature_2m":-12,"weather_code":95,"wind_speed_10m":120},
            "hourly":{
                "time":["2026-12-27T23:00","2026-12-28T00:00","2026-12-28T01:00","2026-12-28T02:00","2026-12-28T03:00","2026-12-28T04:00"],
                "temperature_2m":[-12,-12,null,-12,-12,-12],
                "weather_code":[0,1,3,45,61,95],
                "is_day":[0,0,0,0,0,0]
            },
            "daily":{
                "time":["2026-12-27","2026-12-28","2026-12-29","2026-12-30","2026-12-31"],
                "temperature_2m_max":[-12,-12,null,-12,-12],
                "temperature_2m_min":[-12,-12,-12,-12,-12],
                "weather_code":[95,0,66,85,null],
                "precipitation_probability_max":[100,0,null,45,1]
            }
        }),
        updated: now(),
        ..Default::default()
    };
    let _ = ctx.run(RawInput::default(), |_| {});
    let width = |label: &str| -> f32 {
        let g = ctx.fonts_mut(|f| f.layout_no_wrap(label.to_owned(), semi(12.5), TEXT));
        (g.size().x + 13.).max(38.).round()
    };
    let (hourly, daily_w) = (width("Hourly"), width("5 days"));
    let right = 8. + 550. - 8.;
    for daily in [true, false] {
        let x = if daily {
            right - daily_w * 0.5
        } else {
            right - hourly - daily_w - 4. + 2. + hourly * 0.5
        };
        click(&ctx, pos2(x, 8. + 68. + 7. + 14.), |ui| {
            let card = ui.allocate_ui(vec2(550., 0.), |ui| {
                web.forecast_card(ui, "Jakarta, Indonesia");
                web.forecast_footer(ui);
            });
            assert!(card.response.rect.width() <= 550.);
            assert!((230.0..257.).contains(&card.response.rect.height()));
        });
        assert_eq!(web.show_daily, daily);
    }
    assert_eq!(conditions(&Value::Null), "Unavailable");
    assert_eq!(conditions(&json!(95)), "Thunderstorms");
}

#[test]
fn reduced_motion_still_follows_lyrics_after_seek() {
    let ctx = Context::default();
    theme::install(&ctx, false);
    let mut web = Online::default();
    let lines: LyricLines = (0..20).map(|i| (i * 1000, format!("Line {i}"))).collect();
    for (ms, expected) in [(15000, 15), (2000, 2), (19000, 19)] {
        let mut offset = 0.;
        let _ = ctx.run(RawInput::default(), |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                let area = ScrollArea::vertical()
                    .animated(false)
                    .max_height(156.)
                    .show(ui, |ui| web.render_lyrics(ui, &lines, ms));
                offset = area.state.offset.y;
            });
        });
        assert_eq!(web.centered_line, Some(expected));
        assert_eq!(offset > 200., expected > 10);
    }
}
#[test]
fn synced() {
    assert_eq!(
        parse_lines("[00:10.25][00:01.20]Hello\n[00:02.00]Test"),
        vec![
            (1200, "Hello".into()),
            (2000, "Test".into()),
            (10250, "Hello".into())
        ]
    );
}
#[test]
fn plain_text() {
    assert_eq!(
        parse_lines("\u{feff}Line one\r\nLine two"),
        vec![(-1, "Line one".into()), (-1, "Line two".into())]
    );
}
#[test]
#[ignore = "Sends public test data to the weather and translation services"]
fn services() {
    let agent = concat!("Ravenotch/", env!("CARGO_PKG_VERSION"));
    let city = fetch(
        "https://geocoding-api.open-meteo.com/v1/search",
        &[("name", "Jakarta".into())],
        agent,
    )
    .unwrap();
    assert!(city["results"][0]["latitude"].is_number());
    let forecast = fetch(
        "https://api.open-meteo.com/v1/forecast",
        &[
            ("latitude", "-6.2".into()),
            ("longitude", "106.8".into()),
            ("daily", "temperature_2m_max".into()),
            ("forecast_days", "5".into()),
        ],
        agent,
    )
    .unwrap();
    assert_eq!(forecast["daily"]["time"].as_array().unwrap().len(), 5);
    let translation = fetch(
        "https://api.mymemory.translated.net/get",
        &[("q", "Good morning".into()), ("langpair", "en|id".into())],
        agent,
    )
    .unwrap();
    assert_eq!(translation["responseStatus"], 200);
    assert!(translation["responseData"]["translatedText"].is_string());
}
