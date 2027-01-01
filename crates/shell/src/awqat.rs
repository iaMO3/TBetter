//! Native prayer island. Resolve city names only on request. Build a local
//! timetable when a city, calculation setting or civil date changes.
use crate::{
    app::App,
    jobs::{self, Msg},
    state::*,
    ui::{g, Kind, Ui},
    views::topic,
};
use tbetter_core::{
    config::Island,
    date::{minutes, Date},
    prayer::{self, Display, Language, Settings, Site},
    Rect,
};
use tbetter_platform::{util, web};
use std::ffi::c_void;
use windows::Win32::Globalization::*;

pub const NAME: &str = "Prayer times";

/// The Windows clock and the bundled ICU calendar can receive time-zone
/// updates at different times. Match by zone identity, never by today's offset.
enum Zone {
    Local,
    Iana(*mut *mut c_void),
}
impl Drop for Zone {
    fn drop(&mut self) {
        if let Self::Iana(cal) = self {
            unsafe { ucal_close(*cal) }
        }
    }
}
impl Zone {
    fn open(zone: &str) -> Option<Self> {
        use windows::Win32::System::Time::{GetDynamicTimeZoneInformation, DYNAMIC_TIME_ZONE_INFORMATION};
        let mut local = DYNAMIC_TIME_ZONE_INFORMATION::default();
        let key = if unsafe { GetDynamicTimeZoneInformation(&mut local) } == u32::MAX {
            &[][..]
        } else {
            local.TimeZoneKeyName.split(|&ch| ch == 0).next().unwrap_or_default()
        };
        Self::with_local_key(zone, key)
    }
    fn with_local_key(zone: &str, key: &[u16]) -> Option<Self> {
        let id = zone.encode_utf16().collect::<Vec<_>>();
        if id.is_empty() || id.len() > 100 {
            return None;
        }
        let mut status = U_ZERO_ERROR;
        let mut known = 0;
        let mut canonical = [0u16; 128];
        unsafe {
            ucal_getCanonicalTimeZoneID(id.as_ptr(), id.len() as i32, canonical.as_mut_ptr(), 128, &mut known, &mut status);
            if status.0 > 0 || known == 0 {
                return None;
            }
            if !key.is_empty() {
                let mut win = [0u16; 128];
                let mut mapping = U_ZERO_ERROR;
                let n = ucal_getWindowsTimeZoneID(id.as_ptr(), id.len() as i32, win.as_mut_ptr(), win.len() as i32, &mut mapping);
                if mapping.0 <= 0 && n > 0 && win.get(..n as usize) == Some(key) {
                    return Some(Self::Local);
                }
            }
            let cal = ucal_open(id.as_ptr(), id.len() as i32, windows::core::s!("en_US"), UCAL_GREGORIAN, &mut status);
            if cal.is_null() {
                return None;
            }
            let result = Self::Iana(cal);
            (status.0 <= 0).then_some(result)
        }
    }
    fn offset(&self, utc: i64) -> Option<i64> {
        let Self::Iana(cal) = self else {
            // Convert each instant independently, including on a clock-change day.
            return Some(util::to_local(utc) - utc);
        };
        let mut status = U_ZERO_ERROR;
        unsafe {
            ucal_setMillis(*cal, utc as f64 * 1000., &mut status);
            let offset = ucal_get(cal.cast(), UCAL_ZONE_OFFSET, &mut status) + ucal_get(cal.cast(), UCAL_DST_OFFSET, &mut status);
            (status.0 <= 0).then_some(offset as i64 / 1000)
        }
    }
    fn midnight(&self, day: Date) -> Option<i64> {
        let local = day.at(0);
        let mut utc = local;
        for _ in 0..3 {
            utc = local - self.offset(utc)?;
        }
        Some(utc)
    }
}

