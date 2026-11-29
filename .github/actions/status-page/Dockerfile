FROM rust:1.88-trixie
LABEL org.opencontainers.image.authors="Leandro Lisboa Penz <lpenz@lpenz.org>"

ENV DEBIAN_FRONTEND=noninteractive
# The base image tracks Debian stable and pins Rust to the MSRV declared in
# Cargo.toml. Debian's own cargo is older, and downloading a toolchain with
# rustup at build time is not reliable from container actions.
# hadolint ignore=DL3008
RUN set -e -x; \
    apt-get update; \
    apt-get install -y --no-install-recommends \
        ca-certificates locales scons git ssh \
        gcc libc6-dev; \
    rm -rf /var/lib/apt/lists/*

# setup su and locale
RUN set -x -e; \
    sed -i '/pam_rootok.so$/aauth sufficient pam_permit.so' /etc/pam.d/su; \
    echo 'en_US.UTF-8 UTF-8' >> /etc/locale.gen; \
    locale-gen
ENV LC_ALL=en_US.UTF-8

ENV XDG_CACHE_HOME=/tmp

CMD ["scons"]
