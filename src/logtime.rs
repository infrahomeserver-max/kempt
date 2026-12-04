//! Timestamps at the start of log lines: reading them, and finding a time in a (mostly) time-ordered log by binary search.
//! Recognised: `2026-11-27 10:30:15`, `2026-11-27T10:30:15.123Z`, `[2026-11-27 10:30]`, with `-` or `/` between date parts.
//! Lines without a timestamp of their own (stack traces, wrapped text) belong to the timestamped line before them.

/// Sortable key `YYYYMMDDHHMMSSmmm` of the timestamp that starts `line` (after an optional `[`, `(` or spaces),
/// or, failing that, one that sits in the first 64 bytes after a level, host or thread name (`INFO 2026-11-27 10:30:15`).
/// Other layouts: `27/Nov/2026:10:30:15` (nginx, Apache), `Nov 27 10:30:15` (syslog, the year is taken from today),
/// `27.11.2026 10:30:15`, and a Unix time in seconds or milliseconds at the start of the line.
pub fn key(line: &[u8]) -> Option<u64> {
    let mut i = 0;
    while i < line.len() && i < 4 && matches!(line[i], b' ' | b'[' | b'(' | b'\t') {
        i += 1;
    }
    let l = &line[i..];
    if let Some(k) = iso_at(l).or_else(|| other_at(l, true)).or_else(|| dmy_at(l)).or_else(|| mon_at(l)) {
        return Some(k);
    }
    // a timestamp after a short prefix: needs a time part, and must not be glued to a longer number
    let head = &line[..line.len().min(64)];
    for p in 1..head.len() {
        if head[p - 1].is_ascii_digit() || !head[p].is_ascii_digit() {
            continue;
        }
        let r = &head[p..];
        if let Some(k) = iso_at(r).filter(|_| matches!(r.get(10), Some(b'T') | Some(b' ')) && r.get(13) == Some(&b':')).or_else(|| dmy_at(r)).or_else(|| mon_at(r)) {
            return Some(k);
        }
    }
    None
}

fn iso_at(l: &[u8]) -> Option<u64> {
    let d = |p: usize, n: usize| -> Option<u64> {
        let s = l.get(p..p + n)?;
        s.iter().all(u8::is_ascii_digit).then(|| s.iter().fold(0u64, |a, b| a * 10 + (b - b'0') as u64))
    };
    let (y, mo, da) = (d(0, 4)?, d(5, 2)?, d(8, 2)?);
    if !matches!(l.get(4)?, b'-' | b'/') || l.get(7) != l.get(4) || !(1..=12).contains(&mo) || !(1..=31).contains(&da) {
        return None;
    }
    let (mut h, mut mi, mut s, mut ms) = (0, 0, 0, 0);
    if matches!(l.get(10), Some(b'T') | Some(b' ')) {
        if let (Some(hh), Some(mm)) = (d(11, 2), d(14, 2)) {
            if l.get(13) == Some(&b':') && hh < 24 && mm < 60 {
                h = hh;
                mi = mm;
                if l.get(16) == Some(&b':') {
                    if let Some(ss) = d(17, 2) {
                        s = ss.min(60);
                        if matches!(l.get(19), Some(b'.') | Some(b',')) {
                            let f: Vec<u64> = l[20..].iter().take_while(|c| c.is_ascii_digit()).take(3).map(|c| (c - b'0') as u64).collect();
                            ms = f.iter().enumerate().fold(0, |a, (k, v)| a + v * [100, 10, 1][k]);
                        }
                    }
                }
            }
        }
    }
    Some((((((y * 100 + mo) * 100 + da) * 100 + h) * 100 + mi) * 100 + s) * 1000 + ms)
}

fn num(l: &[u8], p: usize, n: usize) -> Option<u64> {
    let s = l.get(p..p + n)?;
    s.iter().all(u8::is_ascii_digit).then(|| s.iter().fold(0u64, |a, b| a * 10 + (b - b'0') as u64))
}

const MONTHS: [&[u8]; 12] = [b"jan", b"feb", b"mar", b"apr", b"may", b"jun", b"jul", b"aug", b"sep", b"oct", b"nov", b"dec"];
fn month(l: &[u8]) -> Option<u64> {
    let m = l.get(..3)?.to_ascii_lowercase();
    MONTHS.iter().position(|x| *x == &m[..]).map(|i| i as u64 + 1)
}

