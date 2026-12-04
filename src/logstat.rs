//! Log overview: how many errors, warnings and other lines there are over time (a histogram you can click),
//! and which messages repeat the most. Read on demand, never stored.

use crate::logtime;
use std::collections::HashMap;

/// 1 error, 2 warning, 3 info, 4 debug / trace, 0 none found.
pub fn level(line: &[u8]) -> u8 {
    let head = &line[..line.len().min(160)];
    // 1) an upper-case level word: ERROR, WARN, INFO ...
    let mut i = 0;
    while i < head.len() {
        if head[i].is_ascii_alphabetic() && (i == 0 || !head[i - 1].is_ascii_alphanumeric()) {
            let mut j = i;
            while j < head.len() && head[j].is_ascii_alphanumeric() {
                j += 1;
            }
            if let Some(l) = word_level(&head[i..j], true) {
                return l;
            }
            i = j;
        } else {
            i += 1;
        }
    }
    // 2) key=value or "level":"value" in any case
    let low: Vec<u8> = head.to_ascii_lowercase();
    if let Some(p) = low.windows(5).position(|w| w == b"level") {
        let rest = &low[p + 5..];
        let s = rest.iter().position(|c| c.is_ascii_alphabetic()).unwrap_or(rest.len());
        if s < 5 {
            let e = rest[s..].iter().position(|c| !c.is_ascii_alphanumeric()).map_or(rest.len(), |x| x + s);
            if let Some(l) = word_level(&rest[s..e], false) {
                return l;
            }
        }
    }
    0
}

fn word_level(w: &[u8], upper_only: bool) -> Option<u8> {
    if upper_only && w.iter().any(|c| c.is_ascii_lowercase()) {
        return None;
    }
    let w = w.to_ascii_uppercase();
    Some(match &w[..] {
        b"ERROR" | b"ERR" | b"FATAL" | b"CRITICAL" | b"SEVERE" | b"PANIC" | b"EXCEPTION" => 1,
        b"WARN" | b"WARNING" => 2,
        b"INFO" | b"NOTICE" => 3,
        b"DEBUG" | b"TRACE" | b"VERBOSE" => 4,
        _ => return None,
    })
}

/// seconds since 1970 for a `YYYYMMDDHHMMSSmmm` key (UTC, no leap seconds)
pub fn secs(key: u64) -> i64 {
    let k = key / 1000;
    let (s, mi, h, d, mo, y) = (k % 100, k / 100 % 100, k / 10_000 % 100, k / 1_000_000 % 100, k / 100_000_000 % 100, k / 10_000_000_000);
    let (y, m) = (y as i64 - i64::from(mo <= 2), mo as i64);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    days * 86_400 + h as i64 * 3600 + mi as i64 * 60 + s as i64
}

pub fn key_of_secs(s: i64) -> u64 {
    let (y, mo, d) = logtime::civil(s.div_euclid(86_400));
    let r = s.rem_euclid(86_400) as u64;
    logtime::pack(y, mo, d, (r / 3600, r / 60 % 60, r % 60, 0))
}

/// A message with its numbers, ids and hex strings blanked, so "timeout after 31 ms" and "timeout after 502 ms" count together.
pub fn normalise(line: &[u8]) -> String {
    let s = String::from_utf8_lossy(&line[..line.len().min(240)]);
    let mut out = String::with_capacity(s.len());
    let mut tok = String::new();
    let flush = |tok: &mut String, out: &mut String| {
        if tok.is_empty() {
            return;
        }
        if tok.chars().all(|c| c.is_ascii_digit()) {
            if !out.ends_with('#') {
                out.push('#');
            }
        } else if tok.len() >= 8 && tok.chars().all(|c| c.is_ascii_hexdigit()) {
            out.push_str("<id>");
        } else {
            out.push_str(tok);
        }
        tok.clear();
    };
    for c in s.chars() {
        if c.is_alphanumeric() || c == '_' {
            tok.push(c);
        } else {
            flush(&mut tok, &mut out);
            out.push(c);
        }
    }
    flush(&mut tok, &mut out);
    out.trim().to_string()
}

#[derive(Clone, Debug, Default)]
pub struct Bucket {
    pub line: usize,
    pub at: i64,
    pub c: [u32; 5], // other, error, warn, info, debug
}

#[derive(Clone, Debug)]
pub struct Top {
    pub sample: String,
    pub count: u64,
    pub first: usize,
    pub last: usize,
    pub level: u8,
}

