//! JSON the way 0.20.4 read and wrote it (kotlinx.serialization with `ignoreUnknownKeys`, `isLenient`,
//! `explicitNulls = false`, `encodeDefaults = true`): lenient getters that never fail (a missing or odd value is its
//! empty form, as the Kotlin's `str`, `long`, `bool`), and a writer that puts fields in the Kotlin class's order,
//! leaves nulls out and writes every default, so a file written here is byte for byte what 0.20.4 wrote.

use serde_json::{Map, Number, Value};

/// A JSON object, in its fields' order.
pub type Obj = Map<String, Value>;

/// Parses text as JSON; None when it isn't.
pub fn parse(text: &str) -> Option<Value> {
    serde_json::from_str(text).ok()
}

/// The object inside, if it is one.
pub fn obj(v: &Value) -> Option<&Obj> {
    v.as_object()
}

/// A field as text, as the Kotlin's `str`: a string as it is, a number or true/false as written, else "".
pub fn s(o: &Obj, key: &str) -> String {
    match o.get(key) {
        Some(Value::String(t)) => t.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

/// A field as a whole number, as the Kotlin's `long` (a decimal is cut to its whole part; a number in a string counts).
pub fn i(o: &Obj, key: &str) -> i64 {
    match o.get(key) {
        Some(Value::Number(n)) => num_i64(n),
        Some(Value::String(t)) => t
            .trim()
            .parse::<i64>()
            .ok()
            .or_else(|| t.trim().parse::<f64>().ok().map(|f| f as i64))
            .unwrap_or(0),
        _ => 0,
    }
}

fn num_i64(n: &Number) -> i64 {
    n.as_i64()
        .or_else(|| n.as_u64().map(|u| u.min(i64::MAX as u64) as i64))
        .or_else(|| n.as_f64().map(|f| f as i64))
        .unwrap_or(0)
}

/// A field as a decimal, as the Kotlin's `dbl` (None when it isn't a number).
pub fn f(o: &Obj, key: &str) -> Option<f64> {
    match o.get(key) {
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::String(t)) => t.trim().parse::<f64>().ok().filter(|x| x.is_finite()),
        _ => None,
    }
}

/// A field as true or false, as the Kotlin's `bool` ("true" in a string counts).
pub fn b(o: &Obj, key: &str) -> bool {
    match o.get(key) {
        Some(Value::Bool(v)) => *v,
        Some(Value::String(t)) => t == "true",
        _ => false,
    }
}

/// A field that's an object.
pub fn o<'a>(o: &'a Obj, key: &str) -> Option<&'a Obj> {
    o.get(key).and_then(|v| v.as_object())
}

/// A field that's a list (empty when it isn't).
pub fn a<'a>(o: &'a Obj, key: &str) -> &'a [Value] {
    match o.get(key) {
        Some(Value::Array(v)) => v.as_slice(),
        _ => &[],
    }
}

/// The objects in a list field.
pub fn objs<'a>(o: &'a Obj, key: &str) -> impl Iterator<Item = &'a Obj> {
    a(o, key).iter().filter_map(|v| v.as_object())
}

/// A field as optional text: None when missing or null (`String?` in the Kotlin).
pub fn opt_s(o: &Obj, key: &str) -> Option<String> {
    match o.get(key) {
        Some(Value::String(t)) => Some(t.clone()),
        Some(Value::Number(n)) => Some(n.to_string()),
        Some(Value::Bool(b)) => Some(b.to_string()),
        _ => None,
    }
}

/// A field as an optional decimal, keeping the number exactly as it was written (a Kotlin `Float?`).
pub fn opt_num(o: &Obj, key: &str) -> Option<Number> {
    match o.get(key) {
        Some(Value::Number(n)) => Some(n.clone()),
        Some(Value::String(t)) => t
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|x| x.is_finite())
            .and_then(|_| t.trim().parse::<Number>().ok()),
        _ => None,
    }
}

