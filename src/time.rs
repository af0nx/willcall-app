//! Just enough date handling for the feeds we read. Times are milliseconds since 1970.
pub fn now() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64) }
/// Days since 1970 of a calendar date.
pub fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let e = y.div_euclid(400);
    let (yoe, mp) = (y - e * 400, (m + 9) % 12);
    e * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + (153 * mp + 2) / 5 + d - 1 - 719468
}
fn ms(date: (i64, i64, i64), time: &str, offset_min: i64) -> Option<i64> {
    let mut t = time.split(':');
    let (h, m) = (t.next()?.parse::<i64>().ok()?, t.next()?.parse::<i64>().ok()?);
    let s: f64 = t.next().map_or(Some(0.0), |x| x.parse().ok())?;
    if !(1..=12).contains(&date.1) || !(1..=31).contains(&date.2) || h > 24 || m > 59 { return None }
    Some(((days(date.0, date.1, date.2) * 1440 + h * 60 + m - offset_min) * 60000) + (s * 1000.0) as i64)
}
fn offset(z: &str) -> Option<i64> {
    match z { "Z" | "GMT" | "UTC" | "UT" => return Some(0), "EST" => return Some(-300), "EDT" => return Some(-240), "PST" => return Some(-480), "PDT" => return Some(-420), _ => {} }
    let sign = match z.as_bytes().first()? { b'+' => 1, b'-' => -1, _ => return None };
    let d: String = z[1..].chars().filter(char::is_ascii_digit).collect();
    if d.len() != 4 { return None }
    Some(sign * (d[..2].parse::<i64>().ok()? * 60 + d[2..].parse::<i64>().ok()?))
}
/// 2026-12-24T00:00:00Z or 2026-12-23T19:00:00-05:00
pub fn iso(s: &str) -> Option<i64> {
    let (d, t) = s.split_once('T')?;
    let mut d = d.split('-').map(|x| x.parse::<i64>().ok());
    let date = (d.next()??, d.next()??, d.next()??);
    let i = t.find(['Z', '+', '-'])?;
    ms(date, &t[..i], offset(&t[i..])?)
}
/// Wed, 23 Dec 2026 16:00:00 GMT
pub fn rfc(s: &str) -> Option<i64> {
    let f: Vec<&str> = s.split_whitespace().collect();
    let f = if f.first()?.ends_with(',') { &f[1..] } else { &f[..] };
    let m = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].iter().position(|m| f.get(1).is_some_and(|x| x.starts_with(m)))? as i64 + 1;
    ms((f.get(2)?.parse().ok()?, m, f.first()?.parse().ok()?), f.get(3)?, offset(f.get(4)?)?)
}

