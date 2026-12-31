//! Prayer calculations are in UTC. Only the display layer handles civil
//! time zones. See https://praytimes.org/docs/calculation for the solar events.
use crate::date::{Date, DAY};
use serde::{Deserialize, Serialize};

pub const NAMES: [&str; 6] = ["Fajr", "Sunrise", "Dhuhr", "Asr", "Maghrib", "Isha"];
pub const ARABIC: [&str; 6] = ["الفجر", "الشروق", "الظهر", "العصر", "المغرب", "العشاء"];

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Site {
    pub name: String,
    pub region: String,
    pub zone: String,
    pub lat: f64,
    pub lon: f64,
}
impl Site {
    pub fn valid(&self) -> bool {
        !self.name.trim().is_empty()
            && !self.zone.is_empty()
            && self.zone.len() <= 100
            && !self.zone.contains('\0')
            && (-90.0..=90.).contains(&self.lat)
            && (-180.0..=180.).contains(&self.lon)
    }
    pub fn coordinates(input: &str) -> Option<Self> {
        let mut parts = input.split(',').map(str::trim);
        let lat = parts.next()?.parse().ok()?;
        let lon = parts.next()?.parse().ok()?;
        let zone = parts.next()?.to_string();
        if parts.next().is_some() {
            return None;
        }
        let name = zone.rsplit('/').next()?.replace('_', " ");
        let site = Self { name, region: format!("{lat:.4}, {lon:.4}"), zone, lat, lon };
        site.valid().then_some(site)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Method {
    #[default]
    Unset,
    Mwl,
    Isna,
    Egypt,
    Karachi,
    Makkah,
    Morocco,
    Singapore,
    Kuwait,
    Qatar,
    Dubai,
    Tehran,
    Jafari,
    Custom,
}
impl Method {
    pub const ALL: &'static [Self] = &[
        Self::Mwl,
        Self::Isna,
        Self::Egypt,
        Self::Karachi,
        Self::Makkah,
        Self::Morocco,
        Self::Singapore,
        Self::Kuwait,
        Self::Qatar,
        Self::Dubai,
        Self::Tehran,
        Self::Jafari,
        Self::Custom,
    ];
    pub fn title(self) -> &'static str {
        use Method::*;
        match self {
            Unset => "Choose a method",
            Mwl => "Muslim World League",
            Isna => "North America (ISNA)",
            Egypt => "Egyptian Survey",
            Karachi => "Karachi",
            Makkah => "Umm al-Qura, Makkah",
            Morocco => "Morocco",
            Singapore => "Singapore (MUIS)",
            Kuwait => "Kuwait",
            Qatar => "Qatar",
            Dubai => "Dubai",
            Tehran => "University of Tehran",
            Jafari => "Ja‘fari (Qum)",
            Custom => "Custom angles",
        }
    }
}
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Latitude {
    #[default]
    Angle,
    Half,
    Seventh,
    Off,
}
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Display {
    #[default]
    Time,
    Remaining,
    Both,
}
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Language {
    #[default]
    Auto,
    English,
    Arabic,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub site: Site,
    pub method: Method,
    pub hanafi: bool,
    pub latitude: Latitude,
    pub display: Display,
    pub language: Language,
    pub arabic_digits: bool,
    pub sunrise: bool,
    pub alerts: bool,
    pub sound: bool,
    pub lead: u8,
    pub notify: [bool; 6],
    pub adjustment: [i16; 6],
    pub angles: [i16; 2],
    pub ramadan: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            site: Site::default(),
            method: Method::Unset,
            hanafi: false,
            latitude: Latitude::Angle,
            display: Display::Time,
            language: Language::Auto,
            arabic_digits: true,
            sunrise: true,
            alerts: false,
            sound: false,
            lead: 0,
            notify: [true, false, true, true, true, true],
            adjustment: [0; 6],
            angles: [180, 170],
            ramadan: false,
        }
    }
}
impl Settings {
    pub fn ready(&self) -> bool {
        self.site.valid() && self.method != Method::Unset
    }
    pub fn angles(&self) -> (f64, f64) {
        use Method::*;
        match self.method {
            Mwl | Unset => (18., 17.),
            Isna => (15., 15.),
            Egypt => (19.5, 17.5),
            Karachi => (18., 18.),
            Makkah => (18.5, 0.),
            Morocco => (19., 17.),
            Singapore => (20., 18.),
            Kuwait => (18., 17.5),
            Qatar => (18., 0.),
            Dubai => (18.2, 18.2),
            Tehran => (17.7, 14.),
            Jafari => (16., 14.),
            Custom => (self.angles[0].clamp(50, 250) as f64 / 10., self.angles[1].clamp(50, 250) as f64 / 10.),
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Schedule {
    pub date: Date,
    pub utc: [Option<i64>; 6],
    pub estimated: bool,
}

fn sun(jd: f64) -> (f64, f64) {
    // USNO low-precision apparent solar longitude, declination and equation of time.
    let days = jd - 2451545.;
    let anomaly = (357.529 + 0.98560028 * days).rem_euclid(360.).to_radians();
    let mean = (280.459 + 0.98564736 * days).rem_euclid(360.);
    let longitude = (mean + 1.915 * anomaly.sin() + 0.020 * (2. * anomaly).sin()).to_radians();
    let tilt = (23.439 - 0.00000036 * days).to_radians();
    let right = (tilt.cos() * longitude.sin()).atan2(longitude.cos()).to_degrees();
    let dec = (tilt.sin() * longitude.sin()).asin();
    (dec, ((mean - right + 180.).rem_euclid(360.) - 180.) * 4.)
}

struct Solar {
    day: f64,
    lat: f64,
    noon: f64,
}
impl Solar {
    fn event(&self, sign: f64, elevation: impl Fn(f64) -> f64) -> Option<f64> {
        let mut t = self.noon + sign * 360.;
        for _ in 0..3 {
            let (dec, eq) = sun(self.day + t / 1440.);
            let cosine = (elevation(dec).sin() - self.lat.sin() * dec.sin()) / (self.lat.cos() * dec.cos());
            if !(-1.0..=1.).contains(&cosine) {
                return None;
            }
            t = self.noon - eq + sign * 4. * cosine.acos().to_degrees();
        }
        Some(t)
    }
    fn below(&self, angle: f64, sign: f64) -> Option<f64> {
        self.event(sign, |_| -angle.to_radians())
    }
    fn transit(&self) -> f64 {
        self.noon - sun(self.day + self.noon / 1440.).1
    }
    fn nearby(&self, shift: f64) -> Self {
        Self { day: self.day + shift, ..*self }
    }
}

pub fn calculate(cfg: &Settings, date: Date, offset: i64) -> Schedule {
    let mut result = Schedule { date, ..Default::default() };
    if !cfg.ready() {
        return result;
    }
    let longitude = cfg.site.lon * 4.;
    // Choose the solar cycle nearest civil noon, also on the other side
    // of the international date line (e.g. Kiritimati and Samoa).
    let noon = 720. - longitude + 1440. * ((longitude - offset as f64 / 60.) / 1440.).round();
    let mut site = Solar { day: date.days() as f64 + 2440587.5, lat: cfg.site.lat.to_radians(), noon };
    let horizon = 0.833;
    let limit = cfg.latitude != Latitude::Off;
    if limit && (site.below(horizon, -1.).is_none() || site.below(horizon, 1.).is_none()) {
        site.lat = cfg.site.lat.signum() * 48.5_f64.to_radians();
        result.estimated = true;
    }
    let rise = site.below(horizon, -1.);
    let set = site.below(horizon, 1.);
    let (fa, ia) = cfg.angles();
    let mut twilight = |angle: f64, sign: f64, edge: Option<f64>| {
        let direct = site.below(angle, sign);
        if !limit {
            return direct;
        }
        let fraction = match cfg.latitude {
            Latitude::Angle => angle / 60.,
            Latitude::Half => 0.5,
            Latitude::Seventh => 1. / 7.,
            Latitude::Off => unreachable!(),
        };
        let boundary = edge?;
        let other =
            site.nearby(sign).below(horizon, -sign).unwrap_or_else(|| if sign < 0. { set.unwrap_or(boundary) } else { rise.unwrap_or(boundary) });
        let night = 1440. + (other - boundary) * sign;
        let cap = boundary + sign * night.max(0.) * fraction;
        match direct {
            Some(t) if (t - cap) * sign <= 0. => Some(t),
            _ => {
                result.estimated = true;
                Some(cap)
            }
        }
    };
    let fajr = twilight(fa, -1., rise);
    let maghrib = match cfg.method {
        Method::Tehran => site.below(4.5, 1.).or_else(|| if limit { set.map(|s| s + 18.) } else { None }),
        Method::Jafari => site.below(4., 1.).or_else(|| if limit { set.map(|s| s + 16.) } else { None }),
        _ => set,
    };
    let isha = if ia == 0. { maghrib.map(|m| m + if cfg.ramadan { 120. } else { 90. }) } else { twilight(ia, 1., set) };
    let factor = if cfg.hanafi { 2. } else { 1. };
    let asr = site.event(1., |dec| (1. / (factor + (site.lat - dec).abs().tan())).atan());
    let margins = match cfg.method {
        Method::Morocco => [0., -1., 5., 0., 1.8, 0.],
        Method::Dubai => [0., -3., 3., 3., 3., 0.],
        Method::Mwl | Method::Isna | Method::Karachi | Method::Singapore | Method::Egypt => [0., 0., 1., 0., 0., 0.],
        _ => [0.; 6],
    };
    for (i, t) in [fajr, rise, Some(site.transit()), asr, maghrib, isha].into_iter().enumerate() {
        result.utc[i] = t.map(|t| {
            let minute = if cfg.method == Method::Singapore { t.ceil() } else { (t + margins[i]).round() };
            date.days() * DAY + (minute as i64 + cfg.adjustment[i].clamp(-60, 60) as i64) * 60
        })
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cfg(lat: f64, lon: f64, method: Method) -> Settings {
        Settings { site: Site { name: "Test".into(), lat, lon, zone: "Etc/UTC".into(), ..Default::default() }, method, ..Default::default() }
    }
    #[test]
    fn reference_cities() {
        // AlAdhan /v1/timings/21-03-2026, methods 3, 1, 3, 2 and 11.
        // Small differences in rounding and noon margins vary by provider.
        let day = Date::new(2026, 3, 21);
        for (lat, lon, zone, method, hanafi, reference) in [
            (51.5074, -0.1278, 0, Method::Mwl, false, [407, 601, 1208, 1525, 1815, 2002]),
            (24.86, 67.01, 5, Method::Karachi, true, [519, 635, 1239, 1701, 1843, 2000]),
            (-33.87, 151.2, 11, Method::Mwl, false, [535, 659, 1302, 1630, 1906, 2024]),
            (40.71, -74., -4, Method::Isna, false, [542, 658, 1303, 1629, 1909, 2025]),
            (1.35, 103.82, 8, Method::Singapore, false, [552, 709, 1312, 1613, 1915, 2024]),
        ] {
            let mut setting = cfg(lat, lon, method);
            setting.hanafi = hanafi;
            let times = calculate(&setting, day, zone * 3600);
            let diff = std::array::from_fn::<_, 6, _>(|i| {
                let t = reference[i];
                (times.utc[i].unwrap() - day.at(0)) / 60 + zone * 60 - (t / 100 * 60 + t % 100)
            });
            println!("{lat} {method:?} differences in minutes {diff:?}");
            assert!(diff.iter().all(|d| d.abs() <= 2));
        }
    }
    #[test]
    fn polar_days_are_explicitly_estimated() {
        for month in [6, 12] {
            let day = Date::new(2026, month, 21);
            let mut city = cfg(69.65, 18.96, Method::Mwl);
            let s = calculate(&city, day, 7200);
            assert!(s.estimated && s.utc.iter().all(Option::is_some));
            city.latitude = Latitude::Off;
            assert!(calculate(&city, day, 7200).utc[1].is_none());
        }
    }
    #[test]
    fn date_line_and_independent_offsets() {
        let day = Date::new(2026, 1, 1);
        let mut city = cfg(1.87, -157.36, Method::Mwl);
        let clock = |c: &Settings| calculate(c, day, 14 * 3600).utc.map(|v| v.unwrap() + 14 * 3600);
        let times = clock(&city);
        assert!(times.windows(2).all(|w| w[0] < w[1]));
        assert!(times.iter().all(|t| Date::of(*t) == day));
        city.adjustment[0] = 7;
        city.hanafi = true;
        let later = clock(&city);
        assert_eq!(later[0] - times[0], 420);
        assert!(later[3] > times[3]);
        assert_eq!(later[5], times[5]);
    }
    #[test]
    fn no_implicit_site_or_method() {
        assert!(!Settings::default().ready());
        assert!(!cfg(50., 0., Method::Unset).ready());
        assert!(Site::coordinates("90.1, 45, Asia/Dubai").is_none());
        assert!(Site::coordinates("NaN, 45, Asia/Dubai").is_none());
        assert!(Site::coordinates("25.2, 55.27, Asia/Dubai").is_some());
    }
}