#[derive(Default, Clone, Copy)]
struct Day {
    schedule: prayer::Schedule,
    local: [Option<i64>; 6],
}
pub struct Table {
    start: i64,
    end: i64,
    days: [Day; 4],
}
impl Table {
    fn build(cfg: &Settings, now: i64) -> Option<Box<Self>> {
        if !cfg.ready() {
            return None;
        }
        let zone = Zone::open(&cfg.site.zone)?;
        let today = Date::of(now + zone.offset(now)?);
        let mut table = Box::new(Self { start: zone.midnight(today)?, end: zone.midnight(today.add(1))?, days: [Day::default(); 4] });
        // Previous day's late Isha, today, tomorrow and the following dawn.
        for (index, day) in table.days.iter_mut().enumerate() {
            let date = today.add(index as i64 - 1);
            let start = zone.midnight(date)?;
            day.schedule = prayer::calculate(cfg, date, zone.offset(start + 43200)?);
            for (i, &utc) in day.schedule.utc.iter().enumerate() {
                if let Some(utc) = utc {
                    day.local[i] = Some(minutes(utc + zone.offset(utc)?));
                }
            }
        }
        Some(table)
    }
    fn next(&self, now: i64, sunrise: bool) -> Option<(usize, usize, i64)> {
        self.days
            .iter()
            .enumerate()
            .flat_map(|(day, d)| {
                d.schedule
                    .utc
                    .iter()
                    .enumerate()
                    .filter_map(move |(i, t)| t.filter(|&time| time > now && (sunrise || i != 1)).map(|time| (day, i, time)))
            })
            .min_by_key(|v| v.2)
    }
}

