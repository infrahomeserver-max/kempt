//! Format conversion for the JSON tools: JSON <-> CSV and JSON <-> JSON Lines. Pure functions, no files.

use serde_json::{Map, Value};

fn flatten(prefix: &str, v: &Value, out: &mut Vec<(String, String)>) {
    match v {
        Value::Object(m) if !m.is_empty() => {
            for (k, x) in m {
                let key = if prefix.is_empty() { k.clone() } else { format!("{prefix}.{k}") };
                flatten(&key, x, out);
            }
        }
        _ => out.push((if prefix.is_empty() { "value".into() } else { prefix.to_string() }, cell(v))),
    }
}

fn cell(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Bool(_) | Value::Number(_) => v.to_string(),
        _ => v.to_string(),   // arrays and empty objects stay JSON text in their cell
    }
}

fn quote(s: &str, delim: char) -> String {
    if s.contains(delim) || s.contains('"') || s.contains('\n') || s.contains('\r') || s.starts_with(' ') || s.ends_with(' ') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// An array of objects (or of values) becomes a table; nested objects become `a.b` columns, arrays stay JSON text in their cell.
pub fn json_to_csv(v: &Value, delim: char) -> Result<String, String> {
    let rows: Vec<&Value> = match v {
        Value::Array(a) => a.iter().collect(),
        Value::Object(_) => vec![v],
        _ => return Err("CSV needs a list of records (an array) or one object.".into()),
    };
    if rows.is_empty() {
        return Err("The list is empty, so there is nothing to write.".into());
    }
    let mut cols: Vec<String> = vec![];
    let mut index: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut data: Vec<Vec<(usize, String)>> = Vec::with_capacity(rows.len());
    for r in rows {
        let mut flat = vec![];
        flatten("", r, &mut flat);
        let mut line = vec![];
        for (k, c) in flat {
            let i = *index.entry(k.clone()).or_insert_with(|| {
                cols.push(k);
                cols.len() - 1
            });
            line.push((i, c));
        }
        data.push(line);
    }
    let mut out = String::new();
    out.push_str(&cols.iter().map(|c| quote(c, delim)).collect::<Vec<_>>().join(&delim.to_string()));
    out.push('\n');
    for line in data {
        let mut cells = vec![String::new(); cols.len()];
        for (i, c) in line {
            cells[i] = quote(&c, delim);
        }
        out.push_str(&cells.join(&delim.to_string()));
        out.push('\n');
    }
    Ok(out)
}

/// Splits CSV text into rows (RFC 4180: quotes, doubled quotes, line breaks inside quotes).
pub fn parse_csv(text: &str, delim: char) -> Result<Vec<Vec<String>>, String> {
    let mut rows = vec![];
    let mut row: Vec<String> = vec![];
    let mut f = String::new();
    let mut inq = false;
    let mut was_quoted = false;
    let mut it = text.chars().peekable();
    let mut line = 1usize;
    while let Some(c) = it.next() {
        if inq {
            match c {
                '"' if it.peek() == Some(&'"') => {
                    it.next();
                    f.push('"');
                }
                '"' => inq = false,
                '\n' => {
                    line += 1;
                    f.push(c);
                }
                _ => f.push(c),
            }
        } else if c == '"' && f.is_empty() && !was_quoted {
            inq = true;
            was_quoted = true;
        } else if c == delim {
            row.push(std::mem::take(&mut f));
            was_quoted = false;
        } else if c == '\n' || c == '\r' {
            if c == '\r' && it.peek() == Some(&'\n') {
                it.next();
            }
            line += 1;
            row.push(std::mem::take(&mut f));
            was_quoted = false;
            if !(row.len() == 1 && row[0].is_empty()) {
                rows.push(std::mem::take(&mut row));
            } else {
                row.clear();
            }
        } else {
            f.push(c);
        }
    }
    if inq {
        return Err(format!("A quoted value is not closed (it starts before line {line}). Check for a stray \" in the data."));
    }
    if !f.is_empty() || !row.is_empty() || was_quoted {
        row.push(f);
        rows.push(row);
    }
    Ok(rows)
}

/// The delimiter that appears most often in the first line, outside quotes.
pub fn guess_delim(text: &str) -> char {
    let mut best = (',', 0usize);
    let first: String = {
        let mut q = false;
        let mut s = String::new();
        for c in text.chars() {
            if c == '"' {
                q = !q;
            }
            if !q && (c == '\n' || c == '\r') {
                break;
            }
            if !q {
                s.push(c);
            }
        }
        s
    };
    for d in [',', ';', '\t', '|'] {
        let n = first.matches(d).count();
        if n > best.1 {
            best = (d, n);
        }
    }
    best.0
}

fn infer(s: &str) -> Value {
    let t = s.trim();
    if t.is_empty() {
        return Value::Null;
    }
    match t {
        "true" | "TRUE" | "True" => return Value::Bool(true),
        "false" | "FALSE" | "False" => return Value::Bool(false),
        "null" | "NULL" => return Value::Null,
        _ => {}
    }
    let digits = t.strip_prefix('-').unwrap_or(t);
    let plain = !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit() || c == '.') && digits.matches('.').count() <= 1 && !digits.starts_with('.') && !digits.ends_with('.');
    let lead0 = digits.len() > 1 && digits.starts_with('0') && !digits.starts_with("0.");
    if plain && !lead0 {
        if let Ok(i) = t.parse::<i64>() {
            return Value::from(i);
        }
        if let Ok(f) = t.parse::<f64>() {
            if f.is_finite() {
                return serde_json::Number::from_f64(f).map_or_else(|| Value::String(s.to_string()), Value::Number);
            }
        }
    }
    Value::String(s.to_string())
}

