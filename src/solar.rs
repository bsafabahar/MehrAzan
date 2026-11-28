use crate::config::Config;
use chrono::{DateTime, Duration, NaiveDate, TimeZone, Utc};
pub const NAMES: [&str; 6] = [
    "اذان صبح",
    "طلوع آفتاب",
    "اذان ظهر",
    "غروب آفتاب",
    "اذان مغرب",
    "نیمه‌شب شرعی",
];
pub const SLOTS: [usize; 3] = [0, 2, 4];
type Instant = DateTime<Utc>;

// Apparent solar longitude, obliquity and right ascension at a trial UTC instant.
fn position(julian: f64) -> (f64, f64) {
    let d = julian - 2451545.0;
    let anomaly = (357.529 + 0.98560028 * d).to_radians();
    let mean = (280.459 + 0.98564736 * d).rem_euclid(360.0);
    let longitude = (mean + 1.915 * anomaly.sin() + 0.020 * (2.0 * anomaly).sin()).to_radians();
    let obliquity = (23.439 - 0.00000036 * d).to_radians();
    let ra = (obliquity.cos() * longitude.sin())
        .atan2(longitude.cos())
        .to_degrees();
    let equation = ((mean - ra + 180.0).rem_euclid(360.0) - 180.0) / 15.0;
    ((obliquity.sin() * longitude.sin()).asin(), equation)
}
fn event(day: NaiveDate, c: &Config, altitude: f64, side: i32) -> Option<Instant> {
    // Anchor the astronomy day to local noon, including offsets across the date line.
    let local_noon = c
        .zone()
        .from_local_datetime(&day.and_hms_opt(12, 0, 0)?)
        .earliest()?
        .with_timezone(&Utc);
    let base = local_noon.date_naive().and_hms_opt(0, 0, 0)?.and_utc();
    let jd = 2440587.5 + base.timestamp() as f64 / 86400.0;
    let noon = 12.0 - c.lon / 15.0;
    let noon =
        noon + 24.0 * ((((local_noon - base).num_seconds() as f64 / 3600.0) - noon) / 24.0).round();
    let mut h = noon;
    let lat = c.lat.to_radians();
    for _ in 0..4 {
        let (dec, eq) = position(jd + h / 24.0);
        h = noon - eq;
        if side != 0 {
            let cos_h =
                (altitude.to_radians().sin() - lat.sin() * dec.sin()) / (lat.cos() * dec.cos());
            if !(-1.0..=1.0).contains(&cos_h) {
                return None;
            }
            h += side as f64 * cos_h.acos().to_degrees() / 15.0;
        }
    }
    Some(base + Duration::seconds((h * 3600.0).round() as i64))
}
pub fn times(day: NaiveDate, c: &Config) -> [Option<Instant>; 6] {
    let sunset = event(day, c, -0.833, 1);
    let midnight = sunset
        .zip(day.succ_opt().and_then(|d| event(d, c, -17.7, -1)))
        .map(|(s, f)| s + (f - s) / 2);
    let mut values = [
        event(day, c, -17.7, -1),
        event(day, c, -0.833, -1),
        event(day, c, 0.0, 0),
        sunset,
        event(day, c, -4.5, 1),
        midnight,
    ];
    for (t, offset) in values.iter_mut().zip(c.adjust) {
        *t = t.map(|v| {
            DateTime::from_timestamp((v.timestamp() + 30).div_euclid(60) * 60 + offset * 60, 0)
                .unwrap()
        });
    }
    values
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tehran_equinox() {
        let c = Config::default();
        let t = times(NaiveDate::from_ymd_opt(2025, 3, 21).unwrap(), &c);
        let local = t.map(|x| {
            x.unwrap()
                .with_timezone(&c.zone())
                .format("%H:%M")
                .to_string()
        });
        assert!(
            (local[0].as_str() >= "04:39") && (local[0].as_str() <= "04:49"),
            "{local:?}"
        );
        assert!(t[0] < t[1] && t[1] < t[2] && t[2] < t[3] && t[3] < t[4] && t[4] < t[5]);
    }
    #[test]
    fn polar_summer() {
        let c = Config {
            lat: 80.0,
            ..Config::default()
        };
        assert!(times(NaiveDate::from_ymd_opt(2025, 6, 21).unwrap(), &c)[0].is_none());
    }
}
#[cfg(test)]
#[test]
fn city_reference_minutes() {
    use chrono::{NaiveTime, Timelike};
    // Published Mihrab Methods Tehran test vectors, using each sheet's own coordinates.
    let cases = [
        (
            "2025-03-21",
            35.699,
            51.421,
            ["04:43", "06:07", "12:11", "18:35"],
        ),
        (
            "2025-11-19",
            35.699,
            51.421,
            ["05:17", "06:44", "11:50", "17:15"],
        ),
        (
            "2026-07-20",
            35.699,
            51.421,
            ["03:22", "05:03", "12:11", "19:38"],
        ),
        (
            "2027-03-20",
            35.699,
            51.421,
            ["04:45", "06:09", "12:12", "18:34"],
        ),
        (
            "2025-03-21",
            38.069,
            46.291,
            ["05:00", "06:27", "12:32", "18:56"],
        ),
        (
            "2025-11-19",
            38.069,
            46.291,
            ["05:40", "07:10", "12:10", "17:30"],
        ),
        (
            "2026-07-20",
            38.069,
            46.291,
            ["03:31", "05:18", "12:31", "20:06"],
        ),
        (
            "2027-03-20",
            38.069,
            46.291,
            ["05:03", "06:29", "12:32", "18:55"],
        ),
        (
            "2025-03-21",
            27.177,
            56.281,
            ["04:32", "05:48", "11:52", "18:13"],
        ),
        (
            "2025-11-19",
            27.177,
            56.281,
            ["04:49", "06:08", "11:30", "17:10"],
        ),
        (
            "2026-07-20",
            27.177,
            56.281,
            ["03:35", "05:02", "11:51", "18:58"],
        ),
        (
            "2027-03-20",
            27.177,
            56.281,
            ["04:33", "05:49", "11:52", "18:12"],
        ),
    ];
    for (date, lat, lon, reference) in cases {
        let config = Config {
            lat,
            lon,
            ..Config::default()
        };
        let dt = NaiveDate::parse_from_str(date, "%Y-%m-%d").unwrap();
        let calculated = times(dt, &config);
        for (index, expected) in [0, 1, 2, 4].into_iter().zip(reference) {
            let actual = calculated[index]
                .unwrap()
                .with_timezone(&config.zone())
                .time();
            let want = NaiveTime::parse_from_str(expected, "%H:%M").unwrap();
            let error = (actual.num_seconds_from_midnight() as i32
                - want.num_seconds_from_midnight() as i32)
                .abs();
            assert!(
                error <= 60,
                "{date} at {lat},{lon} {}: {actual} expected {expected}",
                NAMES[index]
            );
        }
    }
}
