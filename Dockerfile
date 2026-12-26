# syntax=docker/dockerfile:1

# ==========================================
# Stage 1: System Base (Runtime Environment)
# ==========================================
FROM debian:bookworm-slim AS system-base

WORKDIR /app

# Install runtime utilities (essential for agentic coding & headless browser)
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    curl \
    bash \
    git \
    gh \
    python3 \
    python3-pip \
    python3-requests \
    sqlite3 \
    poppler-utils \
    ripgrep \
    fd-find \
    bat \
    jq \
    chromium \
    fonts-liberation \
    fonts-noto-color-emoji \
    && rm -rf /var/lib/apt/lists/* \
    && ln -sf /usr/bin/fdfind /usr/local/bin/fd \
    && ln -sf /usr/bin/batcat /usr/local/bin/bat

# Install modern Rust-based CLI tools (multi-arch static musl/official releases) for fast, low-token agent ops
RUN set -eu; \
    ARCH="$(dpkg --print-architecture)"; \
    case "$ARCH" in \
        amd64) RUST_TARGET="x86_64-unknown-linux-musl"; GNU_TARGET="x86_64-unknown-linux-gnu"; YQ_BIN="yq_linux_amd64" ;; \
        arm64) RUST_TARGET="aarch64-unknown-linux-musl"; GNU_TARGET="aarch64-unknown-linux-gnu"; YQ_BIN="yq_linux_arm64" ;; \
        *) echo "Unsupported arch: $ARCH" >&2; exit 1 ;; \
    esac; \
    TMPD="$(mktemp -d)"; \
    curl -fsSL "https://github.com/eza-community/eza/releases/download/v0.23.5/eza_${RUST_TARGET}.tar.gz" | tar -xz -C "$TMPD"; \
    install -m 0755 "$TMPD/eza" /usr/local/bin/eza; \
    curl -fsSL "https://github.com/bootandy/dust/releases/download/v1.2.8/dust-v1.2.8-${RUST_TARGET}.tar.gz" | tar -xz -C "$TMPD"; \
    install -m 0755 "$TMPD/dust-v1.2.8-${RUST_TARGET}/dust" /usr/local/bin/dust; \
    curl -fsSL "https://github.com/chmln/sd/releases/download/v1.1.0/sd-v1.1.0-${RUST_TARGET}.tar.gz" | tar -xz -C "$TMPD"; \
    install -m 0755 "$TMPD/sd-v1.1.0-${RUST_TARGET}/sd" /usr/local/bin/sd; \
    curl -fsSL "https://github.com/mikefarah/yq/releases/download/v4.55.1/${YQ_BIN}" -o /usr/local/bin/yq; \
    chmod 0755 /usr/local/bin/yq; \
    curl -fsSL "https://github.com/ast-grep/ast-grep/releases/download/0.51.4/app-${GNU_TARGET}.zip" -o "$TMPD/ast-grep.zip"; \
    python3 -m zipfile -e "$TMPD/ast-grep.zip" "$TMPD/ast-grep"; \
    install -m 0755 "$TMPD/ast-grep/ast-grep" /usr/local/bin/ast-grep; \
    rm -rf "$TMPD"; \
    for t in rg fd eza bat dust sd yq jq ast-grep; do "$t" --version >/dev/null; done

# Install global ignore rules, ripgrep config, and safe grep/find shims (prevent hangs across redeploys)
COPY docker/cli/aina.ignore /etc/aina.ignore
COPY docker/cli/ripgreprc /etc/ripgreprc
COPY docker/cli/grep-shim /usr/local/bin/grep
COPY docker/cli/find-shim /usr/local/bin/find
RUN chmod 0755 /usr/local/bin/grep /usr/local/bin/find

# Pre-install OLAP analytics engines for Parquet and tabular data
RUN pip install --no-cache-dir --break-system-packages duckdb pyarrow

# Install official Google Antigravity CLI (agy) — symlink avoids 270MB duplication & version split-brain
RUN curl -fsSL https://antigravity.google/cli/install.sh | bash && \
    ln -sf /root/.local/bin/agy /usr/local/bin/agy

# Create application directories & pip defaults
RUN mkdir -p /app/config /app/data /app/workspaces /app/scripts /app/assets /root/.gemini/antigravity-cli && \
    mkdir -p /etc/pip && printf "[global]\nbreak-system-packages = true\nuser = true\n" > /etc/pip.conf

# ==========================================
# Stage 2: Build Rust binary
# ==========================================
FROM rust:1-slim-bookworm AS builder

WORKDIR /usr/src/aina

# Cache dependencies layer
COPY Cargo.toml Cargo.lock ./
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/git \
    mkdir src && echo "fn main() {}" > src/main.rs && \
    echo "fn main() {}" > build.rs && \
    cargo build --release && \
    rm -rf src build.rs target/release/deps/aina* target/release/aina* target/release/build/aina*

# Copy compilation inputs (source code, build script, and compile-time baseline configuration)
# Declared after dependency cache layer so changing commit SHA never invalidates cargo deps cache
ARG AINA_GIT_COMMIT=""
ARG AINA_GIT_BRANCH=""
ARG SOURCE_COMMIT=""
ARG COOLIFY_BRANCH=""
COPY build.rs ./
COPY src/ ./src/
COPY config/activities.default.json ./config/activities.default.json
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/git \
    cargo build --release

# ==========================================
# Stage 3: Final Production Runtime
# ==========================================
FROM system-base AS runtime

WORKDIR /app

# Copy compiled Aina binary from builder
COPY --from=builder /usr/src/aina/target/release/aina /usr/local/bin/aina

# Copy application configuration, workspaces, skills, scripts, and assets
COPY config/ /app/config/
COPY workspaces/ /app/workspaces/
COPY skills/ /app/skills/
COPY scripts/ /app/scripts/
COPY assets/ /app/assets/
COPY docker-entrypoint.sh /usr/local/bin/docker-entrypoint.sh
RUN chmod +x /usr/local/bin/docker-entrypoint.sh /app/scripts/*.py 2>/dev/null || true

# Default environment configuration
ENV SERVER_HOST=0.0.0.0 \
    SERVER_PORT=8090 \
    TZ=Asia/Jakarta \
    AINA_TIMEZONE=Asia/Jakarta \
    AINA_LOCALE=id-ID \
    AINA_TIMEZONE_OFFSET=7 \
    AGENT_BINARY_PATH=/usr/local/bin/agy \
    AGENT_WORKSPACE=/app/workspaces/default \
    DATABASE_PATH=/app/data/aina.db \
    AGENT_PERSONA_FILE=/app/config/persona.md \
    AGENT_ORGANIZATION_FILE=/app/config/organization.md \
    PYTHONUSERBASE=/app/data/python-packages \
    PIP_BREAK_SYSTEM_PACKAGES=1 \
    PLAYWRIGHT_BROWSERS_PATH=/app/data/ms-playwright \
    UV_CACHE_DIR=/app/data/cache/uv \
    RIPGREP_CONFIG_PATH=/etc/ripgreprc \
    USE_BUILTIN_RIPGREP=0 \
    PATH="/app/data/bin:/app/data/python-packages/bin:/app/scripts:/root/.local/bin:/usr/local/bin:${PATH}"

EXPOSE 8090

HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD curl -f http://127.0.0.1:${SERVER_PORT:-8090}/health || exit 1

ENTRYPOINT ["/usr/local/bin/docker-entrypoint.sh"]
CMD ["aina"]
