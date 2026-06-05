# Extends the xpai AI assistant base image with the Rust toolchain needed for
# the Des Moines Water Quality puller: a Cargo workspace with a native CLI crate
# and a browser-wasm crate, plus a zero-dependency static server for the web/ page.
# Base image provides: Claude Code CLI, git, curl, jq, ripgrep, fd.
# See: https://github.com/rise8-us/xpai-ai-assistant-container
FROM ghcr.io/rise8-us/xpai/ai-assistant-home@sha256:0d00849186a35f2c8edb954202d5e41003d0173133451985102163bbf02754ca

USER root

# Build prerequisites for the Rust workspace:
#  - build-essential + pkg-config + libssl-dev: compiling native crates. ureq
#    (the CLAUDE.md default) links rustls and needs none of this, but reqwest
#    with native-tls links system OpenSSL, so install it to keep that door open.
#  - python3: stdlib http.server is enough to serve the static web/ page locally,
#    so no Node/bundler is pulled in just to host a few files.
#  - procps + lsof: process/port inspection while developing.
#  - gh: GitHub CLI.
RUN chmod 1777 /tmp && \
    apt-get update && \
    DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
        build-essential \
        pkg-config \
        libssl-dev \
        python3 \
        procps \
        lsof \
        && \
    curl -fsSL https://cli.github.com/packages/githubcli-archive-keyring.gpg \
        -o /usr/share/keyrings/githubcli-archive-keyring.gpg && \
    echo "deb [arch=$(dpkg --print-architecture) signed-by=/usr/share/keyrings/githubcli-archive-keyring.gpg] https://cli.github.com/packages stable main" \
        > /etc/apt/sources.list.d/github-cli.list && \
    apt-get update && \
    apt-get install -y gh && \
    apt-get clean && \
    rm -rf /var/lib/apt/lists/*

ARG USER_UID=502
ARG USER_GID=20

# Align aiAssistant's UID/GID with the host bind-mount owner so the container
# user can write into the workspace. Defaults match macOS (uid 502 / staff gid 20);
# override via build args from devcontainer.json for other hosts.
RUN existing_group="$(getent group ${USER_GID} | cut -d: -f1)"; \
    if [ -n "$existing_group" ] && [ "$existing_group" != "aiAssistant" ]; then \
        usermod -g ${USER_GID} aiAssistant; \
    else \
        groupmod -g ${USER_GID} aiAssistant; \
    fi && \
    usermod -u ${USER_UID} aiAssistant && \
    chown -R ${USER_UID}:${USER_GID} /home/aiAssistant

# Rust lives under /opt/rust (owned by aiAssistant so cargo can write its
# registry and build caches) and is installed via rustup, so toolchains and the
# wasm target stay manageable. RUSTUP_HOME/CARGO_HOME are pinned here so they're
# stable mount points for the named cache volumes declared in devcontainer.json.
ENV RUSTUP_HOME=/opt/rust/rustup \
    CARGO_HOME=/opt/rust/cargo \
    PATH=/opt/rust/cargo/bin:${PATH}

RUN mkdir -p /opt/rust && chown -R aiAssistant:aiAssistant /opt/rust

USER aiAssistant

# Stable toolchain + rustfmt/clippy for the native CLI and core crates, the
# wasm32-unknown-unknown target for the browser crate, and wasm-pack (prebuilt
# binary via the official installer — no slow from-source compile) for
# `wasm-pack build --target web`.
RUN curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs | \
        sh -s -- -y --no-modify-path --default-toolchain stable --profile minimal && \
    rustup component add rustfmt clippy && \
    rustup target add wasm32-unknown-unknown && \
    curl --proto '=https' --tlsv1.2 -fsSL \
        https://rustwasm.github.io/wasm-pack/installer/init.sh | sh
