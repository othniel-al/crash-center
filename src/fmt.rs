//! Format tampilan berbahasa Indonesia.

use chrono::{DateTime, Datelike, Local, NaiveDate, TimeZone, Timelike};

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
];

/// `Hari ini, 08:42` · `Kemarin, 21:10` · `13 Des, 18:02` · `3 Nov 2025, 10:00`
pub fn format_when<Tz: TimeZone>(dt: &DateTime<Tz>, today: NaiveDate) -> String {
    let d = dt.date_naive();
    let hm = format!("{:02}:{:02}", dt.hour(), dt.minute());
    if d == today {
        format!("Hari ini, {hm}")
    } else if today.pred_opt() == Some(d) {
        format!("Kemarin, {hm}")
    } else if d.year() == today.year() {
        format!("{} {}, {hm}", d.day(), MONTHS[d.month0() as usize])
    } else {
        format!("{} {} {}, {hm}", d.day(), MONTHS[d.month0() as usize], d.year())
    }
}

pub fn format_ts(ts: i64) -> String {
    match Local.timestamp_opt(ts, 0).single() {
        Some(dt) => format_when(&dt, Local::now().date_naive()),
        None => "—".into(),
    }
}

/// `1_234_000_000` → `"1,2 GB"`
pub fn format_size(bytes: u64) -> String {
    let b = bytes as f64;
    if bytes >= 100_000_000 {
        format!("{:.1} GB", b / 1e9).replace('.', ",")
    } else if bytes >= 1_000_000 {
        format!("{:.0} MB", b / 1e6)
    } else {
        format!("{:.0} KB", b / 1e3)
    }
}

pub fn format_uptime(secs: u64) -> String {
    let (d, h, m) = (secs / 86_400, secs % 86_400 / 3_600, secs % 3_600 / 60);
    if d > 0 {
        format!("{d} hari {h} jam")
    } else if h > 0 {
        format!("{h} jam {m} mnt")
    } else {
        format!("{m} mnt")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    #[test]
    fn when_labels() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 15).unwrap();
        let at = |y, m, d| Utc.with_ymd_and_hms(y, m, d, 8, 42, 0).unwrap();
        assert_eq!(format_when(&at(2026, 12, 15), today), "Hari ini, 08:42");
        assert_eq!(format_when(&at(2026, 12, 14), today), "Kemarin, 08:42");
        assert_eq!(format_when(&at(2026, 12, 3), today), "3 Des, 08:42");
        assert_eq!(format_when(&at(2025, 5, 3), today), "3 Mei 2025, 08:42");
    }

    #[test]
    fn sizes_and_uptime() {
        assert_eq!(format_size(12_400_000_000), "12,4 GB");
        assert_eq!(format_size(52_000_000), "52 MB");
        assert_eq!(format_uptime(3 * 86_400 + 4 * 3_600), "3 hari 4 jam");
        assert_eq!(format_uptime(5_400), "1 jam 30 mnt");
        assert_eq!(format_uptime(600), "10 mnt");
    }
}
