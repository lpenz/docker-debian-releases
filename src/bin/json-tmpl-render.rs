// Copyright (C) 2019 Leandro Lisboa Penz <lpenz@lpenz.org>
// This file is subject to the terms and conditions defined in
// file 'LICENSE', which is part of this source code package.

use docker_debian_releases::template::render;
use std::env;
use std::fs;
use std::io::{self, Write};

fn parse_args(args: &[String]) -> (Vec<String>, String, String) {
    let mut jsons = Vec::new();
    let mut positionals = Vec::new();
    let mut i = 0;
    let mut flags_done = false;
    while i < args.len() {
        let arg = &args[i];
        if !flags_done && arg == "--" {
            flags_done = true;
            i += 1;
            continue;
        }
        if !flags_done && arg.starts_with('-') && arg != "-" {
            let (name, inline) = match arg.split_once('=') {
                Some((name, value)) => (name, Some(value.to_owned())),
                None => (arg.as_str(), None),
            };
            if name != "-json" && name != "--json" {
                panic!("flag provided but not defined: {name}");
            }
            let value = match inline {
                Some(value) => value,
                None => {
                    i += 1;
                    args.get(i)
                        .cloned()
                        .unwrap_or_else(|| panic!("flag needs an argument: {name}"))
                }
            };
            jsons.push(value);
            i += 1;
            continue;
        }
        positionals.extend(args[i..].iter().cloned());
        break;
    }
    if positionals.is_empty() || positionals.len() > 2 || positionals[0].is_empty() {
        panic!("could not parse {:?}", env::args().collect::<Vec<_>>());
    }
    let output = positionals.get(1).cloned().unwrap_or_else(|| "-".into());
    (jsons, positionals[0].clone(), output)
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let (json_files, template_file, output_file) = parse_args(&args);
    let mut info = serde_json::Map::new();
    for json_file in json_files {
        let text = fs::read_to_string(&json_file).unwrap();
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        let object = match value {
            serde_json::Value::Object(object) => object,
            _ => panic!("{json_file}: expected a JSON object"),
        };
        info.extend(object);
    }
    let source = fs::read_to_string(&template_file).unwrap();
    let result = render(&source, &info).unwrap_or_else(|e| panic!("{template_file}: {e}"));
    if output_file == "-" {
        print!("{result}");
        io::stdout().flush().unwrap();
    } else {
        fs::write(output_file, result).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::parse_args;

    #[test]
    fn accepts_repeated_json_flags() {
        let args = [
            "--json",
            "one.json",
            "-json",
            "two.json",
            "template.tmpl",
            "out.txt",
        ]
        .map(String::from);
        let (jsons, template, output) = parse_args(&args);
        assert_eq!(jsons, ["one.json", "two.json"]);
        assert_eq!(template, "template.tmpl");
        assert_eq!(output, "out.txt");
    }

    #[test]
    fn defaults_to_stdout() {
        let args = ["template.tmpl"].map(String::from);
        let (jsons, template, output) = parse_args(&args);
        assert!(jsons.is_empty());
        assert_eq!(template, "template.tmpl");
        assert_eq!(output, "-");
    }
}
