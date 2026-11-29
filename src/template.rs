// Copyright (C) 2019 Leandro Lisboa Penz <lpenz@lpenz.org>
// This file is subject to the terms and conditions defined in
// file 'LICENSE', which is part of this source code package.

//! Rendering of the Go `text/template` files used by this repository.
//!
//! The `go-template` crate implements the Go template language, including the
//! whitespace trimming and variable assignment used by our templates. The
//! JSON->template value conversion below matches Go's `encoding/json`
//! unmarshalling into `map[string]interface{}`.

use go_template::{Context, FuncError, Template, Value};
use std::collections::HashMap;

type Func = fn(&[Value]) -> Result<Value, FuncError>;

/// Convert a JSON value to the value type used by the template engine.
///
/// Note: JSON `null` becomes an empty array. Go templates allow ranging over a
/// nil slice (zero iterations), while the template engine only ranges over
/// arrays and maps. Missing map keys become `NoValue`, which `isNil` treats as
/// nil just like Go's `index` builtin does.
fn convert(value: &serde_json::Value) -> Value {
    match value {
        serde_json::Value::Null => Value::Array(Vec::new()),
        serde_json::Value::Bool(b) => Value::from(*b),
        serde_json::Value::Number(n) => n
            .as_i64()
            .map(Value::from)
            .or_else(|| n.as_u64().map(Value::from))
            .unwrap_or_else(|| Value::from(n.as_f64().unwrap_or(0.0))),
        serde_json::Value::String(s) => Value::from(s.as_str()),
        serde_json::Value::Array(a) => Value::Array(a.iter().map(convert).collect()),
        serde_json::Value::Object(o) => Value::Map(
            o.iter()
                .map(|(k, v)| (k.clone(), convert(v)))
                .collect::<HashMap<_, _>>(),
        ),
    }
}

fn strings_index(args: &[Value]) -> Result<Value, FuncError> {
    if args.len() != 2 {
        return Err(FuncError::ExactlyXArgs("stringsIndex".into(), 2));
    }
    let haystack = args[0].to_string();
    let needle = args[1].to_string();
    let index = haystack.find(&needle).map(|i| i as i64).unwrap_or(-1);
    Ok(Value::from(index))
}

fn to_lower(args: &[Value]) -> Result<Value, FuncError> {
    if args.len() != 1 {
        return Err(FuncError::ExactlyXArgs("ToLower".into(), 1));
    }
    Ok(Value::from(args[0].to_string().to_lowercase()))
}

fn is_nil(args: &[Value]) -> Result<Value, FuncError> {
    if args.len() != 1 {
        return Err(FuncError::ExactlyXArgs("isNil".into(), 1));
    }
    Ok(Value::from(matches!(args[0], Value::Nil | Value::NoValue)))
}

fn mk_slice(args: &[Value]) -> Result<Value, FuncError> {
    Ok(Value::Array(args.to_vec()))
}

fn type_of(args: &[Value]) -> Result<Value, FuncError> {
    if args.len() != 1 {
        return Err(FuncError::ExactlyXArgs("typeOf".into(), 1));
    }
    let typename = match &args[0] {
        Value::Nil | Value::NoValue => "<nil>",
        Value::Bool(_) => "bool",
        Value::String(_) => "string",
        Value::Number(_) => "float64",
        Value::Array(_) => "[]interface {}",
        Value::Object(_) | Value::Map(_) => "map[string]interface {}",
        Value::Function(_) => "func(...interface {}) interface {}",
    };
    Ok(Value::from(typename))
}

/// Render `source` using the merged top-level keys of the supplied JSON data.
pub fn render(
    source: &str,
    info: &serde_json::Map<String, serde_json::Value>,
) -> Result<String, String> {
    let mut template = Template::default();
    template.add_funcs(&[
        ("stringsIndex", strings_index as Func),
        ("ToLower", to_lower as Func),
        ("typeOf", type_of as Func),
        ("isNil", is_nil as Func),
        ("mkSlice", mk_slice as Func),
    ]);
    template.parse(source).map_err(|e| format!("{e}"))?;
    let context = Context::from(Value::Map(
        info.iter()
            .map(|(k, v)| (k.clone(), convert(v)))
            .collect::<HashMap<_, _>>(),
    ));
    template.render(&context).map_err(|e| format!("{e}"))
}

#[cfg(test)]
mod tests {
    use super::render;
    use serde_json::json;

    #[test]
    fn renders_go_template_features() {
        let mut info = serde_json::Map::new();
        info.insert(
            "items".into(),
            json!([
                {"name": "Foo", "archs": ["amd64", "arm64"]},
                {"name": "Bar", "archs": null}
            ]),
        );
        let source = "{{ $title := \"\" -}}\n{{ range $_, $item := .items -}}\n{{ if ne $title $item.name -}}\n{{ $title = $item.name -}}\n{{ range $arch := $item.archs -}}\n{{ $item.name | ToLower }}-{{ $arch }}\n{{ end -}}\n{{ end -}}\n{{ end }}";
        assert_eq!(render(source, &info).unwrap(), "foo-amd64\nfoo-arm64\n");
    }

    #[test]
    fn is_nil_detects_missing_index() {
        let mut info = serde_json::Map::new();
        info.insert("builds".into(), json!({"a": {"state": "success"}}));
        let source = "{{ $b := index $.builds \"missing\" }}{{ isNil $b }} {{ $b := index $.builds \"a\" }}{{ $b.state }}";
        assert_eq!(render(source, &info).unwrap(), "true success");
    }
}
