FROM debian:trixie
LABEL org.opencontainers.image.authors="Leandro Lisboa Penz <lpenz@lpenz.org>"

ENV DEBIAN_FRONTEND noninteractive
# The base image tracks Debian stable; use its package versions on purpose.
# hadolint ignore=DL3008
RUN set -e -x; \
    apt-get update; \
    apt-get install -y --no-install-recommends \
        ca-certificates locales scons git ssh \
        golang golang-golang-x-net-dev; \
    rm -rf /var/lib/apt/lists/*

# setup su and locale
RUN set -x -e; \
    sed -i '/pam_rootok.so$/aauth sufficient pam_permit.so' /etc/pam.d/su; \
    echo 'en_US.UTF-8 UTF-8' >> /etc/locale.gen; \
    locale-gen
ENV LC_ALL=en_US.UTF-8

# setup Debian GOPATH
ENV GOPATH=/usr/share/go:/usr/share/gocode XDG_CACHE_HOME=/tmp

CMD ["scons"]
