// Copyright (C) 2020 Leandro Lisboa Penz <lpenz@lpenz.org>
// This file is subject to the terms and conditions defined in
// file 'LICENSE', which is part of this source code package.

use docker_debian_releases::common::{read_release_info, BranchNames};
use std::collections::HashSet;
use std::env;
use std::process::Command;

fn git_all_branches() -> Vec<String> {
    let Ok(output) = Command::new("git")
        .arg("for-each-ref")
        // The quotes are intentional: the Go tool passes them as part of the
        // format argument, so each line of output is quoted as well.
        .arg("--format=\"%(refname:short)\"")
        .output()
    else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut ret = Vec::new();
    for line in text.split('\n') {
        let rev = line.replace("origin/", "");
        if rev.len() < 2 {
            continue;
        }
        ret.push(rev[1..rev.len() - 1].to_owned());
    }
    ret
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.len() != 1 {
        panic!(
            "usage: {} <release-info.json>",
            env::args().next().unwrap_or_default()
        );
    }
    let releases = read_release_info(&args[0]);
    let mut expected = HashSet::new();
    for ri in &releases {
        for branchname in ri.branch_names() {
            if !branchname.is_empty() {
                expected.insert(branchname);
            }
        }
    }
    for branch in ["HEAD", "master", "main", "devel", "gh-pages"] {
        expected.insert(branch.to_owned());
    }
    for branch in git_all_branches() {
        if !expected.contains(&branch) {
            eprintln!("Warning: found spurious branch {branch}");
        }
    }
}