/// Puts `v` at the path `a.b.c` inside `m`, making the objects on the way. Returns false (and changes nothing) when the path
/// is not possible: an empty part, or a name that already holds something that is not an object.
fn set_path(m: &mut Map<String, Value>, key: &str, v: Value) -> bool {
    let parts: Vec<&str> = key.split('.').collect();
    if parts.len() < 2 || parts.iter().any(|p| p.is_empty()) {
        return false;
    }
    fn walk_ok(m: &Map<String, Value>, parts: &[&str]) -> bool {
        match m.get(parts[0]) {
            None => true,
            Some(Value::Object(o)) if parts.len() > 1 => walk_ok(o, &parts[1..]),
            Some(_) => false,
        }
    }
    if !walk_ok(m, &parts) {
        return false;
    }
    let mut cur = m;
    for p in &parts[..parts.len() - 1] {
        let e = cur.entry(p.to_string()).or_insert_with(|| Value::Object(Map::new()));
        let Value::Object(o) = e else { return false };
        cur = o;
    }
    cur.insert(parts[parts.len() - 1].to_string(), v);
    true
}

/// A cell that holds JSON text for a list or an object (what `json_to_csv` writes for nested data) becomes that list or object.
fn revive(v: Value) -> Value {
    if let Value::String(s) = &v {
        let t = s.trim();
        if (t.starts_with('[') && t.ends_with(']')) || (t.starts_with('{') && t.ends_with('}')) {
            if let Ok(x @ (Value::Array(_) | Value::Object(_))) = serde_json::from_str::<Value>(t) {
                return x;
            }
        }
    }
    v
}

