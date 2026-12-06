# syntax=docker/dockerfile:1
#
# service-engine, Node implementation.
#
#   DIALECT=all (default)   every driver: pg (PostgreSQL, PostGIS, Redshift),
#                           mysql2, tedious (SQL Server), oracledb, sqlite3
#   DIALECT=postgres | mysql | mssql | oracle | sqlite
#                           one driver (sqlite3 is always present: the
#                           service-engine package depends on it)
#
# Oracle needs no Instant Client: oracledb runs in thin mode.
# Multi-arch: see DOCKER_BUILDING.md (linux/amd64 and linux/arm64).

ARG NODE_VERSION=26
ARG DEBIAN=bookworm

FROM node:${NODE_VERSION}-${DEBIAN}-slim AS deps
ARG DIALECT=all
WORKDIR /app
# sqlite3 compiles from source when no prebuilt binary matches the platform
RUN apt-get update \
 && apt-get install -y --no-install-recommends python3 make g++ \
 && rm -rf /var/lib/apt/lists/*
COPY package.json package-lock.json ./
RUN --mount=type=cache,target=/root/.npm \
    npm ci --omit=dev --no-audit --no-fund
# keep only the driver for DIALECT
RUN --mount=type=cache,target=/root/.npm \
    set -eu; \
    case "$DIALECT" in \
      all)      remove="" ;; \
      postgres) remove="mysql2 tedious oracledb" ;; \
      mysql)    remove="pg tedious oracledb" ;; \
      mssql)    remove="pg mysql2 oracledb" ;; \
      oracle)   remove="pg mysql2 tedious" ;; \
      sqlite)   remove="pg mysql2 tedious oracledb" ;; \
      *) echo "unknown DIALECT '$DIALECT' (all, postgres, mysql, mssql, oracle, sqlite)" >&2; exit 1 ;; \
    esac; \
    if [ -n "$remove" ]; then npm uninstall --omit=dev --no-audit --no-fund $remove; fi

FROM node:${NODE_VERSION}-${DEBIAN}-slim
ARG DIALECT=all
ARG VERSION=2.0.0
LABEL org.opencontainers.image.title="service-engine" \
      org.opencontainers.image.description="REST, GraphQL & gRPC for your database (Node, ${DIALECT})" \
      org.opencontainers.image.source="https://github.com/sudowing/service-engine-docker" \
      org.opencontainers.image.version="${VERSION}" \
      org.opencontainers.image.licenses="MIT" \
      io.github.sudowing.service-engine.lang="node" \
      io.github.sudowing.service-engine.dialect="${DIALECT}"

ENV NODE_ENV=production \
    SERVICE_ENGINE_LANG=node \
    SERVICE_ENGINE_DIALECT=${DIALECT}
WORKDIR /app
COPY --from=deps /app/node_modules node_modules
COPY --from=deps /app/package.json package.json
COPY lib lib
COPY migrations migrations

USER node
EXPOSE 8080 50051
HEALTHCHECK --interval=30s --timeout=5s --start-period=30s --retries=3 \
  CMD ["node", "-e", "fetch('http://127.0.0.1:' + (process.env.REST_PORT || 8080) + '/healthz').then(r => process.exit(r.ok ? 0 : 1), () => process.exit(1))"]
CMD ["node", "lib/index.js"]