#[derive(Debug, Default)]
pub struct Overview {
    pub timed: bool,
    pub span: Option<(u64, u64)>,
    pub buckets: Vec<Bucket>,
    pub totals: [u64; 5],
    pub untimed: u64,
    pub top: Vec<Top>,
    pub top_err: Vec<Top>,
    pub capped: bool,
}

const MAX_KEYS: usize = 60_000;

pub fn overview<'a>(n: usize, line: impl Fn(usize) -> &'a [u8], buckets: usize) -> Overview {
    let buckets = buckets.clamp(10, 200);
    let mut span = logtime::span(n, &|i| line(i).to_vec());
    if span.is_some() {
        // only a few lines carry a time (a log that mixes formats, or mostly wrapped text): every line is counted by its position instead
        let step = (n / 4000).max(1);
        let (mut seen, mut timed) = (0u32, 0u32);
        for i in (0..n).step_by(step) {
            let l = line(i);
            if l.iter().all(u8::is_ascii_whitespace) {
                continue;
            }
            seen += 1;
            timed += u32::from(logtime::key(l).is_some());
        }
        if seen > 0 && timed * 2 < seen {
            span = None;
        }
    }
    let mut o = Overview { timed: span.is_some(), span, ..Default::default() };
    let (t0, width) = match span {
        Some((a, b)) => (secs(a), (secs(b) - secs(a) + 1).max(1)),
        None => (0, n.max(1) as i64),
    };
    o.buckets = (0..buckets).map(|k| Bucket { at: t0 + width * k as i64 / buckets as i64, ..Default::default() }).collect();
    let mut seen: HashMap<String, Top> = HashMap::new();
    let mut last_b = 0usize;
    for i in 0..n {
        let l = line(i);
        if l.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        let key = if o.timed { logtime::key(l) } else { None };
        if o.timed && key.is_none() {
            o.untimed += 1;   // a continuation (stack trace ...): belongs to the line before it
            continue;
        }
        let b = match key {
            Some(k) => (((secs(k) - t0).clamp(0, width - 1)) * buckets as i64 / width) as usize,
            None => ((i as i64 * buckets as i64 / width) as usize).min(buckets - 1),
        };
        last_b = b.min(buckets - 1);
        let lv = level(l) as usize;
        let bk = &mut o.buckets[last_b];
        if bk.c.iter().all(|x| *x == 0) {
            bk.line = i;
        }
        bk.c[lv] += 1;
        o.totals[lv] += 1;
        let k = normalise(l);
        if let Some(t) = seen.get_mut(&k) {
            t.count += 1;
            t.last = i;
        } else if seen.len() < MAX_KEYS {
            seen.insert(k, Top { sample: String::from_utf8_lossy(&l[..l.len().min(220)]).into_owned(), count: 1, first: i, last: i, level: lv as u8 });
        } else {
            o.capped = true;
        }
    }
    let _ = last_b;
    // a bucket nobody wrote to still needs a place to jump to: the next bucket that has lines
    let mut next = None;
    for b in o.buckets.iter_mut().rev() {
        if b.c.iter().all(|x| *x == 0) {
            if let Some(nl) = next {
                b.line = nl;
            }
        } else {
            next = Some(b.line);
        }
    }
    let mut all: Vec<Top> = seen.into_values().collect();
    all.sort_by(|a, b| b.count.cmp(&a.count).then(a.first.cmp(&b.first)));
    o.top_err = all.iter().filter(|t| t.level == 1 || t.level == 2).take(30).cloned().collect();
    all.truncate(30);
    o.top = all;
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels() {
        assert_eq!(level(b"2026-11-27 10:00:00 ERROR boom"), 1);
        assert_eq!(level(b"2026-11-27 10:00:00 [WARN] slow"), 2);
        assert_eq!(level(b"2026-11-27 10:00:00 INFO ok"), 3);
        assert_eq!(level(b"2026-11-27 10:00:00 DEBUG x"), 4);
        assert_eq!(level(br#"{"ts":"2026-11-27T10:00:00Z","level":"error","msg":"x"}"#), 1);
        assert_eq!(level(b"ts=2026-11-27 level=warn msg=slow"), 2);
        assert_eq!(level(b"2026-11-27 10:00:00 no level here, an error is a word"), 0);
        assert_eq!(level(b"Fatal"), 0);   // only upper-case words count outside level=
    }

    #[test]
    fn seconds_round_trip() {
        let k = 20261127103015000;
        assert_eq!(key_of_secs(secs(k)), k / 1000 * 1000);
        assert_eq!(secs(20261127103016000) - secs(k), 1);
        assert_eq!(secs(20261128000000000) - secs(20261127000000000), 86_400);
        assert_eq!(secs(19700101000000000), 0);
        assert_eq!(secs(20240301000000000) - secs(20240228000000000), 2 * 86_400);   // 2024 is a leap year
    }

    #[test]
    fn mostly_untimed_log_counts_every_line() {
        // a few lines have a time, most are `LEVEL:logger:text` lines and wrapped text: nothing may be dropped as a "continuation"
        let mut v: Vec<Vec<u8>> = vec![];
        for i in 0..200 {
            if i % 10 == 0 {
                v.push(format!("celery | [INFO 2026-Nov-26 10:11:{:02}: start]", i % 60).into_bytes());
            }
            v.push(format!("celery | INFO:celery:done {i}").into_bytes());
            if i % 5 == 0 {
                v.push(format!("celery | ERROR:celery:bad {i}").into_bytes());
            }
            v.push(b"celery | ".to_vec());
        }
        let o = overview(v.len(), |i| &v[i][..], 60);
        assert!(!o.timed);
        assert_eq!(o.untimed, 0);
        assert_eq!(o.totals[1], 40);   // errors
        assert_eq!(o.totals[3], 220);  // info
    }

    #[test]
    fn normalise_blanks_numbers_and_ids() {
        let a = normalise(b"2026-11-27 10:00:01 ERROR timeout after 31 ms for 9f8e7d6c5b4a user 17");
        let b = normalise(b"2026-11-28 11:22:33 ERROR timeout after 502 ms for 0123456789ab user 4");
        assert_eq!(a, b);
        assert!(a.contains("timeout after # ms"));
        assert!(!a.contains("9f8e"));
    }

    fn log() -> Vec<String> {
        let mut v = vec![];
        for m in 0..600u32 {
            let lv = if m % 50 == 0 { "ERROR" } else if m % 10 == 0 { "WARN" } else { "INFO" };
            v.push(format!("2026-11-27 10:{:02}:{:02} {lv} request {m} failed with code {}", m / 60, m % 60, m % 3));
            if m % 50 == 0 {
                v.push("    at com.acme.Handler.run(Handler.java:42)".into());
            }
        }
        v
    }

    #[test]
    fn overview_counts_by_time() {
        let l = log();
        let o = overview(l.len(), |i| l[i].as_bytes(), 60);
        assert!(o.timed);
        assert_eq!(o.totals[1], 12);   // 600 / 50
        assert_eq!(o.totals[2], 48);   // 60 multiples of 10, minus the 12 that are also multiples of 50
        assert_eq!(o.totals[3], 540);
        assert_eq!(o.untimed, 12);   // the stack lines
        assert_eq!(o.buckets.len(), 60);
        assert_eq!(o.buckets.iter().map(|b| b.c.iter().map(|x| *x as u64).sum::<u64>()).sum::<u64>(), 600);
        assert!(o.buckets[0].c[1] >= 1);   // the very first line is an ERROR
        assert_eq!(o.buckets[0].line, 0);
    }

    #[test]
    fn groups_split_by_level_word() {
        let l = log();
        let o = overview(l.len(), |i| l[i].as_bytes(), 60);
        assert_eq!(o.top[0].count, 540);
        assert_eq!(o.top_err[0].count, 48);
        assert!(o.top_err.iter().all(|t| t.level == 1 || t.level == 2));
    }

    #[test]
    fn no_timestamps_uses_line_positions() {
        let l: Vec<String> = (0..100).map(|i| format!("ERROR thing {i}")).collect();
        let o = overview(l.len(), |i| l[i].as_bytes(), 10);
        assert!(!o.timed);
        assert_eq!(o.buckets.iter().map(|b| b.c[1]).sum::<u32>(), 100);
        assert_eq!(o.buckets[5].line, 50);
    }

    #[test]
    fn empty_buckets_point_at_the_next_line() {
        let mut l = vec!["2026-11-27 10:00:00 INFO a".to_string()];
        l.push("2026-11-27 12:00:00 INFO b".into());
        let o = overview(l.len(), |i| l[i].as_bytes(), 10);
        assert_eq!(o.buckets[0].line, 0);
        assert_eq!(o.buckets[3].line, 1);   // nothing between 10:00 and 12:00: jump to the next line that exists
    }
}
