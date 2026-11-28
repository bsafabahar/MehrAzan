use crate::{
    config::Config,
    solar::{self, SLOTS},
};
use chrono::{DateTime, Duration, Utc};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    pub at: DateTime<Utc>,
    pub slot: usize,
    pub reminder: bool,
    pub day: chrono::NaiveDate,
}
pub fn upcoming(now: DateTime<Utc>, c: &Config) -> Vec<Event> {
    let day = now.with_timezone(&c.zone()).date_naive();
    let mut events = Vec::new();
    for delta in -1..=2 {
        let d = day + Duration::days(delta);
        let times = solar::times(d, c);
        for (slot, index) in SLOTS.iter().enumerate() {
            if let Some(at) = times[*index] {
                let s = &c.slots[slot];
                if s.mode == 0 {
                    continue;
                }
                let e = Event {
                    at,
                    slot,
                    reminder: false,
                    day: d,
                };
                events.push(e);
                if s.reminder > 0 {
                    events.push(Event {
                        at: at - Duration::minutes(s.reminder),
                        reminder: true,
                        ..e
                    })
                }
            }
        }
    }
    events.retain(|e| e.at >= now);
    events.sort_by_key(|e| e.at);
    events
}
#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    #[test]
    fn disabled_and_reminder() {
        let mut c = Config::default();
        c.slots[0].mode = 0;
        c.slots[1].reminder = 10;
        let now = Utc.with_ymd_and_hms(2026, 11, 28, 0, 0, 0).unwrap();
        let q = upcoming(now, &c);
        assert!(q.iter().all(|e| e.slot != 0 && e.at >= now));
        let r = q.iter().find(|e| e.reminder).unwrap();
        assert!(q
            .iter()
            .any(|e| !e.reminder && e.at == r.at + Duration::minutes(10) && e.slot == r.slot));
    }
}
