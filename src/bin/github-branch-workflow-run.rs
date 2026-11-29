// Copyright (C) 2019 Leandro Lisboa Penz <lpenz@lpenz.org>
// This file is subject to the terms and conditions defined in
// file 'LICENSE', which is part of this source code package.

use chrono::DateTime;
use docker_debian_releases::common::{format_date, json_output, zero_date};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::env;

const URL_BASE: &str =
    "https://api.github.com/repos/lpenz/docker-debian-releases/actions/runs?per_page=100";

#[derive(Debug, Deserialize)]
struct WorkflowRuns {
    #[serde(default)]
    total_count: usize,
    #[serde(default)]
    workflow_runs: Vec<WorkflowRun>,
}

/// Deserialize a string field, treating `null` like a missing value.
///
/// GitHub returns `null` for fields such as `conclusion` while a run is still
/// in progress, which would otherwise fail the whole response.
fn deserialize_null_default<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(Option::<String>::deserialize(deserializer)?.unwrap_or_default())
}

#[derive(Debug, Deserialize)]
struct WorkflowRun {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    name: String,
    #[serde(
        default,
        rename = "head_branch",
        deserialize_with = "deserialize_null_default"
    )]
    head_branch: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    conclusion: String,
    #[serde(
        default,
        rename = "updated_at",
        deserialize_with = "deserialize_null_default"
    )]
    updated_at: String,
}

impl WorkflowRun {
    fn updated(&self) -> chrono::DateTime<chrono::Utc> {
        DateTime::parse_from_rfc3339(&self.updated_at)
            .map(|date| date.with_timezone(&chrono::Utc))
            .unwrap_or_else(|_| zero_date())
    }
}

#[derive(Debug, Serialize)]
struct BranchWorkflowRun {
    #[serde(rename = "Name")]
    name: String,
    #[serde(rename = "state")]
    state: String,
    #[serde(rename = "finished")]
    finished: String,
}

fn get_github_workflow_run(page: usize) -> Option<WorkflowRuns> {
    let url = format!("{URL_BASE}&page={page}");
    let mut request = docker_debian_releases::http_agent()
        .get(&url)
        .header("Accept", "application/vnd.github.v3+json")
        .header("User-Agent", "docker-debian-releases");
    if let Ok(token) = env::var("PERSONAL_TOKEN") {
        request = request.header("Authorization", format!("token {token}"));
    }
    let response = request.call().unwrap_or_else(|e| panic!("{e}"));
    let status = response.status();
    let body = response
        .into_body()
        .read_to_string()
        .unwrap_or_else(|e| panic!("{e}"));
    if status == 404 {
        return None;
    }
    if status != 200 {
        panic!("at {url} page {page} got status {status}; {body}");
    }
    Some(serde_json::from_str(&body).unwrap_or_else(|e| panic!("{e}")))
}

fn get_github_workflow_runs() -> WorkflowRuns {
    let Some(mut runs) = get_github_workflow_run(1) else {
        eprintln!("warning: could not fetch workflow runs");
        return WorkflowRuns {
            total_count: 0,
            workflow_runs: Vec::new(),
        };
    };
    let mut page = 2;
    while runs.workflow_runs.len() < runs.total_count {
        let Some(new_runs) = get_github_workflow_run(page) else {
            break;
        };
        if new_runs.workflow_runs.is_empty() {
            break;
        }
        runs.workflow_runs.extend(new_runs.workflow_runs);
        page += 1;
    }
    runs
}

fn get_branch_workflow_runs(runs: &WorkflowRuns) -> BTreeMap<String, BranchWorkflowRun> {
    let mut branches = BTreeMap::new();
    for info in &runs.workflow_runs {
        if info.name != "docker-build-distro" {
            continue;
        }
        let set_it = branches
            .get(&info.head_branch)
            .map(|existing: &BranchWorkflowRun| {
                DateTime::parse_from_rfc3339(&existing.finished)
                    .map(|date| date.with_timezone(&chrono::Utc))
                    .unwrap_or_else(|_| zero_date())
                    <= info.updated()
            })
            .unwrap_or(true);
        if set_it {
            branches.insert(
                info.head_branch.clone(),
                BranchWorkflowRun {
                    name: info.head_branch.clone(),
                    state: info.conclusion.clone(),
                    finished: format_date(&info.updated()),
                },
            );
        }
    }
    branches
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.len() > 1 {
        panic!("could not parse {:?}", env::args().collect::<Vec<_>>());
    }
    let filename = args.first().cloned().unwrap_or_else(|| "-".into());
    let runs = get_github_workflow_runs();
    let branches = get_branch_workflow_runs(&runs);
    json_output(filename, "branchWorkflowRuns", &branches);
}

#[cfg(test)]
mod tests {
    use super::{get_branch_workflow_runs, zero_date, WorkflowRun, WorkflowRuns};

    #[test]
    fn treats_null_string_fields_as_empty() {
        let json = r#"{
            "total_count": 1,
            "workflow_runs": [{
                "name": null,
                "head_branch": null,
                "conclusion": null,
                "updated_at": null
            }]
        }"#;
        let runs: WorkflowRuns = serde_json::from_str(json).unwrap();
        let run = &runs.workflow_runs[0];
        assert_eq!(run.name, "");
        assert_eq!(run.head_branch, "");
        assert_eq!(run.conclusion, "");
        assert_eq!(run.updated_at, "");
        assert_eq!(run.updated(), zero_date());
    }

    #[test]
    fn keeps_latest_run_per_branch() {
        let runs = WorkflowRuns {
            total_count: 3,
            workflow_runs: vec![
                WorkflowRun {
                    name: "docker-build-distro".into(),
                    head_branch: "debian-trixie-amd64".into(),
                    conclusion: "success".into(),
                    updated_at: "2025-01-01T00:00:00Z".into(),
                },
                WorkflowRun {
                    name: "other".into(),
                    head_branch: "debian-trixie-arm64".into(),
                    conclusion: "failure".into(),
                    updated_at: "2025-01-02T00:00:00Z".into(),
                },
                WorkflowRun {
                    name: "docker-build-distro".into(),
                    head_branch: "debian-trixie-amd64".into(),
                    conclusion: "failure".into(),
                    updated_at: "2025-01-03T00:00:00Z".into(),
                },
            ],
        };
        let branches = get_branch_workflow_runs(&runs);
        assert_eq!(branches.len(), 1);
        let branch = &branches["debian-trixie-amd64"];
        assert_eq!(branch.state, "failure");
        assert_eq!(branch.finished, "2025-01-03T00:00:00Z");
    }
}
