# docker-debian-releases

[![CI](https://github.com/lpenz/docker-debian-releases/actions/workflows/ci.yml/badge.svg)](https://github.com/lpenz/docker-debian-releases/actions/workflows/ci.yml)

This repository creates docker images of Debian-based system using
debootstrap, for various architectures, and uploads them
to [docker hub](https://hub.docker.com/r/lpenz/) using github actions.

## Organization

To avoid having to track the combinations of each distribution and
architecture manually, this repository gets the parameters of
debootstrap from the current branch name, and then scraps a list of
mirrors to figure out which ones to use. That way, to support a new
release, we have to simply push a new remote branch on top of HEAD.
The following scripts are in charge of this mechanism:

- [docker-create-debian-image](docker-create-debian-image): shell
  script that creates a docker image for a specific Debian or Ubuntu
  release, architecture and debootstrap variant.
- [branch-info](branch-info): python script that translates the name
  of the branch being pushed to all the information about the image to
  be built and deployed.
- [dockerhub-set-descriptions](src/bin/dockerhub-set-descriptions.rs):
  updates the short and long description of the image in docker hub
  after a new version is deployed.

The [status page](http://www.lpenz.org/docker-debian-releases/) is
also created by a github action, from information obtained from
scrapping all available mirrors. The following scripts are in
charge of this process:

- [apt-mirrors-info](src/bin/apt-mirrors-info.rs): scraps Debian
  and Ubuntu repositories and outputs a json with information about
  all releases it can find.
- [json-tmpl-render](src/bin/json-tmpl-render.rs): renders a
  template file with information from a json file.
- [index.md.tmpl](index.md.tmpl): template for the status page, which
  combines the information obtained by apt-mirrors-info and
  github-branch-workflow-run into a table of images and statuses with
  links to the corresponding build jobs.
- [SConstruct](SConstruct): scons script that builds the Rust tools
  and the generated files from them. Run `cargo test` to test the tools.