/// CSV text -> array of objects. The first row is the header.
/// With `nest`, the file is turned back into what `json_to_csv` made it from: columns named `a.b` become `{"a": {"b": ...}}`
/// and cells holding JSON text for a list or an object become real lists and objects.
pub fn csv_to_json(text: &str, delim: Option<char>, infer_types: bool, nest: bool) -> Result<Value, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let delim = delim.unwrap_or_else(|| guess_delim(text));
    let rows = parse_csv(text, delim)?;
    let mut it = rows.into_iter();
    let head = it.next().ok_or("The file is empty.")?;
    let mut names: Vec<String> = vec![];
    for (i, h) in head.iter().enumerate() {
        let mut n = h.trim().to_string();
        if n.is_empty() {
            n = format!("column {}", i + 1);
        }
        let base = n.clone();
        let mut k = 2;
        while names.contains(&n) {
            n = format!("{base}_{k}");
            k += 1;
        }
        names.push(n);
    }
    let mut out = vec![];
    for r in it {
        let mut cells: Vec<(String, Value)> = vec![];
        for (i, v) in r.iter().enumerate() {
            let key = names.get(i).cloned().unwrap_or_else(|| format!("column {}", i + 1));
            cells.push((key, if infer_types { infer(v) } else { Value::String(v.clone()) }));
        }
        for n in names.iter().skip(r.len()) {
            cells.push((n.clone(), if infer_types { Value::Null } else { Value::String(String::new()) }));
        }
        let mut m = Map::new();
        for (k, v) in cells {
            let v = if nest { revive(v) } else { v };
            if !(nest && set_path(&mut m, &k, v.clone())) {
                m.insert(k, v);
            }
        }
        out.push(Value::Object(m));
    }
    Ok(Value::Array(out))
}

pub fn jsonl_to_json(text: &str) -> Result<Value, String> {
    let mut out = vec![];
    for (i, l) in text.strip_prefix('\u{feff}').unwrap_or(text).lines().enumerate() {
        if l.trim().is_empty() {
            continue;
        }
        out.push(serde_json::from_str::<Value>(l).map_err(|e| format!("Line {} is not valid JSON: {e}", i + 1))?);
    }
    if out.is_empty() {
        return Err("The file has no JSON lines.".into());
    }
    Ok(Value::Array(out))
}

