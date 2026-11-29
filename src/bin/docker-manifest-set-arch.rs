// Copyright (C) 2020 Leandro Lisboa Penz <lpenz@lpenz.org>
// This file is subject to the terms and conditions defined in
// file 'LICENSE', which is part of this source code package.

use serde::Deserialize;
use serde_json::Value;
use std::fs::File;
use std::io::Read;
use tar::{Archive, Builder};

#[derive(Debug, Deserialize)]
struct ManifestEntry {
    #[serde(default, rename = "Config")]
    config: String,
}

fn tar_get_contents(filename: &str, entryname: &str) -> Vec<u8> {
    let file = File::open(filename).unwrap();
    let mut archive = Archive::new(file);
    for entry in archive.entries().unwrap() {
        let mut entry = entry.unwrap();
        if entry.header().path_bytes().as_ref() != entryname.as_bytes() {
            continue;
        }
        let mut contents = Vec::new();
        entry.read_to_end(&mut contents).unwrap();
        return contents;
    }
    panic!("{entryname} not found in {filename}");
}

fn tar_get_json(filename: &str, entryname: &str) -> Value {
    let contents = tar_get_contents(filename, entryname);
    serde_json::from_slice(&contents).unwrap()
}

fn push_field(out: &mut String, name: &str, value: &str) {
    if out.len() > 1 {
        out.push(',');
    }
    out.push('"');
    out.push_str(name);
    out.push_str("\":");
    out.push_str(value);
}

fn encode_config(arch: &str, config: &Value) -> Vec<u8> {
    let string_field = |name: &str| -> String {
        config
            .get(name)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned()
    };
    let value_field = |name: &str| -> String {
        serde_json::to_string(config.get(name).unwrap_or(&Value::Null)).unwrap()
    };
    let history = config.get("history").unwrap_or(&Value::Null);
    if !history.is_null() && !history.is_array() {
        panic!("invalid history in config");
    }

    // json.Marshal of the Go Config struct: all fields are emitted, in struct
    // declaration order, with zero values for missing fields.
    let mut out = String::from("{");
    push_field(
        &mut out,
        "architecture",
        &serde_json::to_string(arch).unwrap(),
    );
    push_field(
        &mut out,
        "comment",
        &serde_json::to_string(&string_field("comment")).unwrap(),
    );
    push_field(&mut out, "config", &value_field("config"));
    push_field(
        &mut out,
        "container_config",
        &value_field("container_config"),
    );
    push_field(&mut out, "created", &value_field("created"));
    push_field(&mut out, "docker_version", &value_field("docker_version"));
    push_field(
        &mut out,
        "history",
        &serde_json::to_string(history).unwrap(),
    );
    push_field(
        &mut out,
        "os",
        &serde_json::to_string(&string_field("os")).unwrap(),
    );
    push_field(&mut out, "rootfs", &value_field("rootfs"));
    out.push('}');
    out.into_bytes()
}

fn tar_copy_replace(infilename: &str, outfilename: &str, filename: &str, contents: &[u8]) {
    let outfile = File::create(outfilename).unwrap();
    let mut builder = Builder::new(outfile);
    let infile = File::open(infilename).unwrap();
    let mut archive = Archive::new(infile);
    for entry in archive.entries().unwrap() {
        let mut entry = entry.unwrap();
        let mut header = entry.header().clone();
        if entry.header().path_bytes().as_ref() == filename.as_bytes() {
            header.set_size(contents.len() as u64);
            header.set_cksum();
            builder.append(&header, contents).unwrap();
        } else {
            builder.append(&header, &mut entry).unwrap();
        }
    }
    builder.finish().unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 3 {
        panic!("could not parse {:?}", std::env::args().collect::<Vec<_>>());
    }
    let (arch, infilename, outfilename) = (&args[0], &args[1], &args[2]);
    let manifest_bytes = tar_get_contents(infilename, "manifest.json");
    let manifest: Vec<ManifestEntry> = serde_json::from_slice(&manifest_bytes).unwrap();
    let Some(first) = manifest.first() else {
        panic!("empty manifest in {infilename}");
    };
    let config = tar_get_json(infilename, &first.config);
    let contents = encode_config(arch, &config);
    tar_copy_replace(infilename, outfilename, &first.config, &contents);
}

#[cfg(test)]
mod tests {
    use super::encode_config;
    use serde_json::json;

    #[test]
    fn config_keeps_go_field_order() {
        let config = json!({"architecture": "amd64", "os": "linux", "config": {"Cmd": null}});
        let encoded = String::from_utf8(encode_config("arm64", &config)).unwrap();
        assert_eq!(
            encoded,
            "{\"architecture\":\"arm64\",\"comment\":\"\",\"config\":{\"Cmd\":null},\"container_config\":null,\"created\":null,\"docker_version\":null,\"history\":null,\"os\":\"linux\",\"rootfs\":null}"
        );
    }
}