/// `HH:MM[:SS[.fff]]` at `l[0..]` -> (h, m, s, ms, length)
fn clock(l: &[u8]) -> Option<(u64, u64, u64, u64, usize)> {
    let (h, m) = (num(l, 0, 2)?, num(l, 3, 2)?);
    if l.get(2) != Some(&b':') || h > 23 || m > 59 {
        return None;
    }
    let (mut s, mut ms, mut n) = (0, 0, 5);
    if l.get(5) == Some(&b':') {
        if let Some(ss) = num(l, 6, 2) {
            s = ss.min(60);
            n = 8;
            if matches!(l.get(8), Some(b'.') | Some(b',')) {
                let f: Vec<u64> = l[9..].iter().take_while(|c| c.is_ascii_digit()).take(3).map(|c| (c - b'0') as u64).collect();
                ms = f.iter().enumerate().fold(0, |a, (k, v)| a + v * [100, 10, 1][k]);
            }
        }
    }
    Some((h, m, s, ms, n))
}

pub(crate) fn pack(y: u64, mo: u64, d: u64, t: (u64, u64, u64, u64)) -> u64 {
    (((((y * 100 + mo) * 100 + d) * 100 + t.0) * 100 + t.1) * 100 + t.2) * 1000 + t.3
}

/// The current year (UTC), for logs that do not write one (syslog).
fn this_year() -> u64 {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    civil((secs / 86_400) as i64).0
}

/// days since 1970-01-01 -> (year, month, day)
pub(crate) fn civil(z: i64) -> (u64, u64, u64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u64;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u64;
    let y = (yoe + era * 400) as u64 + u64::from(m <= 2);
    (y, m, d)
}

/// `27/Nov/2026:10:30:15`, `Nov 27 10:30:15` (also `Nov  7`), or a Unix time, at the start of `l`.
fn other_at(l: &[u8], unix: bool) -> Option<u64> {
    // nginx / Apache
    if let (Some(d), Some(y)) = (num(l, 0, 2), num(l, 7, 4)) {
        if l.get(2) == Some(&b'/') && l.get(6) == Some(&b'/') && l.get(11) == Some(&b':') && (1..=31).contains(&d) {
            let (mo, c) = (month(&l[3..])?, clock(l.get(12..)?)?);
            return Some(pack(y, mo, d, (c.0, c.1, c.2, c.3)));
        }
    }
    // syslog
    if let Some(mo) = month(l) {
        if l.get(3) == Some(&b' ') {
            let mut p = 4;
            while l.get(p) == Some(&b' ') {
                p += 1;
            }
            let dl = if num(l, p, 2).is_some() { 2 } else { 1 };
            let d = num(l, p, dl)?;
            if l.get(p + dl) == Some(&b' ') && (1..=31).contains(&d) {
                let c = clock(l.get(p + dl + 1..)?)?;
                return Some(pack(this_year(), mo, d, (c.0, c.1, c.2, c.3)));
            }
        }
        return None;
    }
    // Unix seconds (10 digits) or milliseconds (13 digits), alone at the start
    let n = l.iter().take_while(|c| c.is_ascii_digit()).count();
    if unix && (n == 10 || n == 13) && !matches!(l.get(n), Some(c) if c.is_ascii_alphanumeric()) {
        let v = num(l, 0, n)?;
        let (secs, ms) = if n == 13 { (v / 1000, v % 1000) } else { (v, if l.get(n) == Some(&b'.') { num(l, n + 1, 3).unwrap_or(0) } else { 0 }) };
        if (946_684_800..4_102_444_800).contains(&secs) {
            let (y, mo, d) = civil((secs / 86_400) as i64);
            let r = secs % 86_400;
            return Some(pack(y, mo, d, (r / 3600, r / 60 % 60, r % 60, ms)));
        }
    }
    None
}

