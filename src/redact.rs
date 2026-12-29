//! Masking of private data (emails, addresses, tokens, passwords, card numbers, your own words) so a file can be shared safely.
//! Works on bytes line by line, so odd encodings pass through untouched; every pattern is a `regex` crate pattern (no backtracking, so a
//! hostile file cannot make it slow).

use regex::bytes::{Captures, Regex, RegexBuilder, RegexSet};
use std::borrow::Cow;

#[derive(Clone, Debug)]
pub struct Options {
    pub urlcreds: bool,
    pub jwt: bool,
    pub bearer: bool,
    pub secrets: bool,
    pub keys: bool,
    pub email: bool,
    pub card: bool,
    pub ipv4: bool,
    pub ipv6: bool,
    /// one per line; `/pattern/` is a regular expression, anything else is plain text (case-insensitive)
    pub custom: Vec<String>,
    /// names of keys whose values are masked, one per entry (plain names, case-insensitive): `"name": "Ann"`, `name: Ann`, `name=Ann`
    pub key_values: Vec<String>,
}

impl Default for Options {
    fn default() -> Self {
        Options { urlcreds: true, jwt: true, bearer: true, secrets: true, keys: true, email: true, card: true, ipv4: true, ipv6: true, custom: vec![], key_values: vec![] }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Plain,        // the whole match is replaced
    KeepOne,      // keep group 1, replace the rest
    Card,         // only if it passes the Luhn check
    Ipv4,         // not part of a longer dotted number (1.2.3.4.5 is a version)
    Ipv6,         // only if it parses as an address and stands alone
    KeyVal,       // keep group 1 (the key and its separator), replace group 2 (the value), keeping the quotes it had
}

struct Rule {
    name: String,
    re: Regex,
    label: &'static str,
    kind: Kind,
}

pub struct Redactor {
    rules: Vec<Rule>,
    set: RegexSet,
}

fn b(p: &str) -> Regex {
    RegexBuilder::new(p).size_limit(8 << 20).build().expect("built-in pattern")
}

fn luhn(d: &[u8]) -> bool {
    let digits: Vec<u32> = d.iter().filter(|c| c.is_ascii_digit()).map(|c| (c - b'0') as u32).collect();
    if !(13..=19).contains(&digits.len()) || digits.iter().all(|&x| x == digits[0]) {
        return false;
    }
    let mut sum = 0;
    for (i, &x) in digits.iter().rev().enumerate() {
        let mut v = x;
        if i % 2 == 1 {
            v *= 2;
            if v > 9 {
                v -= 9;
            }
        }
        sum += v;
    }
    sum % 10 == 0
}

impl Redactor {
    pub fn new(o: &Options) -> Result<Redactor, String> {
        let mut rules: Vec<Rule> = Vec::new();
        // the values of the keys you named come first: they win over the general shapes (an email under "email" is a [REDACTED] value)
        {
            let mut names: Vec<String> = vec![];
            for k in &o.key_values {
                let k = k.trim().trim_matches(|c| c == '"' || c == '\'' || c == ':' || c == '=').trim();
                if k.is_empty() {
                    continue;
                }
                if names.len() >= 100 {
                    return Err("At most 100 key names.".into());
                }
                names.push(regex::escape(k).replace(r"\*", r"[A-Za-z0-9_.\-]*"));
            }
            if !names.is_empty() {
                let pat = format!(
                    r#"(?i)((?:^|[^A-Za-z0-9_.\-])["']?(?:{})["']?[ \t]*[:=][ \t]*)("(?:[^"\\]|\\.)*"|'[^']*'|[^\s,;{{}}\[\]()"']+)"#,
                    names.join("|")
                );
                let re = RegexBuilder::new(&pat).size_limit(8 << 20).build().map_err(|e| format!("Cannot use these key names: {}", e.to_string().lines().last().unwrap_or("not valid")))?;
                rules.push(Rule { name: "values of the keys you named".into(), re, label: "[REDACTED]", kind: Kind::KeyVal });
            }
        }
        let mut add = |on: bool, name: &str, p: &str, label: &'static str, kind: Kind| {
            if on {
                rules.push(Rule { name: name.to_string(), re: b(p), label, kind });
            }
        };
        // order matters: the long, specific shapes first so a token is not half-eaten by a shorter rule
        add(o.urlcreds, "passwords in web addresses", r"(?i)\b([a-z][a-z0-9+.\-]*://)[^/\s:@]+:[^/\s@]+@", "[USER]:[PASSWORD]@", Kind::KeepOne);
        add(o.jwt, "JWT tokens", r"\beyJ[A-Za-z0-9_\-]{5,}\.[A-Za-z0-9_\-]{5,}\.[A-Za-z0-9_\-]*", "[JWT]", Kind::Plain);
        add(o.bearer, "bearer / basic credentials", r#"(?i)\b((?:bearer\s+)|(?:authorization["']?\s*[:=]\s*["']?(?:basic\s+)?))[A-Za-z0-9._~+/=\-]{8,}"#, "[TOKEN]", Kind::KeepOne);
        add(
            o.secrets,
            "passwords and secrets (password=…, token: …)",
            // the key may have words around the keyword (EMAIL_HOST_PASSWORD, db.pass, api-secret-2); a quoted value is taken whole, spaces included
            r#"(?i)((?:^|[^A-Za-z0-9_.\-])["']?(?:[a-z0-9]+[_.\-])*(?:password|passwd|pwd|pass|passphrase|secret|token|api[_\-]?key|apikey|access[_\-]?key|private[_\-]?key|client[_\-]?secret|auth)(?:[_.\-][a-z0-9]+)*["']?[ \t]*[:=][ \t]*)("(?:[^"\\]|\\.)*"|'[^']*'|[^\s,;&{}\[\]()"']+)"#,
            "[SECRET]",
            Kind::KeyVal,
        );
        add(o.keys, "cloud and service keys", r"\b(?:AKIA|ASIA)[A-Z0-9]{16}\b|\bgh[pousr]_[A-Za-z0-9]{36,}\b|\bxox[baprs]-[A-Za-z0-9\-]{10,}\b|\bAIza[0-9A-Za-z_\-]{35}\b|-----BEGIN [A-Z ]*PRIVATE KEY-----", "[KEY]", Kind::Plain);
        add(o.email, "email addresses", r"[A-Za-z0-9._%+\-]+@[A-Za-z0-9\-]+(?:\.[A-Za-z0-9\-]+)*\.[A-Za-z]{2,}", "[EMAIL]", Kind::Plain);
        add(o.card, "card numbers", r"\b(?:\d[ \-]?){12,18}\d\b", "[CARD]", Kind::Card);
        add(o.ipv4, "IPv4 addresses", r"\b(?:(?:25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)\.){3}(?:25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)\b", "[IP]", Kind::Ipv4);
        // candidates are checked in code: it must parse as an IPv6 address and not be glued to other letters or colons
        // (a plain time such as 10:24:31 or C++ code such as std::string is not an address)
        add(o.ipv6, "IPv6 addresses", r"[0-9A-Fa-f]{0,4}(?::[0-9A-Fa-f]{0,4}){2,7}", "[IP]", Kind::Ipv6);
        let mut n = 0;
        for line in &o.custom {
            let t = line.trim_end_matches(['\r', '\n']);
            if t.trim().is_empty() {
                continue;
            }
            n += 1;
            if n > 100 {
                return Err("At most 100 custom words or patterns.".into());
            }
            let pat = if t.len() > 2 && t.starts_with('/') && t.ends_with('/') { t[1..t.len() - 1].to_string() } else { format!("(?i){}", regex::escape(t)) };
            let re = RegexBuilder::new(&pat).size_limit(8 << 20).build().map_err(|e| format!("Cannot use “{}”: {}", t, e.to_string().lines().last().unwrap_or("not a valid pattern")))?;
            if re.is_match(b"") {
                return Err(format!("“{t}” matches nothing in particular (it would match every line)."));
            }
            rules.push(Rule { name: "your words".into(), re, label: "[REDACTED]", kind: Kind::Plain });
        }
        let set = RegexSet::new(rules.iter().map(|r| r.re.as_str())).map_err(|e| e.to_string())?;
        Ok(Redactor { rules, set })
    }