#[derive(Default)]
pub struct Clock {
    table: Option<Box<Table>>,
    pub now: i64,
    pub day: i8,
    pending: bool,
    pub failed: bool,
    last_minute: i64,
    last_alert: i64,
    title: &'static str,
    value: String,
    pub sites: Vec<Site>,
    pub finding: bool,
}
fn arabic(cfg: &Settings) -> bool {
    cfg.language == Language::Arabic || cfg.language == Language::Auto && tbetter_core::i18n::language_code() == "ar"
}
fn message(cfg: &Settings, key: &'static str) -> &'static str {
    match cfg.language {
        Language::Auto => tbetter_core::i18n::tr(key),
        Language::English => key,
        Language::Arabic => tbetter_core::i18n::find("ar").map_or(key, |locale| locale.text(key)),
    }
}
pub fn names(cfg: &Settings) -> [&'static str; 6] {
    if arabic(cfg) {
        prayer::ARABIC
    } else {
        prayer::NAMES.map(|n| message(cfg, n))
    }
}
fn digits(text: String, cfg: &Settings) -> String {
    if arabic(cfg) && cfg.arabic_digits {
        text.chars().map(|ch| if ch.is_ascii_digit() { char::from_u32(0x660 + (ch as u32 - '0' as u32)).unwrap_or(ch) } else { ch }).collect()
    } else {
        text
    }
}
fn time_label(cfg: &Settings, t: i64, h24: bool) -> String {
    let h = t / 60;
    if cfg.language == Language::Auto && !arabic(cfg) {
        return tbetter_core::date::clock(t, h24);
    }
    let label = if h24 {
        format!("{h}:{:02}", t % 60)
    } else {
        let suffix = match (arabic(cfg), h >= 12) {
            (true, true) => "م",
            (true, false) => "ص",
            (false, true) => "PM",
            (false, false) => "AM",
        };
        format!("{}:{:02} {suffix}", (h + 11) % 12 + 1, t % 60)
    };
    digits(label, cfg)
}
fn calendar_label(st: &State, cfg: &Settings, d: Date) -> String {
    if arabic(cfg) {
        let days = ["الاثنين", "الثلاثاء", "الأربعاء", "الخميس", "الجمعة", "السبت", "الأحد"];
        let months = ["يناير", "فبراير", "مارس", "أبريل", "مايو", "يونيو", "يوليو", "أغسطس", "سبتمبر", "أكتوبر", "نوفمبر", "ديسمبر"];
        digits(format!("{}، {} {}", days[d.weekday()], d.d, months[d.m as usize - 1]), cfg)
    } else if cfg.language == Language::English {
        let days = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
        let months = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
        format!("{}, {} {}", days[d.weekday()], months[d.m as usize - 1], d.d)
    } else {
        st.long_date(d)
    }
}
impl Clock {
    pub fn labels(&self, cfg: &Settings) -> (&str, &str) {
        if self.title.is_empty() {
            return (
                message(cfg, "Prayer"),
                if self.failed {
                    message(cfg, "Check city")
                } else if self.pending {
                    "…"
                } else {
                    message(cfg, "Set up")
                },
            );
        }
        (self.title, &self.value)
    }
    fn fill(&mut self, cfg: &Settings, h24: bool) {
        let Some(table) = &self.table else {
            return;
        };
        let Some((d, i, t)) = table.next(self.now, cfg.sunrise) else {
            self.title = message(cfg, "Prayer");
            self.value = message(cfg, "Unavailable").into();
            return;
        };
        self.title = names(cfg)[i];
        let time = time_label(cfg, table.days[d].local[i].unwrap_or(0), h24);
        let left = (t - self.now + 59) / 60;
        self.value = digits(
            match cfg.display {
                Display::Time => time,
                Display::Remaining => format!("−{}:{:02}", left / 60, left % 60),
                Display::Both => format!("{time} · −{}:{:02}", left / 60, left % 60),
            },
            cfg,
        );
    }
}

fn lookup(q: &str, lang: &str) -> Vec<Site> {
    if let Some(site) = Site::coordinates(q) {
        return Zone::open(&site.zone).map(|_| vec![site]).unwrap_or_default();
    }
    // Never send typed coordinates to a geocoding service.
    if q.starts_with(['-', '+']) || q.chars().next().is_some_and(|v| v.is_ascii_digit()) || q.contains('/') {
        return vec![];
    }

    for name in tbetter_core::feeds::town_names(q) {
        let url = format!("https://geocoding-api.open-meteo.com/v1/search?count=30&language={lang}&name={}", tbetter_core::search::encode(&name));
        let Ok(data) = web::get(&url) else {
            break;
        };
        let sites: Vec<_> = tbetter_core::feeds::located_towns(&data, &name)
            .into_iter()
            .map(|(town, zone)| Site { name: town.name, region: town.region, lat: town.lat, lon: town.lon, zone })
            .filter(Site::valid)
            .take(8)
            .collect();
        if !sites.is_empty() {
            return sites;
        }
    }
    vec![]
}

impl App {
    pub fn prayer_search(&mut self) {
        let q = self.st.draft(Field::PrayerTown).trim().to_owned();
        if q.chars().count() < 2 {
            return;
        }
        let (link, turn) = (self.link.clone(), jobs::PRAYER_CITY.next());
        let lang = match self.st.cfg.prayer.language {
            Language::Arabic => "ar",
            Language::English => "en",
            Language::Auto => tbetter_core::i18n::language_code().split('-').next().unwrap_or("en"),
        };
        util::thread("Prayer city", move || link.send(Msg::PrayerSites(turn, lookup(&q, lang))));
    }
    pub fn choose_prayer_site(&mut self, site: Site) {
        jobs::PRAYER_CITY.next();
        self.cancel(crate::app::Tick::PrayerTowns);
        self.st.awqat.sites.clear();
        self.st.awqat.finding = false;
        self.st.drafts.remove(&Field::PrayerTown);
        self.set_field(None);
        self.set(|c| c.prayer.site = site);
    }

    pub fn reset_prayers(&mut self) {
        jobs::PRAYERS.next();
        let clock = &mut self.st.awqat;
        clock.table = None;
        clock.title = "";
        clock.value.clear();
        clock.pending = false;
        clock.failed = false;
        clock.day = 0;
        self.prayer_tick();
    }

    pub fn prayer_tick(&mut self) {
        if self.st.cfg.bar.zone(Island::Awqat).is_none() || !self.st.cfg.prayer.ready() {
            return;
        }
        let h24 = self.st.h24();
        let cfg = &self.st.cfg.prayer;
        let clock = &mut self.st.awqat;
        clock.now = util::now();
        if clock.table.as_ref().is_none_or(|t| clock.now < t.start || clock.now >= t.end) && !clock.pending {
            let now = clock.now;
            let (link, turn, settings) = (self.link.clone(), jobs::PRAYERS.next(), cfg.clone());
            clock.pending = true;
            util::thread("Prayer times", move || link.send(Msg::Prayers(turn, Table::build(&settings, now))));
        }
        clock.fill(cfg, h24);
        let minute = clock.now.div_euclid(60);
        if minute == clock.last_minute {
            return;
        }
        clock.last_minute = minute;
        let Some(table) = &clock.table else {
            return;
        };
        if !cfg.alerts || minute <= clock.last_alert {
            return;
        }
        for day in &table.days {
            for (i, at) in day.schedule.utc.iter().enumerate() {
                let Some(t) = at else {
                    continue;
                };
                if !cfg.notify[i] {
                    continue;
                }
                let left = t.div_euclid(60) - minute;
                if left != 0 && left != cfg.lead as i64 {
                    continue;
                }
                let title = names(cfg)[i];
                let at = time_label(cfg, day.local[i].unwrap_or(0), h24);
                let body = if left > 0 {
                    format!("{} · {at} · {}", digits(message(cfg, "In {} min").replace("{}", &left.to_string()), cfg), cfg.site.name)
                } else {
                    format!("{at} · {}", cfg.site.name)
                };
                let sound = cfg.sound;
                clock.last_alert = minute;
                if !self.quiet() {
                    if sound {
                        unsafe {
                            let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(windows::Win32::UI::WindowsAndMessaging::MB_ICONASTERISK);
                        }
                    }
                    self.say(title, &body);
                }
                return;
            }
        }
    }
    pub fn prayer_result(&mut self, turn: u64, table: Option<Box<Table>>) {
        if !jobs::PRAYERS.counts(turn) {
            return;
        }
        let h24 = self.st.h24();
        let clock = &mut self.st.awqat;
        clock.failed = table.is_none();
        clock.pending = false;
        clock.table = table;
        clock.now = util::now();
        clock.day = 0;
        clock.fill(&self.st.cfg.prayer, h24);
        self.dirty |= topic::CLOCK | topic::VIEW;
    }
}

pub fn draw(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let cfg = &st.cfg.prayer;
    let clock = &st.awqat;
    let labels = names(cfg);
    let text = |key| message(cfg, key);
    ui.p.mirror(match cfg.language {
        Language::Arabic => true,
        Language::English => false,
        Language::Auto => st.rtl,
    });
    let mut top = a.cut_top(39.);
    ui.icon_button(top.cut_right(34.), g::SETTINGS, text("Prayer settings"), Act::Open(What::Settings(Page::Prayer)));
    ui.icon_button(top.cut_right(36.), g::BELL, text("Toggle prayer alerts"), Act::Set(std::rc::Rc::new(|c| c.prayer.alerts = !c.prayer.alerts)))
        .role = crate::ui::Role::Toggle(cfg.alerts);
    if cfg.alerts {
        ui.p.circle(top.right() + 26., top.cy() - 8., 3., c.accent);
    }
    ui.text(&cfg.site.name, top.cut_top(21.), 17., 600, c.text);
    ui.text(&cfg.site.zone, top, 11.5, 400, c.dim);
    a.cut_top(12.);
    let Some(table) = &clock.table else {
        if clock.pending {
            ui.center(text("Calculating…"), a, 15., 500, c.dim);
        } else {
            ui.button(a.center(208., 40.), Some(g::SETTINGS), text("Set up prayer times"), Kind::Normal, Act::Open(What::Settings(Page::Prayer)));
        }
        return;
    };
    let next = table.next(clock.now, cfg.sunrise);
    let hero = a.cut_top(86.);
    ui.wash(hero, 16., c.accent, 0.075);
    if let Some((day, i, t)) = next {
        let time = time_label(cfg, table.days[day].local[i].unwrap_or(0), st.h24());
        let left = (t - clock.now).max(0);
        let mut body = hero.inset(17., 11.);
        let countdown = body.cut_right(120.);
        ui.text(
            if day > 1 {
                text("Tomorrow")
            } else if i == 1 {
                text("Next event")
            } else {
                text("Next prayer")
            },
            body.cut_top(21.),
            11.,
            600,
            c.accent,
        );
        ui.text(labels[i], body, 24., 600, c.text);
        let mut col = countdown;
        ui.right(&time, col.cut_top(32.), 18., 600, c.text);
        ui.right(&digits(format!("−{}:{:02}:{:02}", left / 3600, left / 60 % 60, left % 60), cfg), col, 13., 500, c.dim);
    } else {
        ui.center(text("No upcoming time available"), hero, 14., 500, c.text);
    }
    let delta = clock.day;
    let idx = (delta + 1) as usize;
    let day = &table.days[idx];
    let mut date = a.cut_top(50.);
    if delta > -1 {
        ui.icon_button(date.cut_left(38.), g::LEFT, text("Previous day"), Act::PrayerDay(delta - 1));
    } else {
        date.cut_left(38.);
    }
    if delta < 1 {
        ui.icon_button(date.cut_right(38.), g::RIGHT, text("Next day"), Act::PrayerDay(delta + 1));
    } else {
        date.cut_right(38.);
    }
    ui.center(&calendar_label(st, cfg, day.schedule.date), date, 13., 600, c.text);
    if delta != 0 {
        ui.spot(date, text("Today"), 10., Act::PrayerDay(0));
    }
    let foot = a.cut_bottom(34.);
    let height = a.h / 6.;
    for (i, name) in labels.iter().enumerate() {
        let mut row = a.cut_top(height).inset(0., 1.5);
        let highlight = next.is_some_and(|(d, n, _)| d == idx && n == i);
        if highlight {
            ui.chosen(row, 10., 0.16);
        }
        let ink = if highlight { c.accent } else { c.text };
        row = row.inset(12., 0.);
        let mark = row.cut_left(18.);
        if highlight {
            ui.p.circle(mark.x + 4., mark.cy(), 3.3, c.accent);
        } else {
            ui.p.circle(mark.x + 4., mark.cy(), 2.2, c.faint);
        }
        let time = day.local[i].map_or_else(|| "—".into(), |v| time_label(cfg, v, st.h24()));
        let right = row.cut_right(102.);
        ui.right(&time, right, 14., 600, ink);
        if cfg.alerts && cfg.notify[i] {
            ui.p.icon(g::BELL, row.cut_right(22.), 12., c.dim);
        }
        ui.text(name, row, 14., if highlight { 600 } else { 500 }, ink);
    }
    let note = if day.schedule.estimated { text("High-latitude estimate · Check locally") } else { text(cfg.method.title()) };
    ui.center(note, foot, 12., 500, c.dim);
}

pub fn demo(st: &mut State, ar: bool) {
    st.cfg.prayer = Settings {
        site: Site { name: "London".into(), region: "England, United Kingdom".into(), zone: "Europe/London".into(), lat: 51.5074, lon: -0.1278 },
        method: prayer::Method::Mwl,
        ..Default::default()
    };
    if ar {
        st.cfg.prayer.language = Language::Arabic;
        st.cfg.prayer.site.name = "لندن".into();
    }
    let now = Date::new(2026, 3, 21).at(13 * 60 + 35);
    st.awqat.now = now;
    st.awqat.table = Table::build(&st.cfg.prayer, now);
    let h24 = st.h24();
    st.awqat.fill(&st.cfg.prayer, h24);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_prayer_language() {
        let mut cfg = Settings { language: Language::Arabic, arabic_digits: true, ..Default::default() };
        assert_eq!(names(&cfg), prayer::ARABIC);
        assert_eq!(message(&cfg, "Prayer times"), "مواقيت الصلاة");
        assert_eq!(time_label(&cfg, 13 * 60 + 5, false), "١:٠٥ م");
        cfg.arabic_digits = false;
        assert_eq!(time_label(&cfg, 13 * 60 + 5, true), "13:05");
        cfg.language = Language::English;
        assert_eq!(names(&cfg), prayer::NAMES);
        assert_eq!(message(&cfg, "Prayer times"), "Prayer times");
        assert_eq!(time_label(&cfg, 13 * 60 + 5, false), "1:05 PM");
    }
    #[test]
    fn world_zones_and_dst() {
        let now = Date::new(2026, 3, 21).at(720);
        for (id, off) in [
            ("Asia/Kathmandu", 345),
            ("Asia/Kolkata", 330),
            ("Africa/Nairobi", 180),
            ("America/New_York", -240),
            ("Australia/Sydney", 660),
            ("Pacific/Kiritimati", 840),
        ] {
            assert_eq!(Zone::with_local_key(id, &[]).unwrap().offset(now), Some(off * 60), "{id}");
        }
        let london = Zone::with_local_key("Europe/London", &[]).unwrap();
        let start = Date::new(2026, 3, 29);
        assert_eq!(london.midnight(start.add(1)).unwrap() - london.midnight(start).unwrap(), 23 * 3600);
        assert!(Zone::open("Invalid/Town").is_none());
    }
    #[test]
    fn local_prayer_zone_uses_windows_rules_only_for_matching_cities() {
        let key = "Morocco Standard Time".encode_utf16().collect::<Vec<_>>();
        let home = Zone::with_local_key("Africa/Casablanca", &key).unwrap();
        assert!(matches!(home, Zone::Local));
        for month in [1, 2, 7] {
            let at = Date::new(2027, month, 15).at(720);
            assert_eq!(home.offset(at), Some(util::to_local(at) - at));
        }
        // Winter offsets can coincide. London must still use its own summer rules.
        let london = Zone::with_local_key("Europe/London", &key).unwrap();
        assert!(matches!(london, Zone::Iana(_)));
        assert_eq!(london.offset(Date::new(2027, 7, 15).at(720)), Some(3600));
        assert!(matches!(Zone::with_local_key("Africa/Casablanca", &[]), Some(Zone::Iana(_))));
    }
    #[test]
    fn casablanca_prayer_labels_and_alerts_share_the_same_instants() {
        let cfg = Settings { site: Site::coordinates("33.57,-7.59,Africa/Casablanca").unwrap(), method: prayer::Method::Morocco, ..Default::default() };
        let now = Date::new(2027, 1, 1).at(720);
        let zone = Zone::open(&cfg.site.zone).unwrap();
        let t = Table::build(&cfg, now).unwrap();
        let today = t.days[1];
        assert_eq!(today.schedule.date, Date::of(now + zone.offset(now).unwrap()));
        assert_eq!(today.schedule.utc, prayer::calculate(&cfg, today.schedule.date, 0).utc);
        for (i, utc) in today.schedule.utc.into_iter().enumerate() {
            let utc = utc.unwrap();
            assert_eq!(today.local[i], Some(minutes(utc + zone.offset(utc).unwrap())));
            assert_eq!(t.next(utc - 1, true), Some((1, i, utc)));
        }
    }
    #[test]
    fn date_rollover_and_next() {
        let cfg = Settings { site: Site::coordinates("51.5074,-0.1278,Europe/London").unwrap(), method: prayer::Method::Mwl, ..Default::default() };
        let now = Date::new(2026, 3, 21).at(12 * 60);
        let t = Table::build(&cfg, now).unwrap();
        let first = t.days[1].schedule.utc[0].unwrap();
        assert_eq!(t.next(first - 1, true).unwrap().1, 0);
        assert_eq!(t.next(first, true).unwrap().1, 1);
        assert_eq!(t.next(first, false).unwrap().1, 2);
        assert_eq!(t.next(t.days[1].schedule.utc[5].unwrap(), true).unwrap().0, 2);
    }
    #[test]
    #[ignore = "live public geocoder"]
    fn geocode_worldwide() {
        for town in ["Jakarta", "Lagos", "Toronto"] {
            let found = lookup(town, "en");
            assert!(found.iter().any(|s| Zone::open(&s.zone).is_some()), "{town}");
            println!("{town} {}", found[0].zone);
        }
    }
}