/// `27.11.2026 10:30:15`, `27-11-2026 10:30`, `27/11/2026 10:30` (day first), or nginx style, after a prefix.
fn dmy_at(l: &[u8]) -> Option<u64> {
    if let (Some(d), Some(mo), Some(y)) = (num(l, 0, 2), num(l, 3, 2), num(l, 6, 4)) {
        if matches!(l.get(2), Some(b'.') | Some(b'-') | Some(b'/')) && l.get(5) == l.get(2) && (1..=31).contains(&d) && (1..=12).contains(&mo) && l.get(10) == Some(&b' ') {
            let c = clock(l.get(11..)?)?;
            return Some(pack(y, mo, d, (c.0, c.1, c.2, c.3)));
        }
    }
    other_at(l, false).filter(|_| num(l, 0, 2).is_some())
}

/// Month written as a word with a time: `2026-Nov-26 10:11:12,123`, `26-Nov-2026 10:11:12` (also with `T`, `/` or `.` between the parts).
fn mon_at(l: &[u8]) -> Option<u64> {
    let sep = |c: Option<&u8>| matches!(c, Some(b'-') | Some(b'/') | Some(b'.') | Some(b' '));
    let (y, mo, d, at) = if let Some(y) = num(l, 0, 4) {
        if !sep(l.get(4)) { return None; }
        let mo = month(l.get(5..)?)?;
        if l.get(8) != l.get(4) { return None; }
        (y, mo, num(l, 9, 2)?, 11)
    } else {
        let d = num(l, 0, 2)?;
        if !sep(l.get(2)) { return None; }
        let mo = month(l.get(3..)?)?;
        if l.get(6) != l.get(2) { return None; }
        (num(l, 7, 4)?, mo, d, 11)
    };
    if !(1..=31).contains(&d) || !(1900..=2999).contains(&y) || !matches!(l.get(at), Some(b' ') | Some(b'T')) {
        return None;
    }
    let c = clock(l.get(at + 1..)?)?;
    Some(pack(y, mo, d, (c.0, c.1, c.2, c.3)))
}

/// What the person typed: `2026-11-27`, `2026-11-27 10:30`, `2026-11-27T10:30:15.5`, or just `10:30` / `10:30:15` (the date of the log).
/// `end` makes a missing part count as its last value (so a range "to 10:30" includes the whole minute).
pub fn parse_target(text: &str, default_date: Option<u64>, end: bool) -> Option<u64> {
    let t = text.trim().replace(['T', ','], " ");
    let mut parts = t.split_whitespace();
    let first = parts.next()?;
    let second = parts.next();
    if parts.next().is_some() {
        return None;
    }
    let (date, time) = if first.contains(':') && second.is_none() { (None, Some(first)) } else { (Some(first), second) };
    let ymd = match date {
        Some(ds) => {
            let n: Vec<u64> = ds.split(['-', '/']).map(|x| x.parse().ok()).collect::<Option<_>>()?;
            if n.len() != 3 || n[0] < 1000 || !(1..=12).contains(&n[1]) || !(1..=31).contains(&n[2]) {
                return None;
            }
            (n[0] * 100 + n[1]) * 100 + n[2]
        }
        None => default_date?,
    };
    let (mut h, mut mi, mut s, mut ms) = if end { (23, 59, 59, 999) } else { (0, 0, 0, 0) };
    if let Some(ts) = time {
        let (main, frac) = ts.split_once('.').unwrap_or((ts, ""));
        let n: Vec<u64> = main.split(':').map(|x| x.parse().ok()).collect::<Option<_>>()?;
        if n.is_empty() || n.len() > 3 || n[0] > 23 || n.get(1).is_some_and(|v| *v > 59) || n.get(2).is_some_and(|v| *v > 59) {
            return None;
        }
        h = n[0];
        mi = n.get(1).copied().unwrap_or(if end { 59 } else { 0 });
        s = n.get(2).copied().unwrap_or(if end { 59 } else { 0 });
        ms = if frac.is_empty() { if end && n.len() == 3 { 999 } else if end { 999 } else { 0 } } else { frac.chars().take(3).collect::<String>().parse::<u64>().ok()? * [100, 10, 1][frac.len().clamp(1, 3) - 1] };
    }
    Some(((((ymd * 100 + h) * 100 + mi) * 100 + s) * 1000) + ms)
}

