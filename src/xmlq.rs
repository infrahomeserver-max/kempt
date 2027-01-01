//! XML as a JSON-like value, so that the query language (jq.rs) works on it too: elements are keys, an element that repeats is a list,
//! attributes are "@name", text beside attributes or children is "#text". Name space prefixes (`wd:`) and xmlns are left out.

use crate::mend::markup_end;
use serde_json::{Map, Value};

const MAX_DEPTH: usize = 400;

fn local(n: &[u8]) -> String {
    let n = String::from_utf8_lossy(n);
    n.rsplit(':').next().unwrap_or("").to_string()
}

/// `&amp;`, `&#8364;` and friends; anything unknown stays as it is
fn plain(t: &[u8]) -> String {
    let s = String::from_utf8_lossy(t);
    if !s.contains('&') {
        return s.into_owned();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s.as_ref();
    while let Some(p) = rest.find('&') {
        out.push_str(&rest[..p]);
        rest = &rest[p..];
        let end = rest.bytes().take(12).position(|b| b == b';');
        let c = end.and_then(|e| match &rest[1..e] {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            x => x.strip_prefix('#').and_then(|n| n.strip_prefix(['x', 'X']).map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok())).and_then(char::from_u32),
        });
        match (c, end) {
            (Some(c), Some(e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn put(o: &mut Map<String, Value>, k: String, v: Value) {
    match o.get_mut(&k) {
        None => {
            o.insert(k, v);
        }
        // only repeated elements become lists, and an element is never a list itself
        Some(Value::Array(a)) => a.push(v),
        Some(x) => {
            let first = x.take();
            *x = Value::Array(vec![first, v]);
        }
    }
}

struct El {
    raw: Vec<u8>,
    map: Map<String, Value>,
    text: String,
}

pub fn parse(t: &[u8]) -> Result<Value, String> {
    let line = |i: usize| memchr::memchr_iter(b'\n', &t[..i]).count() + 1;
    let mut st = vec![El { raw: vec![], map: Map::new(), text: String::new() }];
    let mut i = 0;
    while i < t.len() {
        let lt = memchr::memchr(b'<', &t[i..]).map_or(t.len(), |p| i + p);
        if lt > i && st.len() > 1 {
            st.last_mut().unwrap().text.push_str(&plain(&t[i..lt]));
        }
        if lt == t.len() {
            break;
        }
        let e = markup_end(t, lt).ok_or_else(|| format!("the tag on line {} is not finished", line(lt)))?;
        let tag = &t[lt..e];
        i = e;
        if let Some(c) = tag.strip_prefix(b"<![CDATA[") {
            st.last_mut().unwrap().text.push_str(&String::from_utf8_lossy(&c[..c.len() - 3]));
        } else if tag.starts_with(b"<!") || tag.starts_with(b"<?") {
        } else if tag.starts_with(b"</") {
            let name = tag[2..tag.len() - 1].trim_ascii();
            if st.len() < 2 || st.last().unwrap().raw != name {
                return Err(format!("</{}> on line {} does not close the element before it", String::from_utf8_lossy(name), line(lt)));
            }
            close(&mut st);
        } else {
            let empty = tag.ends_with(b"/>");
            let body = &tag[1..tag.len() - if empty { 2 } else { 1 }];
            let n = body.iter().position(|b| b.is_ascii_whitespace()).unwrap_or(body.len());
            if st.len() > MAX_DEPTH {
                return Err(format!("the elements are nested more than {MAX_DEPTH} deep"));
            }
            let mut map = Map::new();
            attrs(&body[n..], &mut map);
            st.push(El { raw: body[..n].to_vec(), map, text: String::new() });
            if empty {
                close(&mut st);
            }
        }
    }
    if st.len() > 1 {
        return Err(format!("<{}> is not closed", String::from_utf8_lossy(&st.last().unwrap().raw)));
    }
    Ok(Value::Object(st.pop().unwrap().map))
}

fn close(st: &mut Vec<El>) {
    let e = st.pop().unwrap();
    let text = e.text.trim();
    let v = if e.map.is_empty() {
        Value::String(text.to_string())
    } else {
        let mut m = e.map;
        if !text.is_empty() {
            m.insert("#text".into(), Value::String(text.to_string()));
        }
        Value::Object(m)
    };
    put(&mut st.last_mut().unwrap().map, local(&e.raw), v);
}

fn attrs(mut b: &[u8], m: &mut Map<String, Value>) {
    loop {
        b = b.trim_ascii_start();
        let Some(eq) = b.iter().position(|c| *c == b'=') else { return };
        let name = b[..eq].trim_ascii();
        b = b[eq + 1..].trim_ascii_start();
        let Some(&q) = b.first() else { return };
        let (val, rest) = if q == b'"' || q == b'\'' {
            let e = b[1..].iter().position(|c| *c == q).map_or(b.len(), |p| p + 1);
            (&b[1..e], &b[(e + 1).min(b.len())..])
        } else {
            let e = b.iter().position(|c| c.is_ascii_whitespace()).unwrap_or(b.len());
            (&b[..e], &b[e..])
        };
        if name != b"xmlns" && !name.starts_with(b"xmlns:") {
            m.insert(format!("@{}", local(name)), Value::String(plain(val)));
        }
        b = rest;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const S: &str = r#"<?xml version="1.0"?>
<e:Env xmlns:e="x"><!-- c --><w:Workers w:v="40">
 <w:Worker><w:ID w:type="E">007</w:ID><w:Pay>19.90</w:Pay><w:Name>A &amp; B</w:Name></w:Worker>
 <w:Worker><w:ID w:type="C">9</w:ID><w:Pay>100</w:Pay><w:Name><![CDATA[<C>]]></w:Name></w:Worker></w:Workers><Solo><Item><n>1</n></Item></Solo><x/></e:Env>"#;

    #[test]
    fn shape() {
        let v = parse(S.as_bytes()).unwrap();
        assert_eq!(v["Env"]["Workers"]["@v"], "40");
        assert_eq!(v["Env"]["Workers"]["Worker"][0], json!({"ID": {"@type": "E", "#text": "007"}, "Pay": "19.90", "Name": "A & B"}));
        assert_eq!(v["Env"]["Workers"]["Worker"][1]["Name"], "<C>");
        assert_eq!(v["Env"]["x"], "");
        assert!(parse(b"<a><b></a>").unwrap_err().contains("line 1"));
        assert!(parse(b"<a><b>").is_err());
        assert!(parse("<a>".repeat(5000).as_bytes()).is_err());
    }

    fn q(s: &str) -> Vec<Value> {
        crate::jq::set_xml(true);
        let r = crate::jq::parse(s).unwrap_or_else(|e| panic!("{s}: {e}")).run(&parse(S.as_bytes()).unwrap()).unwrap();
        crate::jq::set_xml(false);
        r
    }

    #[test]
    fn queries() {
        assert_eq!(q("..Worker").len(), 2);
        assert_eq!(q("..Worker | count"), [json!(2)]);
        assert_eq!(q("..Worker.Name"), [json!("A & B"), json!("<C>")]);
        assert_eq!(q("..Worker[1].Pay"), [json!("100")]);
        assert_eq!(q("..Worker[*].ID.@type"), [json!("E"), json!("C")]);
        assert_eq!(q("..ID.#text"), [json!("007"), json!("9")]);
        assert_eq!(q("..Worker[?(@.Pay > 20)].Name"), [json!("<C>")]);
        assert_eq!(q("..Worker[?(@.ID.@type == \"E\")].Pay"), [json!("19.90")]);
        assert_eq!(q("..Worker[?(@.ID.#text == 9)].Pay"), [json!("100")]);
        assert_eq!(q("..Pay | sum"), [json!(119.9)]);
        assert_eq!(q("..Pay | max"), [json!("100")]);
        // one element where there could be many works the same way
        assert_eq!(q("..Item[*].n"), [json!("1")]);
        assert_eq!(q("..Item[0].n"), [json!("1")]);
        assert_eq!(q("..Item[?(@.n == 1)]").len(), 1);
        assert_eq!(q(".Env.Solo.*.n"), [json!("1")]);
    }
}
