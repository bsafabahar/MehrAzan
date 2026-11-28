use chrono::{Datelike, Days, NaiveDate};

const NOWRUZ: [u32; 402] = include!("nowruz.in");
pub const MONTHS: [&str; 12] = [
    "فروردین",
    "اردیبهشت",
    "خرداد",
    "تیر",
    "مرداد",
    "شهریور",
    "مهر",
    "آبان",
    "آذر",
    "دی",
    "بهمن",
    "اسفند",
];
const WEEK: [&str; 7] = [
    "دوشنبه",
    "سه‌شنبه",
    "چهارشنبه",
    "پنجشنبه",
    "جمعه",
    "شنبه",
    "یکشنبه",
];
pub fn digits(text: impl ToString) -> String {
    text.to_string()
        .chars()
        .map(|c| {
            if c.is_ascii_digit() {
                char::from_u32('۰' as u32 + c as u32 - '0' as u32).unwrap()
            } else {
                c
            }
        })
        .collect()
}
pub fn start(year: i32) -> Option<NaiveDate> {
    NaiveDate::from_ymd_opt(year + 621, 3, *NOWRUZ.get((year - 1200) as usize)?)
}
pub fn parts(date: NaiveDate) -> Option<(i32, u32, u32)> {
    let mut y = date.year() - 621;
    if date < start(y)? {
        y -= 1;
    }
    if !(1200..=1600).contains(&y) {
        return None;
    }
    let n = (date - start(y)?).num_days() as u32;
    let (m, d) = if n < 186 {
        (n / 31, n % 31)
    } else {
        (6 + (n - 186) / 30, (n - 186) % 30)
    };
    Some((y, m + 1, d + 1))
}
pub fn first(year: i32, month: u32) -> Option<NaiveDate> {
    if !(1..=12).contains(&month) {
        return None;
    }
    let months = month - 1;
    start(year)?.checked_add_days(Days::new(
        (months.min(6) * 31 + months.saturating_sub(6) * 30) as u64,
    ))
}
pub fn label(d: NaiveDate) -> String {
    match parts(d) {
        Some((y, m, n)) => digits(format!(
            "{} {} {} {}",
            WEEK[d.weekday().num_days_from_monday() as usize],
            n,
            MONTHS[m as usize - 1],
            y
        )),
        None => d.to_string(),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn leap_boundary() {
        for (d, p) in [
            ((2025, 3, 20), (1403, 12, 30)),
            ((2025, 3, 21), (1404, 1, 1)),
            ((2026, 3, 21), (1405, 1, 1)),
        ] {
            assert_eq!(
                parts(NaiveDate::from_ymd_opt(d.0, d.1, d.2).unwrap()),
                Some(p)
            );
        }
    }
    #[test]
    fn roundtrip() {
        for y in 1200..1601 {
            for m in 1..13 {
                assert_eq!(parts(first(y, m).unwrap()), Some((y, m, 1)));
            }
        }
    }
}