const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
/// A moment on the clocks of New York, which is how American schedules are written.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Et { pub y: i64, pub m: i64, pub d: i64, pub h: i64, pub min: i64, /* 0 is Sunday */ pub wd: i64, /* days since 1970 */ pub n: i64 }
pub fn civil(n: i64) -> (i64, i64, i64) {
    let z = n + 719468;
    let e = z.div_euclid(146097);
    let doe = z - e * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + e * 400 + (m <= 2) as i64, m, doy - (153 * mp + 2) / 5 + 1)
}
fn weekday(n: i64) -> i64 { (n + 4).rem_euclid(7) }
pub fn et(ms: i64) -> Et {
    let y = civil(ms.div_euclid(86_400_000)).0;
    // Summer time: second Sunday of March to first Sunday of November, both at 2 in the morning.
    let sunday = |m: i64, k: i64| { let first = days(y, m, 1); first + (7 - weekday(first)) % 7 + 7 * k };
    let (from, to) = ((sunday(3, 1) * 24 + 7) * 3_600_000, (sunday(11, 0) * 24 + 6) * 3_600_000);
    let t = ms - if ms >= from && ms < to { 4 } else { 5 } * 3_600_000;
    let n = t.div_euclid(86_400_000);
    let (y, m, d) = civil(n);
    let s = t.rem_euclid(86_400_000) / 60_000;
    Et { y, m, d, h: s / 60, min: s % 60, wd: weekday(n), n }
}
/// 7:00 PM
pub fn clock(ms: i64) -> String { let t = et(ms); format!("{}:{:02} {}", (t.h + 11) % 12 + 1, t.min, if t.h < 12 { "AM" } else { "PM" }) }
/// Dec 23
pub fn date(ms: i64) -> String { let t = et(ms); format!("{} {}", MONTHS[t.m as usize - 1], t.d) }
/// As short as it can be without being unclear: 7:00 PM, Tomorrow 7:00 PM, Sat 4:00 PM, Jan 4, 1:00 PM
pub fn when(ms: i64, now: i64) -> String {
    let (t, d) = (et(ms), et(ms).n - et(now).n);
    match d { 0 => clock(ms), 1 => format!("Tomorrow {}", clock(ms)), -1 => format!("Yesterday {}", clock(ms)), 2..=6 => format!("{} {}", DAYS[t.wd as usize], clock(ms)), _ if t.y != et(now).y && !(-60..=60).contains(&d) => format!("{}, {}", date(ms), t.y), _ => format!("{}, {}", date(ms), clock(ms)) }
}
/// 25 min, 3 h 5 min, 2 days
pub fn span(ms: i64) -> String {
    let m = (ms / 60_000).max(0);
    match m { 0 => "less than a minute".into(), 1..=59 => format!("{m} min"), 60..=2879 if m % 60 == 0 || m >= 1440 => format!("{} h", m / 60), 60..=2879 => format!("{} h {} min", m / 60, m % 60), _ => format!("{} days", m / 1440) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_york_clocks() {
        let at = |s: &str| et(iso(s).unwrap());
        let e = at("2026-12-24T00:00:00Z");
        assert_eq!((e.y, e.m, e.d, e.h, e.min, e.wd), (2026, 12, 23, 19, 0, 3));
        // The hour summer time starts and ends in 2026: March 8 and November 1.
        assert_eq!((at("2026-03-08T06:59:00Z").h, at("2026-03-08T07:00:00Z").h), (1, 3));
        assert_eq!((at("2026-11-01T05:59:00Z").h, at("2026-11-01T06:00:00Z").h), (1, 1));
        assert_eq!((at("2024-02-29T12:00:00Z").d, at("2027-01-01T04:00:00Z").y), (29, 2026));
        for n in -30000..60000 { let (y, m, d) = civil(n); assert_eq!(days(y, m, d), n) }
    }
    #[test]
    fn times_read_well() {
        let (now, t) = (iso("2026-12-23T18:00:00Z").unwrap(), |s: &str| iso(s).unwrap());
        let w = |s: &str| when(t(s), now);
        assert_eq!([w("2026-12-24T00:00:00Z"), w("2026-12-24T17:05:00Z"), w("2026-12-26T21:00:00Z"), w("2027-01-04T18:00:00Z"), w("2027-06-04T16:00:00Z"), w("2026-12-23T04:30:00Z")], ["7:00 PM", "Tomorrow 12:05 PM", "Sat 4:00 PM", "Jan 4, 1:00 PM", "Jun 4, 2027", "Yesterday 11:30 PM"].map(String::from));
        assert_eq!([span(20_000), span(25 * 60_000), span(3 * 3_600_000), span(185 * 60_000), span(30 * 3_600_000), span(3 * 86_400_000)], ["less than a minute", "25 min", "3 h", "3 h 5 min", "30 h", "3 days"].map(String::from));
        assert_eq!(clock(t("2026-12-23T05:00:00Z")), "12:00 AM");
    }
    #[test]
    fn dates() {
        assert_eq!(iso("2026-12-24T00:00:00Z"), Some(1798070400000));
        assert_eq!(iso("2026-12-23T19:00:00-05:00"), iso("2026-12-24T00:00:00Z"));
        assert_eq!(iso("2026-12-23T16:48:18.229322836Z"), Some(1798044498229));
        assert_eq!(iso("2024-02-29T12:00:00+00:00"), Some(1709208000000));
        assert_eq!(rfc("Wed, 23 Dec 2026 19:00:00 EST"), Some(1798070400000));
        assert_eq!(rfc("Thu, 24 Dec 2026 00:00:00 +0000"), Some(1798070400000));
        assert!(iso("nonsense").is_none() && rfc("").is_none() && iso("2026-13-01T00:00:00Z").is_none());
    }
}
