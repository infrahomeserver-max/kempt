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
        } else if (tok.len() >= 8 && tok.chars().all(|c| c.is_ascii_hexdigit())) || (tok.len() >= 4 && tok.chars().all(|c| c.is_ascii_hexdigit()) && tok.chars().any(|c| c.is_ascii_digit())) {
            // an id: 8+ hex characters, or a piece of one with a digit in it (a uuid's "def3" or "0023"); plain words like "face"
            // stay. Marked like a number, since a piece of an id may also be all digits.
            if !out.ends_with('#') {
                out.push('#');
            }
        } else {
            // numbers glued to letters count as numbers too: "55ms" and "693ms" are the same message
            let mut in_num = false;
            for c in tok.chars() {
                if c.is_ascii_digit() {
                    if !in_num {
                        out.push('#');
                    }
                    in_num = true;
                } else {
                    out.push(c);
                    in_num = false;
                }
            }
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

/// Where lines come from: a worker, thread, logger or module named next to the level word.
#[derive(Clone, Debug, Default)]
pub struct Source {
    pub name: String,
    pub count: u64,
    pub e: u64,
    pub w: u64,
    pub first: usize,
}

/// A stretch with no lines at all between two timed lines.
#[derive(Clone, Debug)]
pub struct Gap {
    pub secs: i64,
    pub after: usize,
    pub before: usize,
    pub from: i64,
    pub to: i64,
}

#[derive(Debug, Default)]
pub struct Overview {
    pub sources: Vec<Source>,
    pub gaps: Vec<Gap>,
    /// the first and the last error: (line, seconds when timed)
    pub first_err: Option<(usize, i64)>,
    pub last_err: Option<(usize, i64)>,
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

/// The name next to the level word, when the line is laid out that way: `ERROR/ForkPoolWorker-5]`, `ERROR:celery:`, `ERROR [main]`,
/// or a `logger=` / `"logger":"…"` field. None for free text (`INFO request 5 failed`), so words of a message are not taken for names.
pub fn source(line: &[u8]) -> Option<String> {
    let head = &line[..line.len().min(200)];
    let low = head.to_ascii_lowercase();
    for k in [&b"\"logger\":\""[..], b"\"logger_name\":\"", b"\"module\":\"", b"\"component\":\"", b"\"service\":\"", b"logger=", b"module=", b"component=", b"service="] {
        if let Some(p) = low.windows(k.len()).position(|w| w == k) {
            let rest = &head[p + k.len()..];
            let rest = rest.strip_prefix(b"\"").unwrap_or(rest);
            let e = rest.iter().position(|c| matches!(c, b'"' | b' ' | b',' | b'}' | b'\t')).unwrap_or(rest.len());
            if e > 0 && e <= 80 {
                return Some(String::from_utf8_lossy(&rest[..e]).into_owned());
            }
        }
    }
    // the level word, then a separator that shows structure, then a name, then a closing mark
    let mut i = 0;
    while i < head.len() {
        if head[i].is_ascii_alphabetic() && (i == 0 || !head[i - 1].is_ascii_alphanumeric()) {
            let mut j = i;
            while j < head.len() && head[j].is_ascii_alphanumeric() {
                j += 1;
            }
            if word_level(&head[i..j], true).is_some() {
                let mut a = j;
                let mut seps = Vec::new();
                while a < head.len() && matches!(head[a], b' ' | b'/' | b':' | b'[' | b'(' | b'|' | b'-' | b']') && seps.len() < 4 {
                    seps.push(head[a]);
                    a += 1;
                }
                let mut b = a;
                while b < head.len() && (head[b].is_ascii_alphanumeric() || matches!(head[b], b'_' | b'.' | b'-' | b'$' | b'@' | b'#')) {
                    b += 1;
                }
                let name = &head[a..b];
                let after = head.get(b).copied().unwrap_or(b' ');
                let structured = seps.iter().any(|c| matches!(c, b'/' | b'[' | b'(' | b':' | b'|')) && matches!(after, b']' | b')' | b':' | b'|' | b' ' | b'/');
                let named = name.len() >= 2 && name[0].is_ascii_alphabetic() && !name.iter().all(|c| c.is_ascii_digit());
                if structured && named && (after != b' ' || seps.contains(&b'|')) {
                    return Some(String::from_utf8_lossy(name).trim_end_matches(['.', '-']).to_string());
                }
                return None;
            }
            i = j;
        } else {
            i += 1;
        }
    }
    None
}

#[cfg(test)]
pub fn overview<'a>(n: usize, line: impl Fn(usize) -> &'a [u8], buckets: usize) -> Overview {
    overview_in(n, line, buckets, None)
}

/// The overview, of the lines between two times only when `range` (two packed times) is given: a zoom into the chart.
pub fn overview_in<'a>(n: usize, line: impl Fn(usize) -> &'a [u8], buckets: usize, range: Option<(u64, u64)>) -> Overview {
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
    if let (Some(_), Some((a, b))) = (span, range) {
        span = Some((a.min(b), a.max(b)));
    }
    let limit = if span.is_some() { range.map(|(a, b)| (secs(a.min(b)), secs(a.max(b)))) } else { None };
    let mut o = Overview { timed: span.is_some(), span, ..Default::default() };
    let (t0, width) = match span {
        Some((a, b)) => (secs(a), (secs(b) - secs(a) + 1).max(1)),
        None => (0, n.max(1) as i64),
    };
    o.buckets = (0..buckets).map(|k| Bucket { at: t0 + width * k as i64 / buckets as i64, ..Default::default() }).collect();
    let mut seen: HashMap<String, Top> = HashMap::new();
    let mut srcs: HashMap<String, Source> = HashMap::new();
    let mut last_b = 0usize;
    let mut inside = true;
    let mut prev: Option<(i64, usize)> = None;
    for i in 0..n {
        let l = line(i);
        if l.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        let key = if o.timed { logtime::key(l) } else { None };
        if let (Some(k), Some((a, b))) = (key, limit) {
            let s = secs(k);
            inside = s >= a && s <= b;
        }
        if !inside {
            continue;
        }
        if o.timed && key.is_none() {
            o.untimed += 1;   // a continuation (stack trace ...): belongs to the line before it
            continue;
        }
        if let Some(k) = key {
            let s = secs(k);
            if let Some((ps, pl)) = prev {
                if s - ps >= 30 {
                    o.gaps.push(Gap { secs: s - ps, after: pl, before: i, from: ps, to: s });
                    if o.gaps.len() > 64 {
                        o.gaps.sort_by(|a, b| b.secs.cmp(&a.secs));
                        o.gaps.truncate(16);
                    }
                }
            }
            prev = Some((s, i));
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
        if lv == 1 {
            let at = key.map(secs).unwrap_or(0);
            if o.first_err.is_none() {
                o.first_err = Some((i, at));
            }
            o.last_err = Some((i, at));
        }
        if let Some(name) = source(l) {
            if srcs.len() < 5000 || srcs.contains_key(&name) {
                let e = srcs.entry(name.clone()).or_insert_with(|| Source { name, first: i, ..Default::default() });
                e.count += 1;
                e.e += u64::from(lv == 1);
                e.w += u64::from(lv == 2);
            }
        }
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
    o.gaps.sort_by(|a, b| b.secs.cmp(&a.secs));
    o.gaps.truncate(12);
    let mut sv: Vec<Source> = srcs.into_values().collect();
    // a name seen once is more likely a word than a source: keep the ones that repeat
    sv.retain(|s| s.count >= 2);
    sv.sort_by(|a, b| (b.e + b.w).cmp(&(a.e + a.w)).then(b.count.cmp(&a.count)).then(a.name.cmp(&b.name)));
    sv.truncate(40);
    o.sources = sv;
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
    fn sources_next_to_the_level() {
        assert_eq!(source(b"[2025-01-15 09:00:46,100: ERROR/ForkPoolWorker-5] SMTPAuthenticationError").as_deref(), Some("ForkPoolWorker-5"));
        assert_eq!(source(b"ERROR:celery:done 4").as_deref(), Some("celery"));
        assert_eq!(source(b"2026-11-27 10:00:00 ERROR [main] com.acme.Handler - boom").as_deref(), Some("main"));
        assert_eq!(source(br#"{"ts":"2026-11-27T10:00:00Z","level":"error","logger":"db.pool","msg":"x"}"#).as_deref(), Some("db.pool"));
        assert_eq!(source(b"ts=2026-11-27 level=warn logger=http msg=slow").as_deref(), Some("http"));
        assert_eq!(source(b"2026-11-27 10:00:00 INFO request 5 failed"), None);   // free text: no name
        assert_eq!(source(b"2026-11-27 10:00:00 INFO: 42 things"), None);
    }

    #[test]
    fn gaps_sources_first_last_and_zoom() {
        let mut l: Vec<String> = vec![];
        for s in 0..20 {
            l.push(format!("2026-11-27 10:00:{s:02} INFO [web] ok"));
        }
        l.push("2026-11-27 10:00:20 ERROR [db] down".into());
        l.push("2026-11-27 10:05:20 ERROR [db] still down".into());   // five quiet minutes before it
        l.push("2026-11-27 10:05:21 WARN [web] slow".into());
        let o = overview(l.len(), |i| l[i].as_bytes(), 20);
        assert_eq!(o.gaps[0].secs, 300);
        assert_eq!((o.gaps[0].after, o.gaps[0].before), (20, 21));
        assert_eq!(o.sources[0].name, "db");
        assert_eq!((o.sources[0].e, o.sources[0].count), (2, 2));
        assert_eq!(o.first_err.unwrap().0, 20);
        assert_eq!(o.last_err.unwrap().0, 21);
        // zoom to the first 10 seconds: only those lines
        let z = overview_in(l.len(), |i| l[i].as_bytes(), 20, Some((20261127100000000, 20261127100009000)));
        assert_eq!(z.totals.iter().sum::<u64>(), 10);
        assert!(z.gaps.is_empty() && z.first_err.is_none());
    }

    #[test]
    fn normalise_blanks_numbers_and_ids() {
        let a = normalise(b"2026-11-27 10:00:01 ERROR timeout after 31 ms for 9f8e7d6c5b4a user 17");
        let b = normalise(b"2026-11-28 11:22:33 ERROR timeout after 502 ms for 0123456789ab user 4");
        assert_eq!(a, b);
        assert!(a.contains("timeout after # ms"));
        assert!(!a.contains("9f8e"));
        assert_eq!(normalise(b"send_alert[0019abcd-00af] x"), normalise(b"send_alert[0005abcd-0023] x"));
        assert_eq!(normalise(b"API response slow: 55ms for GET /api/orders"), normalise(b"API response slow: 693ms for GET /api/orders"));
        assert_eq!(normalise(b"WARNING/ForkPoolWorker-2] x"), normalise(b"WARNING/ForkPoolWorker-7] x"));
        assert_eq!(normalise(b"send_alert[a76ace09-def3] raised"), normalise(b"send_alert[0c1d2e3f-a1b2] raised"));
        assert!(normalise(b"cafe face added").contains("cafe face added"));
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
