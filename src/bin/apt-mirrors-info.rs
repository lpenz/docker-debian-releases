// Copyright (C) 2019 Leandro Lisboa Penz <lpenz@lpenz.org>
// This file is subject to the terms and conditions defined in
// file 'LICENSE', which is part of this source code package.

use chrono::{DateTime, NaiveDate, Utc};
use docker_debian_releases::common::{json_output, ReleaseInfo};
use regex::Regex;
use scraper::{Html, Selector};
use std::collections::HashMap;
use std::env;
use url::Url;

/// Collect same-host links under `page_url` from an APT directory listing.
fn get_links_from_url(page_url: &str) -> Result<Vec<String>, String> {
    let response = docker_debian_releases::http_agent()
        .get(page_url)
        .call()
        .map_err(|e| format!("{e}"))?;
    let status = response.status();
    let body = response
        .into_body()
        .read_to_string()
        .map_err(|e| format!("{e}"))?;
    if status != 200 {
        return Err(format!("GET {page_url}: status {status}"));
    }
    let base =
        Url::parse(&format!("{}/", page_url.trim_end_matches('/'))).map_err(|e| format!("{e}"))?;
    let selector = Selector::parse("a[href]").unwrap();
    let document = Html::parse_document(&body);
    let mut links = Vec::new();
    for element in document.select(&selector) {
        let Some(href) = element.value().attr("href") else {
            continue;
        };
        let Ok(link) = base.join(href) else {
            continue;
        };
        if link.host_str() != base.host_str() || !link.path().starts_with(base.path()) {
            continue;
        }
        let mut text = link.to_string();
        if text.ends_with('/') {
            text.pop();
        }
        links.push(text);
    }
    Ok(links)
}

/// Parse the fields we use from a `Release` file.
fn get_release_info(url: &str) -> Result<ReleaseInfo, String> {
    let response = docker_debian_releases::http_agent()
        .get(url)
        .call()
        .map_err(|e| format!("{e}"))?;
    let status = response.status();
    let body = response
        .into_body()
        .read_to_string()
        .map_err(|e| format!("{e}"))?;
    if status != 200 {
        return Err(format!("GET {url}: status {status}"));
    }
    let line_re = Regex::new(r"^([A-Z][a-z]+): (.*)$").unwrap();
    let mut ri = ReleaseInfo::default();
    // Go's bufio.Scanner strips '\n' but keeps '\r'; split('\n') does the same.
    for line in body.split('\n') {
        let Some(caps) = line_re.captures(line) else {
            continue;
        };
        let value = &caps[2];
        match &caps[1] {
            "Origin" => {
                ri.origin = if value == "Raspberry Pi Foundation" || value == "Raspberry Pi Ltd." {
                    "rpios".into()
                } else {
                    value.into()
                };
            }
            "Label" => ri.label = value.into(),
            "Suite" => ri.suite = value.into(),
            "Version" => ri.version = value.into(),
            "Codename" => ri.codename = value.into(),
            "Date" => {
                if let Some(date) = parse_release_date(value) {
                    ri.date = date;
                }
            }
            "Architectures" => {
                for arch in value.split(' ') {
                    if !arch.is_empty() && arch != "all" {
                        ri.architectures
                            .get_or_insert_with(Vec::new)
                            .push(arch.into());
                    }
                }
            }
            _ => {}
        }
    }
    if ri == ReleaseInfo::default() {
        return Err(format!("could not parse lines in {url}"));
    }
    Ok(ri)
}

/// Go layout: "Mon, _2 Jan 2006 15:04:05 MST".
fn parse_release_date(text: &str) -> Option<DateTime<Utc>> {
    let mut parts = text.split_whitespace();
    let _weekday = parts.next()?;
    let day = parts.next()?.parse::<u32>().ok()?;
    let month = month_number(parts.next()?)?;
    let year = parts.next()?.parse::<i32>().ok()?;
    let time = parts.next()?;
    let zone = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    let mut time_parts = time.split(':');
    let hour = time_parts.next()?.parse::<u32>().ok()?;
    let minute = time_parts.next()?.parse::<u32>().ok()?;
    let second = time_parts.next()?.parse::<u32>().ok()?;
    if time_parts.next().is_some() {
        return None;
    }
    if zone != "UTC" && zone != "GMT" {
        return None;
    }
    let naive = NaiveDate::from_ymd_opt(year, month, day)?.and_hms_opt(hour, minute, second)?;
    Some(naive.and_utc())
}

fn month_number(name: &str) -> Option<u32> {
    let names = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    names.iter().position(|n| *n == name).map(|i| i as u32 + 1)
}

fn collect_release_infos() -> Vec<ReleaseInfo> {
    let mirrors = [
        "http://archive.debian.org/debian",
        "http://deb.debian.org/debian",
        "http://ports.ubuntu.com/ubuntu-ports",
        "http://archive.ubuntu.com/ubuntu",
        "http://old-releases.ubuntu.com/ubuntu",
        "http://archive.raspbian.org/raspbian",
        "http://raspbian.raspberrypi.org/raspbian",
        "http://archive.raspberrypi.org/debian",
        "http://deb.devuan.org/merged",
        "http://deb.devuan.org/devuan",
    ];
    let mut release_infos: Vec<ReleaseInfo> = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();
    for mirror in mirrors {
        let url = format!("{mirror}/dists");
        let links = match get_links_from_url(&url) {
            Ok(links) => links,
            Err(err) => {
                eprintln!("warning: skipping {url}: {err}");
                continue;
            }
        };
        for link in links {
            let Ok(mut ri) = get_release_info(&format!("{link}/Release")) else {
                continue;
            };
            if ri.codename == "None" || ri.label == "None" {
                continue;
            }
            let key = format!("{ri:?}");
            if let Some(&i) = seen.get(&key) {
                let current = &mut release_infos[i];
                let urls = current.url.get_or_insert_with(Vec::new);
                if !urls.contains(&url) {
                    urls.push(url.clone());
                }
            } else {
                ri.url = Some(vec![url.clone()]);
                seen.insert(key, release_infos.len());
                release_infos.push(ri);
            }
        }
    }
    let now = Utc::now();
    release_infos.sort_by(|a, b| {
        if a.origin != b.origin {
            return a.origin.cmp(&b.origin);
        }
        // Ignore dates if both are from today.
        let a_today = (now - a.date).num_milliseconds() < 24 * 60 * 60 * 1000;
        let b_today = (now - b.date).num_milliseconds() < 24 * 60 * 60 * 1000;
        if (!a_today || !b_today) && a.date != b.date {
            return a.date.cmp(&b.date);
        }
        if a.version != b.version {
            let a_version = if a.version.is_empty() {
                "z"
            } else {
                &a.version
            };
            let b_version = if b.version.is_empty() {
                "z"
            } else {
                &b.version
            };
            return a_version.cmp(b_version);
        }
        if a.date != b.date {
            return a.date.cmp(&b.date);
        }
        a.codename.cmp(&b.codename)
    });
    release_infos
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.len() > 1 {
        panic!("could not parse {:?}", env::args().collect::<Vec<_>>());
    }
    let filename = args.first().cloned().unwrap_or_else(|| "-".into());
    json_output(filename, "releaseInfos", &collect_release_infos());
}