pub fn json_to_jsonl(v: &Value) -> Result<String, String> {
    let Value::Array(a) = v else { return Err("JSON Lines needs a list (an array): one value per line.".into()) };
    let mut s = String::new();
    for x in a {
        s.push_str(&x.to_string());
        s.push('\n');
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn json_to_table() {
        let v = json!([{"id": 1, "name": "Ann, the \"first\"", "addr": {"city": "Oslo", "zip": "0150"}, "tags": ["a", "b"]}, {"id": 2, "extra": true, "name": null}]);
        let c = json_to_csv(&v, ',').unwrap();
        assert_eq!(c, "id,name,addr.city,addr.zip,tags,extra\n1,\"Ann, the \"\"first\"\"\",Oslo,0150,\"[\"\"a\"\",\"\"b\"\"]\",\n2,,,,,true\n");
        assert_eq!(json_to_csv(&json!([1, "x"]), ';').unwrap(), "value\n1\nx\n");
        assert!(json_to_csv(&json!(5), ',').is_err());
        assert!(json_to_csv(&json!([]), ',').is_err());
        assert_eq!(json_to_csv(&json!({"a": 1}), ',').unwrap(), "a\n1\n");
    }

    #[test]
    fn csv_parses_quotes_and_breaks() {
        let t = "a,b\r\n1,\"x, \"\"y\"\"\"\r\n\"two\nlines\",3\r\n\r\n";
        let r = parse_csv(t, ',').unwrap();
        assert_eq!(r, vec![vec!["a", "b"], vec!["1", "x, \"y\""], vec!["two\nlines", "3"]]);
        assert!(parse_csv("a,b\n\"oops,1\n", ',').is_err());
        assert_eq!(parse_csv("a,b\n1,\"\"\n", ',').unwrap()[1], vec!["1", ""]);
    }

    #[test]
    fn delimiter_guess() {
        assert_eq!(guess_delim("a;b;c\n1,2,3"), ';');
        assert_eq!(guess_delim("a\tb\tc"), '\t');
        assert_eq!(guess_delim("\"a,b\";c"), ';');
        assert_eq!(guess_delim("single"), ',');
    }

    #[test]
    fn csv_to_records() {
        let v = csv_to_json("\u{feff}id;name;;name\n1;Ann;x;Bo\n007;Cy;y\n", None, true, false).unwrap();
        assert_eq!(v, json!([{"id": 1, "name": "Ann", "column 3": "x", "name_2": "Bo"}, {"id": "007", "name": "Cy", "column 3": "y", "name_2": null}]));
        let w = csv_to_json("a,b\n1,\n", None, false, false).unwrap();
        assert_eq!(w, json!([{"a": "1", "b": ""}]));
        let x = csv_to_json("a\n1\n2.50\n-3\ntrue\n1e5\n.5\n", None, true, false).unwrap();
        assert_eq!(x, json!([{"a": 1}, {"a": 2.5}, {"a": -3}, {"a": true}, {"a": "1e5"}, {"a": ".5"}]));
        assert!(csv_to_json("", None, true, false).is_err());
        let extra = csv_to_json("a\n1,2\n", None, true, false).unwrap();
        assert_eq!(extra, json!([{"a": 1, "column 2": 2}]));
    }

    #[test]
    fn round_trip() {
        let v = json!([{"a": 1, "b": "x y", "c": "line\nbreak"}, {"a": 2, "b": "", "c": "q\"uote"}]);
        let c = json_to_csv(&v, ',').unwrap();
        let back = csv_to_json(&c, Some(','), true, false).unwrap();
        assert_eq!(back, json!([{"a": 1, "b": "x y", "c": "line\nbreak"}, {"a": 2, "b": null, "c": "q\"uote"}]));
    }

    #[test]
    fn nested_round_trip() {
        let v = json!([{"id": 1, "roles": ["a", "b"], "address": {"city": "X", "geo": {"lat": 1.5}}, "tags": [], "meta": {}},
                       {"id": 2, "roles": [], "address": {"city": "Y", "geo": {"lat": 2}}, "tags": ["t"], "meta": {}}]);
        let c = json_to_csv(&v, ',').unwrap();
        // without the option the file stays as flat as it is
        let flat = csv_to_json(&c, Some(','), true, false).unwrap();
        assert_eq!(flat[0]["address.city"], json!("X"));
        assert_eq!(flat[0]["roles"], json!("[\"a\",\"b\"]"));
        // with it, what json_to_csv took apart is put back
        let back = csv_to_json(&c, Some(','), true, true).unwrap();
        assert_eq!(back, json!([{"id": 1, "roles": ["a", "b"], "address": {"city": "X", "geo": {"lat": 1.5}}, "tags": [], "meta": {}},
                                {"id": 2, "roles": [], "address": {"city": "Y", "geo": {"lat": 2}}, "tags": ["t"], "meta": {}}]));
        // a name that cannot nest stays as it is: "a" already holds a value, so "a.b" is kept flat; so are ".x" and "x."
        let odd = csv_to_json("a,a.b,.x,x.,note\n1,2,3,4,\"{oops\"\n", None, true, true).unwrap();
        assert_eq!(odd, json!([{"a": 1, "a.b": 2, ".x": 3, "x.": 4, "note": "{oops"}]));
        // text that only looks like JSON is not turned into anything
        let t = csv_to_json("n\n\"[1, 2\"\n\"[1] x\"\n", None, false, true).unwrap();
        assert_eq!(t, json!([{"n": "[1, 2"}, {"n": "[1] x"}]));
    }

    #[test]
    fn json_lines() {
        let v = jsonl_to_json("{\"a\":1}\n\n[2]\n\"x\"\n").unwrap();
        assert_eq!(v, json!([{"a": 1}, [2], "x"]));
        assert!(jsonl_to_json("{\"a\":1}\n{bad\n").unwrap_err().starts_with("Line 2 "));
        assert!(jsonl_to_json("\n\n").is_err());
        assert_eq!(json_to_jsonl(&v).unwrap(), "{\"a\":1}\n[2]\n\"x\"\n");
        assert!(json_to_jsonl(&json!({"a": 1})).is_err());
    }
}
