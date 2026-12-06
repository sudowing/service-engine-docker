# syntax=docker/dockerfile:1
#
# service-engine, Rust implementation.
#
#   DIALECT=all (default)   every dialect: PostgreSQL (PostGIS, Redshift),
#                           MySQL, SQL Server, SQLite and Oracle
#   DIALECT=postgres | mysql | mssql | oracle | sqlite
#                           one dialect
#
# Oracle (in `all` and `oracle`) adds Oracle Instant Client Basic Lite and
# libaio; the other dialects are pure Rust and need neither.
#
# Multi-arch: the compiler always runs on the build machine's own platform
# and cross-compiles for TARGETARCH (linux/amd64, linux/arm64), so no Rust
# code is compiled under emulation. See DOCKER_BUILDING.md.

ARG RUST_VERSION=1.100
ARG DEBIAN=bookworm

# ---------------------------------------------------------------- build ----
FROM --platform=$BUILDPLATFORM rust:${RUST_VERSION}-${DEBIAN} AS build
ARG TARGETARCH
ARG DIALECT=all
# default: the version in Cargo.lock
ARG SERVICE_ENGINE_VERSION=
WORKDIR /src

# cross toolchain for TARGETARCH (nothing to add when it matches the builder)
RUN set -eux; \
    case "$TARGETARCH" in \
      amd64) triple=x86_64-unknown-linux-gnu;  gcc=x86-64 ;; \
      arm64) triple=aarch64-unknown-linux-gnu; gcc=aarch64 ;; \
      *) echo "unsupported TARGETARCH '$TARGETARCH' (amd64, arm64)" >&2; exit 1 ;; \
    esac; \
    if [ "$(dpkg --print-architecture)" != "$TARGETARCH" ]; then \
      apt-get update; \
      apt-get install -y --no-install-recommends gcc-$gcc-linux-gnu libc6-dev-$TARGETARCH-cross; \
      rm -rf /var/lib/apt/lists/*; \
    fi; \
    rustup target add $triple; \
    echo $triple > /triple
ENV CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=x86_64-linux-gnu-gcc \
    CC_x86_64_unknown_linux_gnu=x86_64-linux-gnu-gcc \
    CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc \
    CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc \
    CARGO_TARGET_DIR=/src/target

COPY Cargo.toml Cargo.lock ./
COPY src src
# the server, and the `service-engine migrate` command, with the same features
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,target=/src/target,id=service-engine-rust-target-$TARGETARCH,sharing=locked \
    set -eux; \
    case "$DIALECT" in \
      all) features=postgres,mysql,sqlite,mssql,oracle ;; \
      postgres|mysql|mssql|oracle|sqlite) features=$DIALECT ;; \
      *) echo "unknown DIALECT '$DIALECT' (all, postgres, mysql, mssql, oracle, sqlite)" >&2; exit 1 ;; \
    esac; \
    triple=$(cat /triple); \
    cargo build --release --locked --target $triple --no-default-features --features $features; \
    mkdir -p /out/bin; \
    cp target/$triple/release/service-engine-docker /out/bin/; \
    # the CLI at the library's version, as Cargo.lock records it
    version=${SERVICE_ENGINE_VERSION:-$(sed -n '/^name = "service-engine"$/{n;s/^version = "\(.*\)"$/\1/p}' Cargo.lock)}; \
    cargo install service-engine --version "=$version" --locked --root /out \
      --target $triple --no-default-features --features $features

# ------------------------------------------------ oracle instant client ----
# downloaded on the build platform; only `all` and `oracle` get the files
FROM --platform=$BUILDPLATFORM debian:${DEBIAN}-slim AS instantclient
ARG TARGETARCH
ARG DIALECT=all
ARG INSTANT_CLIENT_VERSION=23.26.0.0.0
RUN set -eux; \
    mkdir -p /opt/oracle/instantclient; \
    case "$DIALECT" in all|oracle) ;; *) exit 0 ;; esac; \
    case "$TARGETARCH" in amd64) arch=x64 ;; arm64) arch=arm64 ;; esac; \
    dir=$(echo "$INSTANT_CLIENT_VERSION" | tr -d . | cut -c1-7); \
    apt-get update; \
    apt-get install -y --no-install-recommends ca-certificates curl unzip; \
    curl -fsSL -o /tmp/ic.zip \
      "https://download.oracle.com/otn_software/linux/instantclient/$dir/instantclient-basiclite-linux.$arch-$INSTANT_CLIENT_VERSION.zip"; \
    unzip -q /tmp/ic.zip -d /tmp/ic; \
    mv /tmp/ic/instantclient_*/* /opt/oracle/instantclient/; \
    cd /opt/oracle/instantclient; \
    rm -f *.jar adrci genezi uidrvci *jdbc* *mysql*

# -------------------------------------------------------------- runtime ----
FROM debian:${DEBIAN}-slim
ARG DIALECT=all
ARG VERSION=2.0.0
LABEL org.opencontainers.image.title="service-engine" \
      org.opencontainers.image.description="REST, GraphQL & gRPC for your database (Rust, ${DIALECT})" \
      org.opencontainers.image.source="https://github.com/sudowing/service-engine-docker" \
      org.opencontainers.image.version="${VERSION}" \
      org.opencontainers.image.licenses="MIT" \
      io.github.sudowing.service-engine.lang="rust" \
      io.github.sudowing.service-engine.dialect="${DIALECT}"

RUN set -eux; \
    packages="ca-certificates"; \
    case "$DIALECT" in all|oracle) packages="$packages libaio1" ;; esac; \
    apt-get update; \
    apt-get install -y --no-install-recommends $packages; \
    rm -rf /var/lib/apt/lists/*; \
    useradd --uid 1000 --user-group --no-create-home --home-dir /app app

COPY --from=instantclient /opt/oracle /opt/oracle
COPY --from=build /out/bin/ /usr/local/bin/
WORKDIR /app
COPY config config
COPY migrations migrations

ENV LD_LIBRARY_PATH=/opt/oracle/instantclient \
    NODE_ENV=production \
    SERVICE_ENGINE_LANG=rust \
    SERVICE_ENGINE_DIALECT=${DIALECT}
USER app
EXPOSE 8080 50051
HEALTHCHECK --interval=30s --timeout=5s --start-period=30s --retries=3 \
  CMD ["service-engine-docker", "--healthcheck"]
CMD ["service-engine-docker"]
