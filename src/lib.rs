// Copyright (C) 2019 Leandro Lisboa Penz <lpenz@lpenz.org>
// This file is subject to the terms and conditions defined in
// file 'LICENSE', which is part of this source code package.

//! Shared code for the docker-debian-releases command line tools.

pub mod common;
pub mod template;

/// Build an HTTP client with the same behavior as Go's `http.Get`: redirects
/// are followed and HTTP error statuses are returned as responses instead of
/// transport errors.
pub fn http_agent() -> ureq::Agent {
    ureq::config::Config::builder()
        .http_status_as_error(false)
        .build()
        .new_agent()
}

#[cfg(test)]
mod tests {
    use super::common::{self, zero_date, BranchNames, ReleaseInfo};

    #[test]
    fn branch_names() {
        let ri = ReleaseInfo {
            origin: "Debian".into(),
            codename: "trixie".into(),
            architectures: Some(vec!["amd64".into(), "arm64".into(), "all".into()]),
            ..Default::default()
        };
        assert_eq!(
            ri.branch_names(),
            vec![
                "debian-trixie-amd64",
                "debian-trixie-amd64-minbase",
                "debian-trixie-arm64",
                "debian-trixie-arm64-minbase",
                "debian-trixie-all",
                "debian-trixie-all-minbase",
            ]
        );
    }

    #[test]
    fn branch_names_skip_unusable() {
        let ri = ReleaseInfo {
            origin: "Ubuntu".into(),
            suite: "jammy-updates".into(),
            codename: "jammy".into(),
            architectures: Some(vec!["amd64".into()]),
            ..Default::default()
        };
        assert!(ri.branch_names().is_empty());
        let ri = ReleaseInfo {
            origin: "Ubuntu".into(),
            codename: "jammy".into(),
            architectures: Some(vec!["arm64-lomem".into()]),
            ..Default::default()
        };
        assert!(ri.branch_names().is_empty());
    }

    #[test]
    fn zero_date_is_go_zero_time() {
        assert_eq!(common::format_date(&zero_date()), "0001-01-01T00:00:00Z");
    }
}
