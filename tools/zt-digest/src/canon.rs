//! Shared pure helpers: canonical JSON and SHA-256 fingerprints
//! (`Canonical-Json`, `Hash-Value`), `Read-Json` (strict JSON, no repeated key), the option
//! bounds (`Integer-Option`), ordinal and case-sensitive culture order, and the UTC time stamp.

use crate::ps;
use anyhow::Result;
use serde::de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::cmp::Ordering;
use std::collections::HashSet;
use std::io::{self, Write};

// --- errors ---------------------------------------------------------------------------------------

/// An `[ArgumentException]` of the script: a refusal of the input (exit code 1). Any other
/// error is an operational failure (exit code 2).
#[derive(Debug)]
pub struct Refuse(pub String);

impl std::fmt::Display for Refuse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Refuse {}

pub fn refuse(message: impl Into<String>) -> anyhow::Error {
    anyhow::Error::new(Refuse(message.into()))
}

pub fn is_refusal(error: &anyhow::Error) -> bool {
    error.downcast_ref::<Refuse>().is_some()
}

// --- SHA-256 --------------------------------------------------------------------------------------

/// SHA-256 of `data`, as lower-case hex.
pub fn sha256_hex(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

#[derive(Default)]
struct Sha256Writer(Sha256);

impl Write for Sha256Writer {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.update(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Sha256Writer {
    fn finish(self) -> String {
        format!("{:x}", self.0.finalize())
    }
}

// --- canonical JSON -------------------------------------------------------------------------------

/// `[StringComparer]::Ordinal`: UTF-16 code unit order.
pub fn ordinal_cmp(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// `Canonical-Value`: every object with its keys in ordinal order.
pub fn canonical(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort_by(|a, b| ordinal_cmp(a, b));
            let mut out = Map::new();
            for key in keys {
                out.insert(key.clone(), canonical(&map[key]));
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.iter().map(canonical).collect()),
        other => other.clone(),
    }
}

/// Write compact JSON with each object's keys in UTF-16 ordinal order.
pub fn write_canonical_value<W: Write>(value: &Value, out: &mut W) -> io::Result<()> {
    match value {
        Value::Null => out.write_all(b"null"),
        Value::Bool(boolean) => out.write_all(if *boolean { b"true" } else { b"false" }),
        Value::Number(number) => ps::write_number(out, number),
        Value::String(text) => ps::write_escaped_str(out, text),
        Value::Array(items) => {
            out.write_all(b"[")?;
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.write_all(b",")?;
                }
                write_canonical_value(item, out)?;
            }
            out.write_all(b"]")
        }
        Value::Object(map) => write_canonical_except(map, &[], out),
    }
}

/// Omit keys from this object only. Most objects fit in the stack array of borrowed keys.
fn write_canonical_except<W: Write>(
    map: &Map<String, Value>,
    except: &[&str],
    out: &mut W,
) -> io::Result<()> {
    let mut stack = [""; 32];
    let mut overflow;
    let keys: &mut [&str] = if map.len() <= stack.len() {
        for (slot, key) in stack.iter_mut().zip(map.keys()) {
            *slot = key.as_str();
        }
        &mut stack[..map.len()]
    } else {
        overflow = map.keys().map(String::as_str).collect::<Vec<_>>();
        &mut overflow
    };
    keys.sort_unstable_by(|a, b| ordinal_cmp(a, b));
    out.write_all(b"{")?;
    let mut first = true;
    for &key in keys.iter() {
        if except.contains(&key) {
            continue;
        }
        if !first {
            out.write_all(b",")?;
        }
        first = false;
        ps::write_escaped_str(out, key)?;
        out.write_all(b":")?;
        write_canonical_value(&map[key], out)?;
    }
    out.write_all(b"}")
}

/// `Canonical-Json`: `ConvertTo-Json -Compress` of the canonical value.
pub fn canonical_json(value: &Value) -> String {
    let mut out = Vec::new();
    write_canonical_value(value, &mut out).expect("writing canonical JSON to a Vec cannot fail");
    String::from_utf8(out).expect("JSON writer emits UTF-8")
}

/// `Hash-Value`: SHA-256 of the UTF-8 canonical JSON.
pub fn hash_value(value: &Value) -> String {
    let mut out = Sha256Writer::default();
    write_canonical_value(value, &mut out).expect("writing canonical JSON to SHA-256 cannot fail");
    out.finish()
}

/// `Content-Hash`: the hash of an object without the keys in `except`.
pub fn content_hash(value: &Value, except: &[&str]) -> String {
    let mut out = Sha256Writer::default();
    if let Some(map) = value.as_object() {
        write_canonical_except(map, except, &mut out)
            .expect("writing canonical JSON to SHA-256 cannot fail");
    } else {
        out.0.update(b"{}");
    }
    out.finish()
}

// --- Read-Json ------------------------------------------------------------------------------------

/// Parse the value and remember the first duplicate so malformed JSON still takes precedence.
struct StrictValue<'a>(&'a mut Option<String>);