/// A Kotlin `Float` as kotlinx writes it ("3.0", "-6.5"): from a decimal.
pub fn float_number(x: f64) -> Number {
    let x32 = x as f32;
    // Kotlin prints a Float with the fewest digits that read back as the same Float
    let text = format!("{x32:?}");
    let text =
        if text.contains('.') || text.contains('e') || text.contains("inf") || text.contains("NaN")
        {
            text
        } else {
            format!("{text}.0")
        };
    text.parse::<Number>().unwrap_or_else(|_| Number::from(0))
}

/// Builds an object in the Kotlin class's field order, as kotlinx writes it.
#[derive(Default)]
pub struct Out(Obj);

impl Out {
    /// A new object.
    pub fn new() -> Out {
        Out(Obj::new())
    }
    /// A text field.
    pub fn s(mut self, key: &str, v: &str) -> Out {
        self.0.insert(key.into(), Value::String(v.into()));
        self
    }
    /// An optional text field: left out when None (`explicitNulls = false`).
    pub fn opt_s(mut self, key: &str, v: &Option<String>) -> Out {
        if let Some(t) = v {
            self.0.insert(key.into(), Value::String(t.clone()));
        }
        self
    }
    /// A whole-number field.
    pub fn i(mut self, key: &str, v: i64) -> Out {
        self.0.insert(key.into(), Value::Number(v.into()));
        self
    }
    /// An optional number field, written as it was read.
    pub fn opt_num(mut self, key: &str, v: &Option<Number>) -> Out {
        if let Some(n) = v {
            self.0.insert(key.into(), Value::Number(n.clone()));
        }
        self
    }
    /// A true/false field.
    pub fn b(mut self, key: &str, v: bool) -> Out {
        self.0.insert(key.into(), Value::Bool(v));
        self
    }
    /// Any value.
    pub fn v(mut self, key: &str, v: Value) -> Out {
        self.0.insert(key.into(), v);
        self
    }
    /// The object.
    pub fn done(self) -> Obj {
        self.0
    }
    /// The object as a value.
    pub fn value(self) -> Value {
        Value::Object(self.0)
    }
}

/// Compact JSON text, as kotlinx writes it.
pub fn text(v: &Value) -> String {
    serde_json::to_string(v).unwrap_or_default()
}

/// A list of objects as compact JSON text.
pub fn list_text(items: impl IntoIterator<Item = Obj>) -> String {
    text(&Value::Array(
        items.into_iter().map(Value::Object).collect(),
    ))
}

/// The top-level list in a file's text (empty when it isn't a list).
pub fn list(text: &str) -> Vec<Obj> {
    match parse(text) {
        Some(Value::Array(v)) => v
            .into_iter()
            .filter_map(|x| match x {
                Value::Object(o) => Some(o),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// A list of text values in a field (the Kotlin's `List<String>`).
pub fn strings(o: &Obj, key: &str) -> Vec<String> {
    a(o, key)
        .iter()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lenient_like_the_kotlin() {
        let v = parse(r#"{"a":"x","n":12.7,"t":"true","q":"42","z":null}"#).unwrap();
        let o = obj(&v).unwrap();
        assert_eq!(s(o, "a"), "x");
        assert_eq!(s(o, "missing"), "");
        assert_eq!(s(o, "z"), "");
        assert_eq!(i(o, "n"), 12);
        assert_eq!(i(o, "q"), 42);
        assert!(b(o, "t"));
        assert_eq!(opt_s(o, "z"), None);
    }

    #[test]
    fn floats_as_kotlin_writes_them() {
        assert_eq!(float_number(3.0).to_string(), "3.0");
        assert_eq!(float_number(-6.5).to_string(), "-6.5");
        assert_eq!(float_number(-7.13).to_string(), "-7.13");
    }

    #[test]
    fn nulls_left_out_defaults_kept() {
        let v = Out::new().s("a", "").opt_s("b", &None).i("c", 0).value();
        assert_eq!(text(&v), r#"{"a":"","c":0}"#);
    }
}
