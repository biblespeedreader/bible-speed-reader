//! Deterministic JSON, identical to `canonicalJSON()` in `app/js/package.js`:
//! object keys sorted, no whitespace, strings escaped exactly as `JSON.stringify` does.

use serde_json::Value;

pub fn canonical_json(v: &Value) -> String {
    let mut out = String::new();
    write(v, &mut out);
    out
}

fn write(v: &Value, out: &mut String) {
    match v {
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write(item, out);
            }
            out.push(']');
        }
        Value::Object(map) => {
            // JS sorts keys by UTF-16 code units; for the ASCII keys used in packages that is
            // the same as Rust's byte order. Sort explicitly so serde_json features can't matter.
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
            out.push('{');
            for (i, k) in keys.into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_str(k, out);
                out.push(':');
                write(&map[k], out);
            }
            out.push('}');
        }
        Value::String(s) => write_str(s, out),
        // null / bool / integers print identically in JS and serde_json.
        other => out.push_str(&other.to_string()),
    }
}

/// `JSON.stringify` string escaping: `"` `\` and C0 controls only; everything else verbatim.
fn write_str(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0C}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn matches_javascript() {
        let v = json!({"b": [1, true, null], "a": "x\"y\\z\n\u{1}é—ב", "ab": {"z": 1, "Z": 2}});
        assert_eq!(
            canonical_json(&v),
            r#"{"a":"x\"y\\z\n\u0001é—ב","ab":{"Z":2,"z":1},"b":[1,true,null]}"#
        );
    }
}
