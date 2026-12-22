use super::*;
use crate::icons::Icon;
use media::Command;
mod lyrics;
#[derive(Default)]
pub struct Online {
    input: String,
    city: String,
    changing_city: bool,
    output: String,
    pub local_lyrics: bool,
    lyric_busy: bool,
    lyric_due: Option<Instant>,
    lyric_checked: bool,
    pub pending: Option<Instant>,
    seq: [u64; 3],
    loading: [bool; 3],
    error: [String; 3],
    cities: Vec<Value>,
    forecast: Value,
    updated: i64,
}
impl Online {
    fn accept_response(&mut self, n: usize, id: u64) -> bool {
        if n == 2 {
            self.lyric_busy = false;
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
            self.lyric_due = None;
            self.lyric_checked = false;
        }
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
            p.rect_filled(r, CornerRadius::same(11), CARD);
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
            Self::attribution(ui, false);
            return;
        }
        let has_city = self.state["city"].is_object();
        if has_city && !self.web.changing_city {
            let city = self.state["city"].clone();
            let mut refresh = false;
            widgets::row(ui, 48., |ui| {
                let temp = self.web.forecast["current"]["temperature_2m"].as_f64();
                if let Some(t) = temp {
                    ui.label(strong(format!("{t:.0}°C"), 30., TEXT));
                } else {
                    theme::icon(ui, Icon::CloudSun, 34., ACCENT_TEXT);
                }
                let w = ui.available_width() - 94.;
                let (r, resp) = ui.allocate_exact_size(vec2(w, 42.), Sense::hover());
                let name = city["name"].as_str().unwrap_or("");
                resp.on_hover_text(name);
                let g = widgets::fitted(ui.painter(), name, semi(17.), TEXT, w);
                ui.painter().galley(r.min, g, TEXT);
                let age = (now() - self.web.updated).max(0) / 60;
                let detail = if self.web.updated == 0 {
                    "Five-day forecast".to_owned()
                } else if age == 0 {
                    "Updated just now".into()
                } else {
                    format!("Updated {age} min ago")
                };
                ui.painter().text(
                    r.min + vec2(0., 32.),
                    Align2::LEFT_CENTER,
                    detail,
                    regular(12.),
                    TEXT_2,
                );
                if widgets::fired(
                    &widgets::icon_button(ui, Icon::Search, "Change city", 36.)
                        .on_hover_text("Change city"),
                ) {
                    self.web.changing_city = true;
                    self.web.city.clear();
                    self.web.reset(1);
                    return;
                }
                refresh = widgets::fired(
                    &widgets::icon_button(ui, Icon::Reset, "Refresh forecast", 36.)
                        .on_hover_text("Refresh forecast"),
                );
            });
            if !self.web.changing_city {
                self.refresh_forecast(ui, &city, refresh);
                self.status(ui, 1);
                self.forecast_card(ui);
            }
            Self::attribution(
                ui,
                !self.web.changing_city
                    && self.web.forecast["daily"]["time"]
                        .as_array()
                        .is_some_and(|d| !d.is_empty()),
            );
            return;
        }
        let mut search = false;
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
        Self::attribution(ui, false);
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
                    ("current", "temperature_2m".into()),
                    (
                        "daily",
                        "temperature_2m_max,temperature_2m_min,precipitation_probability_max"
                            .into(),
                    ),
                    ("forecast_days", "5".into()),
                ],
            );
        }
    }
    fn forecast_card(&self, ui: &mut Ui) {
        let days = &self.web.forecast["daily"];
        let Some(dates) = days["time"].as_array().filter(|v| !v.is_empty()) else {
            return;
        };
        let count = dates.len().min(5);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 134.), Sense::hover());
        let p = ui.painter().clone();
        p.rect_filled(r, RADIUS_CARD, CARD);
        let step = r.width() / count as f32;
        let x = |i: usize| r.left() + (i as f32 + 0.5) * step;
        let series = [
            ("temperature_2m_max", ORANGE, -15.),
            ("temperature_2m_min", ACCENT_TEXT, 15.),
        ];
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        for (key, _, _) in series {
            for i in 0..count {
                if let Some(t) = days[key][i].as_f64() {
                    lo = lo.min(t);
                    hi = hi.max(t);
                }
            }
        }
        for (i, date) in dates.iter().take(count).enumerate() {
            let label = date
                .as_str()
                .and_then(|s| s.parse::<NaiveDate>().ok())
                .map(|d| d.format("%a %d").to_string())
                .unwrap_or_default();
            let rain = days["precipitation_probability_max"][i]
                .as_u64()
                .map(|v| format!("{v}%"))
                .unwrap_or_else(|| "N/A".into());
            let hit =
                Rect::from_center_size(pos2(x(i), r.center().y), vec2(step - 6., r.height() - 6.));
            let resp = ui.interact(hit, ui.id().with(("forecast", i)), Sense::hover());
            if resp.hovered() {
                p.rect_filled(hit, 13, CARD_HI);
            }
            let describe = |key: &str| {
                days[key][i]
                    .as_f64()
                    .map(|v| format!("{v:.1}°C"))
                    .unwrap_or_else(|| "N/A".into())
            };
            let info = format!(
                "{label}: high {}, low {}, precipitation {rain}",
                describe(series[0].0),
                describe(series[1].0)
            );
            resp.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &info));
            resp.on_hover_text(info);
            p.text(
                pos2(x(i), r.top() + 16.),
                Align2::CENTER_CENTER,
                label,
                semi(13.),
                TEXT,
            );
            icons::draw(&p, Icon::Drop, pos2(x(i) - 19., r.bottom() - 16.), 13., SKY);
            p.text(
                pos2(x(i) + 6., r.bottom() - 16.),
                Align2::CENTER_CENTER,
                rain,
                regular(12.5),
                TEXT_2,
            );
        }
        for (key, color, offset) in series {
            let mut prev = None;
            for i in 0..count {
                let Some(t) = days[key][i].as_f64() else {
                    prev = None;
                    continue;
                };
                let y = if hi > lo {
                    ((hi - t) / (hi - lo)) as f32
                } else {
                    0.5
                };
                let point = pos2(x(i), r.top() + 48. + 36. * y);
                if let Some(last) = prev {
                    p.line_segment([last, point], Stroke::new(1.6_f32, color));
                }
                p.circle_filled(point, 3.5, color);
                p.text(
                    point + vec2(0., offset),
                    Align2::CENTER_CENTER,
                    format!("{t:.0}°"),
                    semi(13.),
                    color,
                );
                prev = Some(point);
            }
        }
    }
    fn attribution(ui: &mut Ui, legend: bool) {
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
            if legend {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(plain("Precipitation", 12., TEXT_2));
                    theme::icon(ui, Icon::Drop, 13., SKY);
                    ui.add_space(8.);
                    ui.label(strong("Low", 12., ACCENT_TEXT));
                    ui.add_space(8.);
                    ui.label(strong("High", 12., ORANGE));
                });
            }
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
            let left = ((width - gap) * 0.30).round();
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
        let title = &self.track.title;
        let artist = &self.track.artist;
        let album = &self.track.album;
        let playing_now = self.track.playing;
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
        }
    }

    fn transport(&self, ui: &mut Ui) {
        let playing_now = self.track.playing;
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
                .add_enabled_ui(self.track.controls[i], |ui| {
                    if i == 1 {
                        widgets::round_button(ui, icon, label, 48., BLUE_FILL, TEXT)
                    } else {
                        widgets::icon_button(ui, icon, label, 42.)
                    }
                })
                .inner;
            if widgets::fired(&b) {
                let _ = self.player.send(cmd);
            }
        }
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
            .auto_shrink([false, true])
            .show(ui, |ui| {
                if self.lyric_lines.is_empty() {
                    ui.add_space(6.);
                    self.status(ui, 2);
                    ui.add_space(4.);
                    if self.state["autoLyrics"] != true {
                        let notice = "LRCLIB receives song titles and artists. Auto lyrics checks \
                        Spotify and likely YouTube music. Other browser media may match.";
                        ui.label(plain(notice, 13., TEXT_2));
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
                        if !self.web.lyric_busy
                            && widgets::fired(&widgets::button(ui, "Find lyrics", Kind::Plain))
                        {
                            self.state["lyrics"] = json!(true);
                            self.find_lyrics(ui.ctx(), false);
                        }
                    });
                } else {
                    let active = self
                        .lyric_lines
                        .iter()
                        .rposition(|(time, _)| *time >= 0 && *time <= ms);
                    ui.spacing_mut().item_spacing.y = 8.;
                    for (i, (_, line)) in self.lyric_lines.iter().enumerate() {
                        let current = active == Some(i);
                        let rich = if current {
                            strong(line.clone(), 17., TEXT)
                        } else {
                            plain(line.clone(), 14., TEXT_2)
                        };
                        let resp = ui.add(Label::new(rich).wrap());
                        if current && self.track.playing && self.motion {
                            resp.scroll_to_me(Some(Align::Center));
                        }
                    }
                }
            });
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
            CornerRadius::same(9),
            Color32::from_white_alpha((hover * 14.) as u8),
        );
    }
    if resp.has_focus() {
        p.rect_stroke(
            rect.shrink2(vec2(4., 1.)),
            CornerRadius::same(9),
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

#[test]
fn changing_tracks_discards_pending_lyrics() {
    let mut web = Online {
        lyric_busy: true,
        lyric_checked: true,
        ..Default::default()
    };
    let previous = web.seq[2];
    web.reset(2);
    assert!(!web.accept_response(2, previous));
    assert!(!web.lyric_busy && !web.lyric_checked);
    assert!(web.accept_response(2, web.seq[2]));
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
