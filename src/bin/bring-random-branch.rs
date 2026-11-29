// Copyright (C) 2020 Leandro Lisboa Penz <lpenz@lpenz.org>
// This file is subject to the terms and conditions defined in
// file 'LICENSE', which is part of this source code package.

use docker_debian_releases::common::{read_release_info, BranchNames, ReleaseInfo};
use std::env;
use std::process::Command;

fn git_rev_parse(rev: &str) -> String {
    let Ok(output) = Command::new("git").arg("rev-parse").arg(rev).output() else {
        return String::new();
    };
    if !output.status.success() {
        return String::new();
    }
    let text = String::from_utf8_lossy(&output.stdout);
    text.split('\n').next().unwrap_or("").to_owned()
}

fn bring_branches_codename(releases: &[ReleaseInfo], codename: &str) {
    let mut done = std::collections::HashSet::new();
    for ri in releases {
        if ri.codename != codename {
            continue;
        }
        for branchname in ri.branch_names() {
            if branchname.is_empty() || !done.insert(branchname.clone()) {
                continue;
            }
            println!("+ git push -f origin HEAD:{branchname}");
            let status = Command::new("git")
                .args(["push", "-f", "origin", &format!("HEAD:{branchname}")])
                .status()
                .unwrap();
            if !status.success() {
                panic!("git push failed for {branchname}: {status}");
            }
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.len() != 1 {
        panic!(
            "usage: {} <release-info.json>",
            env::args().next().unwrap_or_default()
        );
    }
    let head = git_rev_parse("HEAD");
    if head.is_empty() {
        panic!("invalid HEAD");
    }
    let releases = read_release_info(&args[0]);
    let mut moved = Vec::new();
    let mut new = Vec::new();
    for ri in &releases {
        for branchname in ri.branch_names() {
            if branchname.is_empty() {
                continue;
            }
            let rev = git_rev_parse(&format!("origin/{branchname}"));
            if rev.is_empty() {
                println!("New release found! {branchname}");
                new.push(ri.clone());
                break;
            }
            if rev != head {
                moved.push(ri.clone());
                break;
            }
        }
    }
    let (label, set) = if !new.is_empty() {
        ("NEW", new)
    } else if !moved.is_empty() {
        ("OLD", moved)
    } else {
        println!("No branches to bring");
        return;
    };
    let i = rand::random_range(0..set.len());
    let chosen = set[i].codename.clone();
    println!("Bringing {label} codename {chosen} at index {i}");
    bring_branches_codename(&releases, &chosen);
}
