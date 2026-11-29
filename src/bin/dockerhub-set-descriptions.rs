// Copyright (C) 2019 Leandro Lisboa Penz <lpenz@lpenz.org>
// This file is subject to the terms and conditions defined in
// file 'LICENSE', which is part of this source code package.

use std::env;

fn json_quote(value: &str) -> String {
    serde_json::to_string(value).unwrap()
}

fn docker_set_descriptions(
    token: &str,
    image: &str,
    description: &str,
    full_description: &str,
) -> Result<(), String> {
    // json.MarshalIndent with an empty indent still puts each key on its own line.
    let body = format!(
        "{{\n\"description\": {},\n\"full_description\": {},\n\"registry\": {}\n}}",
        json_quote(description),
        json_quote(full_description),
        json_quote("registry-1.docker.io"),
    );
    let url = format!("https://cloud.docker.com/v2/repositories/{image}/");
    let response = docker_debian_releases::http_agent()
        .patch(&url)
        .header("Content-Type", "application/json")
        .header("Authorization", format!("JWT {token}"))
        .header("User-Agent", "docker-debian-releases")
        .send(body)
        .map_err(|e| format!("{e}"))?;
    let status = response.status();
    response
        .into_body()
        .read_to_string()
        .map_err(|e| format!("{e}"))?;
    if status != 200 {
        return Err(format!("status: {status}"));
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.len() != 3 {
        panic!("could not parse {:?}", env::args().collect::<Vec<_>>());
    }
    let token = env::var("DOCKERHUB_TOKEN").unwrap_or_default();
    if let Err(err) = docker_set_descriptions(&token, &args[0], &args[1], &args[2]) {
        panic!("error setting descriptions: {err}");
    }
}