/// `20261127103015123` as `2026-11-27 10:30:15`.
pub fn show(k: u64) -> String {
    let k = k / 1000;
    let (s, mi, h, d, mo, y) = (k % 100, k / 100 % 100, k / 10_000 % 100, k / 1_000_000 % 100, k / 100_000_000 % 100, k / 10_000_000_000);
    format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{s:02}")
}

/// The key that belongs to line `i`: its own, or that of the nearest timestamped line before it (looking back up to `look` lines).
fn key_of(n: usize, line: &dyn Fn(usize) -> Vec<u8>, i: usize, look: usize) -> Option<(usize, u64)> {
    let _ = n;
    let mut j = i;
    for _ in 0..=look {
        if let Some(k) = key(&line(j)) {
            return Some((j, k));
        }
        if j == 0 {
            break;
        }
        j -= 1;
    }
    None
}

/// First line whose time is at or after `target`, assuming the log is time-ordered. `None` if no line has a timestamp.
pub fn first_at_or_after(n: usize, line: &dyn Fn(usize) -> Vec<u8>, target: u64) -> Option<usize> {
    let (mut lo, mut hi) = (0usize, n);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        match key_of(n, line, mid, 200) {
            Some((_, k)) if k >= target => hi = mid,
            Some(_) => lo = mid + 1,
            None => lo = mid + 1,   // no timestamp nearby: carry on to the right
        }
    }
    // land on a line that has its own timestamp
    let mut i = lo.min(n.saturating_sub(1));
    for _ in 0..200 {
        if i >= n || key(&line(i)).is_some() {
            break;
        }
        i += 1;
    }
    Some(i.min(n.saturating_sub(1)))
}