impl<'de> DeserializeSeed<'de> for StrictValue<'_> {
    type Value = Value;

    fn deserialize<D: serde::Deserializer<'de>>(self, de: D) -> Result<Value, D::Error> {
        de.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for StrictValue<'_> {
    type Value = Value;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("any valid JSON value")
    }

    fn visit_bool<E: de::Error>(self, value: bool) -> Result<Value, E> {
        Ok(Value::Bool(value))
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<Value, E> {
        Ok(Value::from(value))
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<Value, E> {
        Ok(Value::from(value))
    }

    fn visit_f64<E: de::Error>(self, value: f64) -> Result<Value, E> {
        Ok(Value::from(value))
    }

    fn visit_str<E: de::Error>(self, value: &str) -> Result<Value, E> {
        Ok(Value::String(value.to_owned()))
    }

    fn visit_unit<E: de::Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let mut items = Vec::new();
        while let Some(item) = seq.next_element_seed(StrictValue(&mut *self.0))? {
            items.push(item);
        }
        Ok(Value::Array(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut object: A) -> Result<Value, A::Error> {
        let mut keys = HashSet::new();
        let mut map = Map::new();
        while let Some(key) = object.next_key::<String>()? {
            if !keys.insert(key.clone()) && self.0.is_none() {
                *self.0 = Some(key.clone());
            }
            let item = object.next_value_seed(StrictValue(&mut *self.0))?;
            map.insert(key, item);
        }
        Ok(Value::Object(map))
    }
}

/// `Read-Json`: the file as JSON (a BOM is ignored). A missing file fails as Get-Content did;
/// text that is not strict JSON, or that repeats a key in one object, is a refusal
/// `invalid JSON: …`.
pub fn read_json(path: &str) -> Result<Value> {
    if !std::path::Path::new(path).is_file() {
        anyhow::bail!("Cannot find path '{path}' because it does not exist.");
    }
    let bytes = std::fs::read(path).map_err(|e| anyhow::anyhow!("{e}"))?;
    let text = String::from_utf8_lossy(&bytes);
    parse_json(&text)
}

/// A JSON argument that a caller may give either as a file path (`-Fault <file>`) or as JSON text
/// (`-RunOptions '{"terms":false}'`). The frozen workflow modules pass text, while the tests, the
/// runbook and hand-run commands pass a file, and neither form may break the other caller. Text is
/// recognized by its opening brace or bracket; anything else is a path, so a missing file still
/// fails as `Read-Json` did.
pub fn read_json_arg(value: &str) -> Result<Value> {
    let text = value.strip_prefix('\u{FEFF}').unwrap_or(value).trim_start();
    if text.starts_with('{') || text.starts_with('[') {
        return parse_json(value);
    }
    read_json(value)
}

/// Parse one already-read UTF-8 artifact without rereading it for its hash.
pub(crate) fn parse_json(text: &str) -> Result<Value> {
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    if text.is_empty() {
        return Err(refuse(
            "invalid JSON: Value cannot be null. (Parameter 'json')",
        ));
    }
    let mut deserializer = serde_json::Deserializer::from_str(text);
    let mut duplicate = None;
    let value = StrictValue(&mut duplicate)
        .deserialize(&mut deserializer)
        .map_err(|e| refuse(format!("invalid JSON: {e}")))?;
    deserializer.end().map_err(|e| refuse(format!("invalid JSON: {e}")))?;
    if let Some(key) = duplicate {
        return Err(refuse(format!("invalid JSON: duplicate JSON key {key}")));
    }
    Ok(value)
}

/// `Save-Json`: `ConvertTo-Json` text (UTF-8, no BOM) through a temporary file and a move.
pub fn save_json(path: &str, value: &Value) -> Result<()> {
    crate::util::write_atomic(path, &ps::json_pretty(value))
}

// --- options and order ----------------------------------------------------------------------------

/// `Integer-Option`: a whole number in `low..=high` (an invariant-culture float that is whole).
pub fn integer_option(value: &str, name: &str, low: i64, high: i64) -> Result<i64> {
    let number = value.trim_matches(|c: char| matches!(c, ' ' | '\t' | '\n' | '\u{B}' | '\u{C}' | '\r')).parse::<f64>().ok();
    match number {
        Some(n) if n.is_finite() && n.floor() == n && n >= low as f64 && n <= high as f64 => Ok(n as i64),
        _ => Err(refuse(format!("{name} must be an integer in {low}..{high}"))),
    }
}

/// `Sort-Object -CaseSensitive` order of two strings: the culture order, lower case first
/// where two strings differ only in case.
pub fn culture_cmp_cs(a: &str, b: &str) -> Ordering {
    match ps::culture_cmp(a, b) {
        Ordering::Equal => {
            let (x, y) = (ps::culture(a), ps::culture(b));
            for (p, q) in x.chars().zip(y.chars()) {
                if p != q {
                    return match (p.is_lowercase() && q.is_uppercase(), p.is_uppercase() && q.is_lowercase()) {
                        (true, _) => Ordering::Less,
                        (_, true) => Ordering::Greater,
                        _ => p.cmp(&q),
                    };
                }
            }
            x.chars().count().cmp(&y.chars().count())
        }
        other => other,
    }
}

/// `Sort-Object -Unique -CaseSensitive` on strings.
pub fn sort_unique_cs(items: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut sorted: Vec<String> = items.into_iter().collect();
    ps::ps_sort(&mut sorted, |a, b| culture_cmp_cs(a, b));
    let mut out: Vec<String> = Vec::new();
    for item in sorted {
        if out.last().is_none_or(|last| culture_cmp_cs(last, &item) != Ordering::Equal) {
            out.push(item);
        }
    }
    out
}

/// One character's simple upper case, as `OrdinalIgnoreCase` folds it.
fn fold(c: char) -> char {
    let mut upper = c.to_uppercase();
    match (upper.next(), upper.next()) {
        (Some(u), None) if u.len_utf16() == c.len_utf16() => u,
        _ => c,
    }
}

/// `$text.IndexOf($term, [StringComparison]::OrdinalIgnoreCase) -ge 0`.
pub fn contains_ignore_case(text: &str, term: &str) -> bool {
    let text: String = text.chars().map(fold).collect();
    let term: String = term.chars().map(fold).collect();
    text.contains(&term)
}

/// `[DateTime]::UtcNow.ToString('o')`: `2026-10-16T12:34:56.1234567Z`.
pub fn utc_now_o() -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let secs = now.as_secs() as i64;
    let ticks = now.subsec_nanos() / 100;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + if month <= 2 { 1 } else { 0 };
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{ticks:07}Z", rem / 3600, rem % 3600 / 60, rem % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sha256_known_vectors() {
        assert_eq!(sha256_hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn canonical_json_sorts_keys_ordinally() {
        let v = json!({ "b": [{ "z": 1, "a": null }], "a": "x", "B": true, "\u{e000}": 1, "\u{1F600}": 2 });
        // UTF-16 order: a surrogate (D83D) sorts before U+E000.
        assert_eq!(canonical_json(&v), "{\"B\":true,\"a\":\"x\",\"b\":[{\"a\":null,\"z\":1}],\"\u{1F600}\":2,\"\u{e000}\":1}");
        assert_eq!(content_hash(&json!({ "a": 1, "report_id": "r", "created_at": "t" }), &["report_id", "created_at"]), hash_value(&json!({ "a": 1 })));
    }

    #[test]
    fn streaming_json_matches_the_legacy_serializer() {
        let value = json!({
            "\u{e000}": [null, true, false, {}, []],
            "\u{10000}": {
                "z": [0.0, -0.0, 1.0, 1e20, 1e-7, 1234567890123456.0, 1e-5, 1e15],
                "a": [i64::MIN, u64::MAX, 0],
            },
            "escape\u{85}": "\"\\\n\r\t\u{8}\u{c}\u{1}\u{1f}\u{85}\u{2028}\u{2029}文",
        });
        let legacy = ps::json_compact(&canonical(&value));
        let mut bytes = Vec::new();
        write_canonical_value(&value, &mut bytes).unwrap();
        assert_eq!(bytes, legacy.as_bytes());
        assert_eq!(canonical_json(&value), legacy);
        assert_eq!(hash_value(&value), sha256_hex(&bytes));
        assert!(legacy.find('\u{10000}').unwrap() < legacy.find('\u{e000}').unwrap());
        assert!(legacy.contains(r#"\u0001\u001f\u0085\u2028\u2029文"#));
        assert!(legacy.contains("[0.0,-0.0,1.0,1E+20,1E-07,1.234567890123456E+15,0.00001,1E+15]"));

        let wide = Value::Object((0..40).rev().map(|n| (format!("key{n:02}"), json!(n))).collect());
        assert_eq!(canonical_json(&wide), ps::json_compact(&canonical(&wide)));
    }

    #[test]
    fn content_hash_filters_only_the_top_level_object() {
        let value = json!({"omit": 1, "keep": [{"omit": 2}, "omit"]});
        let kept = json!({"keep": [{"omit": 2}, "omit"]});
        let legacy = ps::json_compact(&canonical(&kept));
        assert_eq!(content_hash(&value, &["omit"]), sha256_hex(legacy.as_bytes()));
        assert_eq!(content_hash(&json!([value]), &["omit"]), hash_value(&json!({})));
    }

    #[test]
    fn strict_parse_rejects_decoded_duplicate_keys() {
        for (text, key) in [
            (r#"{"a":1,"\u0061":2}"#, "a"),
            (r#"{"a":1,"b":{"c":[1,{"d":2,"d":3}]}}"#, "d"),
        ] {
            let error = parse_json(text).unwrap_err();
            assert!(is_refusal(&error));
            assert_eq!(error.to_string(), format!("invalid JSON: duplicate JSON key {key}"));
        }
        assert!(parse_json(r#"[{"a":"}\"{"},{"a":1}]"#).is_ok());
    }

    #[test]
    fn strict_parse_preserves_bom_empty_trailing_and_insertion_order_behavior() {
        let value = parse_json("\u{FEFF}{\"z\":{\"b\":-0.0,\"a\":null},\"a\":true}").unwrap();
        assert_eq!(ps::json_compact(&value), r#"{"z":{"b":-0.0,"a":null},"a":true}"#);
        for text in ["", "\u{FEFF}"] {
            assert_eq!(
                parse_json(text).unwrap_err().to_string(),
                "invalid JSON: Value cannot be null. (Parameter 'json')"
            );
        }
        for text in [r#"{"z":1} trailing"#, r#"{"z":1,"z":2} trailing"#] {
            assert_eq!(
                parse_json(text).unwrap_err().to_string(),
                format!("invalid JSON: {}", serde_json::from_str::<Value>(text).unwrap_err())
            );
        }
    }

    /// A JSON argument accepts the text the workflow modules pass and the file the tests and the
    /// runbook pass, and a missing path still fails as the file form always did.
    #[test]
    fn a_json_argument_accepts_text_or_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("fault.json");
        std::fs::write(&file, r#"{"code":"check_failed"}"#).unwrap();
        assert_eq!(read_json_arg(file.to_str().unwrap()).unwrap(), json!({ "code": "check_failed" }));
        assert_eq!(read_json_arg(r#" {"terms":false,"figures":false}"#).unwrap(), json!({ "terms": false, "figures": false }));
        assert_eq!(read_json_arg("[\"a\"]").unwrap(), json!(["a"]));
        assert_eq!(
            read_json_arg(dir.path().join("missing.json").to_str().unwrap()).unwrap_err().to_string(),
            format!("Cannot find path '{}' because it does not exist.", dir.path().join("missing.json").display())
        );
        assert!(read_json_arg(r#"{"code":"#).unwrap_err().to_string().starts_with("invalid JSON: "));
    }

    #[test]
    fn integer_options_and_order() {
        assert_eq!(integer_option("60", "MaxSources", 1, 120).unwrap(), 60);
        assert_eq!(integer_option(" 1e2 ", "MaxSources", 1, 120).unwrap(), 100);
        for bad in ["0", "121", "1.5", "", "x", "Infinity", "NaN"] {
            assert_eq!(integer_option(bad, "MaxSources", 1, 120).unwrap_err().to_string(), "MaxSources must be an integer in 1..120");
        }
        assert_eq!(sort_unique_cs(["b", "B", "a", "A", "b"].map(String::from)), vec!["a", "A", "b", "B"]);
        assert!(contains_ignore_case("Notation of X", "NOTATION") && !contains_ignore_case("控制权", "投资"));
        let stamp = utc_now_o();
        assert_eq!(stamp.len(), 28);
        assert!(stamp.ends_with('Z') && stamp.as_bytes()[10] == b'T');
    }
}