    /// Names of the rules, in order (counts passed to `line` follow this order).
    pub fn names(&self) -> Vec<String> {
        self.rules.iter().map(|r| r.name.clone()).collect()
    }

    /// Mask one line (without its line ending). `counts[i]` goes up for every match of rule i.
    pub fn line<'a>(&self, s: &'a [u8], counts: &mut [u64]) -> Cow<'a, [u8]> {
        let hit = self.set.matches(s);
        if !hit.matched_any() {
            return Cow::Borrowed(s);
        }
        let mut cur: Cow<[u8]> = Cow::Borrowed(s);
        for i in hit.iter() {
            let r = &self.rules[i];
            let mut n = 0u64;
            let hay: Vec<u8> = cur.to_vec();
            let out = r.re.replace_all(&hay, |c: &Captures| -> Vec<u8> {
                let whole = c.get(0).map_or(&b""[..], |m| m.as_bytes());
                match r.kind {
                    Kind::Plain => {
                        n += 1;
                        r.label.as_bytes().to_vec()
                    }
                    Kind::Ipv4 => {
                        let m = c.get(0).unwrap();
                        let dot_digit_after = hay.get(m.end()) == Some(&b'.') && hay.get(m.end() + 1).is_some_and(|x| x.is_ascii_digit());
                        let dot_digit_before = m.start() >= 2 && hay[m.start() - 1] == b'.' && hay[m.start() - 2].is_ascii_digit();
                        if dot_digit_after || dot_digit_before {
                            whole.to_vec()
                        } else {
                            n += 1;
                            r.label.as_bytes().to_vec()
                        }
                    }
                    Kind::Ipv6 => {
                        let m = c.get(0).unwrap();
                        let glued = |x: Option<&u8>| x.is_some_and(|ch| ch.is_ascii_alphanumeric() || *ch == b':');
                        let ok = !glued(hay[..m.start()].last()) && !glued(hay.get(m.end()))
                            && std::str::from_utf8(whole).ok().and_then(|t| t.parse::<std::net::Ipv6Addr>().ok()).is_some();
                        if ok {
                            n += 1;
                            r.label.as_bytes().to_vec()
                        } else {
                            whole.to_vec()
                        }
                    }
                    Kind::Card => {
                        if luhn(whole) {
                            n += 1;
                            r.label.as_bytes().to_vec()
                        } else {
                            whole.to_vec()
                        }
                    }
                    Kind::KeepOne => {
                        n += 1;
                        let mut v = c.get(1).map_or(vec![], |m| m.as_bytes().to_vec());
                        v.extend_from_slice(r.label.as_bytes());
                        v
                    }
                    Kind::KeyVal => {
                        let pre = c.get(1).map_or(&b""[..], |m| m.as_bytes());
                        let val = c.get(2).map_or(&b""[..], |m| m.as_bytes());
                        let inner = if val.len() >= 2 && (val[0] == b'"' || val[0] == b'\'') { &val[1..val.len() - 1] } else { val };
                        if inner.starts_with(r.label.as_bytes()) {
                            return whole.to_vec();   // already masked: running twice changes nothing
                        }
                        n += 1;
                        // keep the quotes the value had; a bare value after a quoted key (JSON numbers, true, null) gets quotes so the file stays valid
                        let q: &[u8] = if val[0] == b'"' { b"\"" } else if val[0] == b'\'' { b"'" } else if pre.contains(&b'"') { b"\"" } else { b"" };
                        let mut v = pre.to_vec();
                        v.extend_from_slice(q);
                        v.extend_from_slice(r.label.as_bytes());
                        v.extend_from_slice(q);
                        v
                    }
                }
            });
            if n > 0 {
                counts[i] += n;
                cur = Cow::Owned(out.into_owned());
            }
        }
        cur
    }
}

