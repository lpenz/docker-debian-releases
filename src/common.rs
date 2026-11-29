// Copyright (C) 2019 Leandro Lisboa Penz <lpenz@lpenz.org>
// This file is subject to the terms and conditions defined in
// file 'LICENSE', which is part of this source code package.

use chrono::{DateTime, NaiveDate, SecondsFormat, Utc};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt::Display;
use std::fs;
use std::io::{self, Write};

/// The Go zero `time.Time`, used when a `Release` file has no valid `Date`.
pub fn zero_date() -> DateTime<Utc> {
    NaiveDate::from_ymd_opt(1, 1, 1)
        .unwrap()
        .and_hms_opt(0, 0, 0)
        .unwrap()
        .and_utc()
}

/// Format a date like Go's `time.Time` JSON marshalling (RFC3339Nano).
pub fn format_date(date: &DateTime<Utc>) -> String {
    let mut text = date.to_rfc3339_opts(SecondsFormat::Nanos, true);
    if let Some(dot) = text.find('.') {
        let end = text.find('Z').unwrap_or(text.len());
        let fraction = text[dot + 1..end].trim_end_matches('0');
        if fraction.is_empty() {
            text.replace_range(dot..end, "");
        } else {
            text.replace_range(dot..end, &format!(".{fraction}"));
        }
    }
    text
}

fn serialize_date<S: Serializer>(date: &DateTime<Utc>, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&format_date(date))
}

fn deserialize_date<'de, D: Deserializer<'de>>(d: D) -> Result<DateTime<Utc>, D::Error> {
    let text = String::deserialize(d)?;
    Ok(DateTime::parse_from_rfc3339(&text)
        .map(|date| date.with_timezone(&Utc))
        .unwrap_or_else(|_| zero_date()))
}

/// Metadata found in an APT `Release` file. Field names and order mirror the
/// Go struct, including JSON keys and `null` for missing slices.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ReleaseInfo {
    #[serde(default, rename = "Origin")]
    pub origin: String,
    #[serde(default, rename = "Label")]
    pub label: String,
    #[serde(default, rename = "Suite")]
    pub suite: String,
    #[serde(default, rename = "Version")]
    pub version: String,
    #[serde(default = "zero_date", rename = "Date")]
    #[serde(
        serialize_with = "serialize_date",
        deserialize_with = "deserialize_date"
    )]
    pub date: DateTime<Utc>,
    #[serde(default, rename = "Codename")]
    pub codename: String,
    #[serde(default, rename = "URL")]
    pub url: Option<Vec<String>>,
    #[serde(default, rename = "Architectures")]
    pub architectures: Option<Vec<String>>,
}

impl Default for ReleaseInfo {
    fn default() -> Self {
        Self {
            origin: String::new(),
            label: String::new(),
            suite: String::new(),
            version: String::new(),
            date: zero_date(),
            codename: String::new(),
            url: None,
            architectures: None,
        }
    }
}

pub trait BranchNames {
    /// Branch names from which images are built for this release.
    fn branch_names(&self) -> Vec<String>;
}

impl BranchNames for ReleaseInfo {
    fn branch_names(&self) -> Vec<String> {
        let mut ret = Vec::new();
        if self.suite.contains('-') {
            return ret;
        }
        for arch in self.architectures.as_deref().unwrap_or_default() {
            if arch.contains('-') {
                continue;
            }
            for suffix in ["", "-minbase"] {
                ret.push(format!(
                    "{}-{}-{}{}",
                    self.origin.to_lowercase(),
                    self.codename,
                    arch,
                    suffix
                ));
            }
        }
        ret
    }
}

/// Write `{"title": data}` as indented JSON, to stdout for `-` or a file.
pub fn json_output<T: Serialize, P: AsRef<std::path::Path>>(filename: P, title: &str, data: &T) {
    // Serialize the payload directly (not through serde_json::Value) so that
    // struct fields keep their declaration order, like Go's MarshalIndent.
    let payload = serde_json::to_string_pretty(data).unwrap();
    let mut lines = payload.lines();
    let mut text = format!(
        "{{\n  {}: {}",
        serde_json::to_string(title).unwrap(),
        lines.next().unwrap_or("null")
    );
    for line in lines {
        text.push_str("\n  ");
        text.push_str(line);
    }
    text.push_str("\n}\n");
    // encoding/json escapes these characters even in indented output.
    text = text
        .replace('&', "\\u0026")
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029");
    let filename = filename.as_ref().as_os_str().to_string_lossy();
    if filename.is_empty() || filename == "-" {
        print!("{text}");
        io::stdout().flush().unwrap();
    } else {
        fs::write(filename.as_ref(), text).unwrap();
    }
}

/// Read the `releaseInfos` key from a JSON file.
pub fn read_release_info<P: AsRef<std::path::Path>>(filename: P) -> Vec<ReleaseInfo> {
    let text = fs::read_to_string(filename).unwrap();
    let info: serde_json::Value = serde_json::from_str(&text).unwrap();
    let releases = info
        .get("releaseInfos")
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    serde_json::from_value(releases).unwrap()
}

/// Panic with the same message style as Go's `common.PanicIf`.
pub fn panic_if<T, E: Display>(result: Result<T, E>) -> T {
    match result {
        Ok(value) => value,
        Err(err) => panic!("{err}"),
    }
}

#[cfg(test)]
mod tests {
    use super::{format_date, json_output, ReleaseInfo};
    use chrono::DateTime;

    #[test]
    fn json_output_keeps_struct_field_order() {
        let releases = vec![ReleaseInfo {
            origin: "Debian".into(),
            label: "Debian".into(),
            version: "13".into(),
            codename: "trixie".into(),
            url: Some(vec!["http://deb.debian.org/debian/dists".into()]),
            ..Default::default()
        }];
        // json_output writes to stdout; check the serialization it uses.
        let payload = serde_json::to_string_pretty(&releases).unwrap();
        assert!(payload.starts_with("[\n  {\n    \"Origin\": \"Debian\",\n    \"Label\": \"Debian\",\n    \"Suite\": \"\",\n    \"Version\": \"13\",\n    \"Date\": \"0001-01-01T00:00:00Z\",\n    \"Codename\": \"trixie\","));
        assert!(payload.ends_with("\"Architectures\": null\n  }\n]"));
    }

    #[test]
    fn json_output_writes_a_file() {
        let path = std::env::temp_dir().join("docker-debian-releases-json-output-test.json");
        json_output(&path, "things", &vec![1, 2]);
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "{\n  \"things\": [\n    1,\n    2\n  ]\n}\n"
        );
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn json_output_escapes_html_characters() {
        let path = std::env::temp_dir().join("docker-debian-releases-json-escape-test.json");
        json_output(&path, "things", &vec!["a&b<c>d"]);
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "{\n  \"things\": [\n    \"a\\u0026b\\u003cc\\u003ed\"\n  ]\n}\n"
        );
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn date_format_trims_fractional_seconds() {
        let date = DateTime::parse_from_rfc3339("2025-01-02T03:04:05.120000000Z").unwrap();
        assert_eq!(
            format_date(&date.with_timezone(&chrono::Utc)),
            "2025-01-02T03:04:05.12Z"
        );
    }
}