/// Timestamp of the first and of the last line that has one (searching at most 100 000 lines from each end).
pub fn span(n: usize, line: &dyn Fn(usize) -> Vec<u8>) -> Option<(u64, u64)> {
    let a = (0..n.min(100_000)).find_map(|i| key(&line(i)))?;
    let b = (0..n.min(100_000)).find_map(|i| key(&line(n - 1 - i)))?;
    Some((a.min(b), a.max(b)))   // the first and last timestamps, in time order even if the log is not
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log() -> Vec<Vec<u8>> {
        let mut v = vec![];
        for m in 0..120u64 {
            v.push(format!("2026-11-27 10:{:02}:{:02}.{:03} INFO [x] line {m}", m / 2, (m % 2) * 30, m % 7).into_bytes());
            if m % 10 == 3 {
                v.push(b"    at com.example.Foo(Foo.java:1)".to_vec());
                v.push(b"    at com.example.Bar(Bar.java:2)".to_vec());
            }
        }
        v
    }

    #[test]
    fn month_names_and_numbers_in_text() {
        assert_eq!(key(b"celery | [INFO 2026-Nov-26 10:11:12,123: x]"), Some(20261126101112123));
        assert_eq!(key(b"[2026-Nov-26 10:11:12] INFO x"), Some(20261126101112000));
        assert_eq!(key(b"26-Nov-2026 10:11:12.5 INFO x"), Some(20261126101112500));
        assert_eq!(key(b"INFO:celery:success_history for docno : 1400000699, data"), None);   // a long number in the text is not a time
        assert_eq!(key(b"1400000699 INFO at the start is a Unix time"), Some(20140513170459000));
    }

    #[test]
    fn reads_common_timestamps() {
        assert_eq!(key(b"2026-11-27 10:30:15 x"), Some(20261127103015000));
        assert_eq!(key(b"2026-11-27T10:30:15.5Z x"), Some(20261127103015500));
        assert_eq!(key(b"[2026-11-27 10:30:15,123] x"), Some(20261127103015123));
        assert_eq!(key(b"2026/11/27 10:30 x"), Some(20261127103000000));
        assert_eq!(key(b"2026-11-27 x"), Some(20261127000000000));
        assert_eq!(key(b"    at java.lang.Thread"), None);
        assert_eq!(key(b"2026-13-27 10:30:15"), None);
        assert_eq!(key(b"12345 2026-11-27"), None);
        assert_eq!(key(b""), None);
    }

    #[test]
    fn reads_other_layouts() {
        assert_eq!(key(b"27/Nov/2026:10:30:15 +0000 GET /"), Some(20261127103015000));
        assert_eq!(key(b"10.0.0.1 - - [27/Nov/2026:10:30:15 +0000] \"GET /\""), Some(20261127103015000));   // after an address, as in an access log
        assert_eq!(key(b"INFO 2026-11-27 10:30:15 started"), Some(20261127103015000));
        assert_eq!(key(b"[main] 2026-11-27T10:30:15.250Z started"), Some(20261127103015250));
        assert_eq!(key(b"27.11.2026 10:30:15 x"), Some(20261127103015000));
        assert_eq!(key(b"1796121015 hello"), Some(20261201103015000));
        assert_eq!(key(b"1796121015123 hello"), Some(20261201103015123));
        let y = this_year();
        assert_eq!(key(b"Nov  7 10:30:15 host sshd[1]: x"), Some(pack(y, 11, 7, (10, 30, 15, 0))));
        assert_eq!(key(b"Dec 12 01:02:03 host x"), Some(pack(y, 12, 12, (1, 2, 3, 0))));
        assert_eq!(key(b"November is long"), None);
        assert_eq!(key(b"12345678901234 x"), None);
        assert_eq!(key(b"request id 20261127 took 10:30"), None);
    }

    #[test]
    fn parses_what_people_type() {
        let d = Some(20261127);
        assert_eq!(parse_target("2026-11-27 10:30:15", None, false), Some(20261127103015000));
        assert_eq!(parse_target("2026-11-27T10:30", None, false), Some(20261127103000000));
        assert_eq!(parse_target("10:30", d, false), Some(20261127103000000));
        assert_eq!(parse_target("10:30", d, true), Some(20261127103059999));
        assert_eq!(parse_target("2026-11-27", None, false), Some(20261127000000000));
        assert_eq!(parse_target("2026-11-27", None, true), Some(20261127235959999));
        assert_eq!(parse_target("10:30", None, false), None);
        assert_eq!(parse_target("25:00", d, false), None);
        assert_eq!(parse_target("hello", d, false), None);
        assert_eq!(parse_target("2026-02-30 10:00 extra", d, false), None);
    }

    #[test]
    fn binary_search_finds_the_first_line_and_skips_stack_traces() {
        let l = log();
        let f = |i: usize| l[i].clone();
        // every timestamped line is found by its own time
        for (i, line) in l.iter().enumerate() {
            if let Some(k) = key(line) {
                // times repeat only when equal; the first line with that time must be at or before i
                let got = first_at_or_after(l.len(), &f, k).unwrap();
                assert!(got <= i && key(&l[got]) == Some(k), "line {i}: got {got}");
            }
        }
        // a time between two lines lands on the next timestamped line, never in the middle of a stack trace
        let k = parse_target("10:03:10", Some(20261127), false).unwrap();
        let g = first_at_or_after(l.len(), &f, k).unwrap();
        assert!(key(&l[g]).is_some() && key(&l[g]).unwrap() >= k, "{g}");
        assert!(g == 0 || key(&l[g - 1]).map_or(true, |p| p < k) || key(&l[g - 1]).is_none());
        // after the end: the last line
        assert_eq!(first_at_or_after(l.len(), &f, 99991231235959999), Some(l.len() - 1));
    }

    #[test]
    fn never_panics_on_junk() {
        // a small xorshift generator: deterministic "random" bytes, digits and separators
        let mut x = 0x9E3779B97F4A7C15u64;
        let mut next = move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let alphabet = b"0123456789-/:T .,Z[](\x00\xff\xe2abc";
        for _ in 0..20000 {
            let len = (next() % 40) as usize;
            let line: Vec<u8> = (0..len).map(|_| alphabet[(next() % alphabet.len() as u64) as usize]).collect();
            let _ = key(&line);
            let _ = parse_target(&String::from_utf8_lossy(&line), Some(20261127), next() % 2 == 0);
        }
        // every prefix of a good line
        let good = b"[2026-11-27T10:30:15.123456Z] INFO x";
        for n in 0..=good.len() {
            let _ = key(&good[..n]);
        }
        assert_eq!(first_at_or_after(1, &|_| b"2026-11-27 10:00:00".to_vec(), 20261127100000000), Some(0));
    }

    #[test]
    fn shows_a_key() {
        assert_eq!(show(20261127103015123), "2026-11-27 10:30:15");
    }
}