/// Mask `n` lines (`raw(i)` is line i with its ending) and write them to `out`, in order. Lines are processed in parallel in small windows,
/// so memory stays small however big the file is. Returns how often each rule matched.
pub fn stream<'x, W: std::io::Write, F: Fn(usize) -> &'x [u8] + Sync>(n: usize, raw: F, red: &Redactor, out: &mut W) -> std::io::Result<Vec<u64>> {
    use rayon::prelude::*;
    const CH: usize = 10_000;
    const WIN: usize = 16;
    let k = red.rules.len();
    let mut total = vec![0u64; k];
    let mut start = 0;
    while start < n {
        let end = (start + CH * WIN).min(n);
        let spans: Vec<(usize, usize)> = (start..end).step_by(CH).map(|a| (a, (a + CH).min(end))).collect();
        let done: Vec<(Vec<u8>, Vec<u64>)> = spans
            .par_iter()
            .map(|&(a, b)| {
                let mut buf = Vec::new();
                let mut c = vec![0u64; k];
                for i in a..b {
                    let l = raw(i);
                    let mut e = l.len();
                    if e > 0 && l[e - 1] == b'\n' {
                        e -= 1;
                    }
                    if e > 0 && l[e - 1] == b'\r' {
                        e -= 1;
                    }
                    buf.extend_from_slice(&red.line(&l[..e], &mut c));
                    buf.extend_from_slice(&l[e..]);
                }
                (buf, c)
            })
            .collect();
        for (buf, c) in done {
            out.write_all(&buf)?;
            for j in 0..k {
                total[j] += c[j];
            }
        }
        start = end;
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(o: &Options, s: &str) -> (String, Vec<u64>) {
        let r = Redactor::new(o).unwrap();
        let mut c = vec![0; r.names().len()];
        let out = r.line(s.as_bytes(), &mut c).into_owned();
        (String::from_utf8_lossy(&out).into_owned(), c)
    }
    fn all(s: &str) -> String {
        run(&Options::default(), s).0
    }

    #[test]
    fn emails_and_ips() {
        assert_eq!(all("mail bob.smith+x@example.co.uk from 10.1.2.3 now"), "mail [EMAIL] from [IP] now");
        assert_eq!(all("user_9680@example.com"), "[EMAIL]");
        assert_eq!(all("2001:0db8:85a3:0000:0000:8a2e:0370:7334 and fe80::1 and ::1"), "[IP] and [IP] and [IP]");
    }

    #[test]
    fn times_versions_and_numbers_are_left_alone() {
        for s in ["[2025-06-07 14:57:44.000] INFO ok", "at 10:24:31", "version 1.2.3.4.5 build", "items: 9162", "ratio 3.14159", "ts=1795867728", "line 4460 pending tasks", "12:34:56:78", "std::string x", "Foo::bar()", "ab:cd:ef"] {
            assert_eq!(all(s), s, "{s}");
        }
        assert_eq!(all("999.1.1.1"), "999.1.1.1");
    }

    #[test]
    fn secrets_in_longer_key_names() {
        let s = |t: &str| all(t);
        assert_eq!(s("EMAIL_HOST_PASSWORD = 'hunter2 with space'"), "EMAIL_HOST_PASSWORD = '[SECRET]'");
        assert_eq!(s("export DB_PASS=abc123"), "export DB_PASS=[SECRET]");
        assert_eq!(s(r#""EMAIL_HOST_PASSWORD": "json-secret","#), r#""EMAIL_HOST_PASSWORD": "[SECRET]","#);
        assert_eq!(s("my.api-secret-2: swordfish"), "my.api-secret-2: [SECRET]");
        assert_eq!(s(r#"{"token": 12345, "x": 1}"#), r#"{"token": "[SECRET]", "x": 1}"#);
        // other words that only contain the letters stay
        assert_eq!(s("bypass=1 passenger=2 tokens=3 author=Ann"), "bypass=1 passenger=2 tokens=3 author=Ann");
        // twice changes nothing
        let once = s("EMAIL_HOST_PASSWORD='a b'"); assert_eq!(s(&once), once);
        // a * in a key name matches any letters
        let o = Options { key_values: vec!["*_PASSWORD".into(), "DB_*".into()], ..Options::default() };
        assert_eq!(run(&o, "MAIL_PASSWORD=1 DB_HOST=x OTHER=2").0, "MAIL_PASSWORD=[REDACTED] DB_HOST=[REDACTED] OTHER=2");
    }

    #[test]
    fn tokens_and_secrets() {
        assert_eq!(all("Authorization: Bearer abcdefghijklmnop12345"), "Authorization: Bearer [TOKEN]");
        assert_eq!(all("password=hunter2&user=bob"), "password=[SECRET]&user=bob");
        assert_eq!(all(r#"{"api_key": "sk_live_abcdef", "x": 1}"#), r#"{"api_key": "[SECRET]", "x": 1}"#);
        assert_eq!(all("token: abc123 trailing"), "token: [SECRET] trailing");
        assert_eq!(all("jwt eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0In0.sig_part-1 end"), "jwt [JWT] end");
        assert_eq!(all(concat!("AK", "IAIOSFODNN7EXAMPLE")), "[KEY]");
        assert_eq!(all(concat!("gh", "p_0123456789abcdefghijklmnopqrstuvwxyzAB")), "[KEY]");
        assert_eq!(all("postgres://admin:s3cr3t@db.internal:5432/app"), "postgres://[USER]:[PASSWORD]@db.internal:5432/app");
        assert_eq!(all(concat!("-----BEGIN RSA ", "PRIVATE KEY-----")), "[KEY]");
    }

    #[test]
    fn values_of_named_keys() {
        let o = Options { key_values: vec!["name".into(), "Phone".into()], ..Options::default() };
        let r = |s: &str| run(&o, s).0;
        assert_eq!(r(r#"  "name": "John Doe","#), r#"  "name": "[REDACTED]","#);
        assert_eq!(r(r#"{"id": 1, "name": "A", "phone": 5551234, "ok": true}"#), r#"{"id": 1, "name": "[REDACTED]", "phone": "[REDACTED]", "ok": true}"#);
        assert_eq!(r("name: Ann Lee"), "name: [REDACTED] Lee");   // YAML text is one word here: quote it to keep a longer value together
        assert_eq!(r("name: \"Ann Lee\""), "name: \"[REDACTED]\"");
        assert_eq!(r("PHONE=555-1234;x=1"), "PHONE=[REDACTED];x=1");
        // only the whole key: username and names are not "name"; a list or object is not a single value
        assert_eq!(r(r#""username": "bob", "names": "x", "user.name": "y""#), r#""username": "bob", "names": "x", "user.name": "y""#);
        assert_eq!(r(r#""name": {"a": 1}, "phone": [1]"#), r#""name": {"a": 1}, "phone": [1]"#);
        // twice changes nothing, and it wins over the general rules (an email under "name")
        let once = r(r#""name": "a@b.com""#);
        assert_eq!(once, r#""name": "[REDACTED]""#);
        assert_eq!(r(&once), once);
        // names are typed plainly: quotes and colons around them are tolerated; a bad list is not a crash
        let q = Options { key_values: vec![" \"name\": ".into(), "".into()], ..Options::default() };
        assert_eq!(run(&q, r#""name": "x""#).0, r#""name": "[REDACTED]""#);
        assert!(Redactor::new(&Options { key_values: (0..101).map(|i| format!("k{i}")).collect(), ..Options::default() }).is_err());
    }

    #[test]
    fn cards_need_a_valid_number() {
        assert_eq!(all("card 4111 1111 1111 1111 paid"), "card [CARD] paid");
        assert_eq!(all("card 4111-1111-1111-1111"), "card [CARD]");
        assert_eq!(all("order 1234567890123 shipped"), "order 1234567890123 shipped");
        assert_eq!(all("0000000000000000"), "0000000000000000");
    }

    #[test]
    fn custom_words_and_patterns() {
        let o = Options { custom: vec!["Project Falcon".into(), "/acct-\\d{4}/".into()], ..Options::default() };
        assert_eq!(run(&o, "about project falcon and acct-1234.").0, "about [REDACTED] and [REDACTED].");
        assert!(Redactor::new(&Options { custom: vec!["/(/".into()], ..Options::default() }).is_err());
        assert!(Redactor::new(&Options { custom: vec!["/a*/".into()], ..Options::default() }).is_err());
    }

    #[test]
    fn counts_and_switches() {
        let (_, c) = run(&Options::default(), "a@b.com c@d.org 1.2.3.4");
        assert_eq!(c.iter().sum::<u64>(), 3);
        let o = Options { email: false, ..Options::default() };
        assert_eq!(run(&o, "a@b.com 1.2.3.4").0, "a@b.com [IP]");
        let none = Options { urlcreds: false, jwt: false, bearer: false, secrets: false, keys: false, email: false, card: false, ipv4: false, ipv6: false, custom: vec![], key_values: vec![] };
        assert_eq!(run(&none, "a@b.com 1.2.3.4").0, "a@b.com 1.2.3.4");
    }

    #[test]
    fn running_twice_changes_nothing() {
        let once = all("password=abc token: xyz bob@x.com 10.0.0.1 Bearer abcdefghijkl eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0In0.sig");
        assert_eq!(all(&once), once);
    }

    #[test]
    fn bytes_that_are_not_text_pass_through() {
        let r = Redactor::new(&Options::default()).unwrap();
        let mut c = vec![0; r.names().len()];
        let s = b"\xff\xfe caf\xe9 bob@x.com \x00\x01";
        assert_eq!(r.line(s, &mut c).as_ref(), b"\xff\xfe caf\xe9 [EMAIL] \x00\x01");
        assert!(matches!(r.line(b"plain \xff text", &mut c), Cow::Borrowed(_)));
    }

    #[test]
    fn never_panics_or_slows_on_junk() {
        let r = Redactor::new(&Options { custom: vec!["x".into()], ..Options::default() }).unwrap();
        let mut c = vec![0; r.names().len()];
        let mut seed = 0x9e3779b97f4a7c15u64;
        let t = std::time::Instant::now();
        for _ in 0..3000 {
            let mut v = Vec::new();
            for _ in 0..200 {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                v.push(b"@.:0123456789abcdefABCDEF-_= \"'eyJpasswordtokenBearer://"[(seed % 56) as usize]);
            }
            let _ = r.line(&v, &mut c);
        }
        let long = vec![b'a'; 2_000_000];
        let _ = r.line(&long, &mut c);
        let mix: Vec<u8> = b"1.".repeat(500_000);
        let _ = r.line(&mix, &mut c);
        assert!(t.elapsed().as_secs() < 20, "too slow: {:?}", t.elapsed());
    }

    #[test]
    fn stream_keeps_line_endings_and_counts() {
        let lines: Vec<&[u8]> = vec![b"a@b.com\r\n", b"plain\n", b"1.2.3.4", b"\n", b"x\xff y@z.org\n"];
        let r = Redactor::new(&Options::default()).unwrap();
        let mut out = Vec::new();
        let c = stream(lines.len(), |i| lines[i], &r, &mut out).unwrap();
        assert_eq!(out, b"[EMAIL]\r\nplain\n[IP]\nx\xff [EMAIL]\n".to_vec());
        assert_eq!(c.iter().sum::<u64>(), 3);
    }

    #[test]
    fn stream_is_in_order_across_windows() {
        let lines: Vec<Vec<u8>> = (0..400_000).map(|i| format!("row {i} user{i}@x.com\n").into_bytes()).collect();
        let r = Redactor::new(&Options::default()).unwrap();
        let mut out = Vec::new();
        let c = stream(lines.len(), |i| &lines[i][..], &r, &mut out).unwrap();
        assert_eq!(c.iter().sum::<u64>(), 400_000);
        let t = String::from_utf8(out).unwrap();
        assert!(t.starts_with("row 0 [EMAIL]\nrow 1 [EMAIL]\n"));
        assert!(t.ends_with("row 399999 [EMAIL]\n"));
        assert_eq!(t.lines().count(), 400_000);
    }
}
