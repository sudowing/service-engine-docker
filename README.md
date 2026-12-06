# Service Engine Docker: `REST`, `GraphQL` & `gRPC` for your database

![service-engine promo art](https://raw.githubusercontent.com/sudowing/service-engine/master/assets/img/readme/service-engine_art.png "Service-Engine | Promo Poster (GraphQL, gRPC & REST)")

A ready-to-run [**service-engine**](https://github.com/sudowing/service-engine), published as [`sudowing/service-engine`](https://hub.docker.com/r/sudowing/service-engine). Point it at a database with environment variables, add migrations, and it serves `REST`, `GraphQL` and `gRPC` CRUD for every table, view and materialized view. You write no application code.

There are two implementations. They serve the same interfaces and read the same environment variables:

- **`node`**: the [service-engine npm package](https://www.npmjs.com/package/service-engine) v2, with [knex](https://knexjs.org) migrations.
- **`rust`**: the [service-engine crates](https://crates.io/crates/service-engine) v2, as a single native binary with a smaller footprint, plus `.sql`-file migrations.

Each implementation is published once per database dialect, plus one **superset** image with every dialect. All images are multi-arch (`linux/amd64`, `linux/arm64`).

#  <a id="table-of-contents"></a>Table of Contents

* [Image Matrix](#image_matrix)
* [Run via Docker](#run_via_docker)
* [Configuration](#configuration)
* [Schema Migrations](#schema_migrations)
* [Health Checks](#health_checks)
* [Oracle](#oracle)
* [Run Without Docker](#run_without_docker)
* [API Docs & Tooling](#api_documentation)
* [Building the Images](#building_images)
* [Upgrading from 1.x](#upgrading)
* [Repository Layout](#repository_layout)
* [Versioning & License](#versioning)

# <a id="image_matrix"></a>Image Matrix

Every tag names a **language**, and optionally a **dialect**: `sudowing/service-engine:<lang>` (superset) or `:<lang>-<dialect>`.

|  | superset | postgres | redshift | mysql | mssql | oracle | sqlite |
|---|---|---|---|---|---|---|---|
| **node** | `node` | `node-postgres` | `node-redshift` | `node-mysql` | `node-mssql` | `node-oracle` | `node-sqlite` |
| **rust** | `rust` | `rust-postgres` | `rust-redshift` | `rust-mysql` | `rust-mssql` | `rust-oracle` | `rust-sqlite` |

That's 12 images, each a multi-arch manifest, so Docker pulls the right architecture. Redshift speaks the Postgres protocol, so `<lang>-redshift` isn't a separate image: it's another tag on `<lang>-postgres`.

| `DB_CLIENT` | Database | Dialect tag | `node` driver | `rust` |
|---|---|---|---|---|
| `pg` | PostgreSQL (+ PostGIS) | `postgres` | `pg` | `postgres` feature |
| `redshift` | Amazon Redshift | `postgres` / `redshift` | `pg` | `postgres` feature |
| `mysql2` | MySQL | `mysql` | `mysql2` | `mysql` feature |
| `mssql` | SQL Server | `mssql` | `tedious` | `mssql` feature |
| `oracledb` | Oracle | `oracle` | `oracledb` (thin mode) | `oracle` feature + Instant Client |
| `sqlite3` | SQLite | `sqlite` | `sqlite3` | `sqlite` feature |

- **Superset images** (`node`, `rust`) work with any `DB_CLIENT`. Use them to try things out, or when one build serves several databases.
- **Dialect images** contain only one database's driver. They're smaller, with fewer dependencies to patch, so they're the better choice in production. Asked for any other database, they fail at startup with an error naming the missing driver or feature. The exception: every Node image can open SQLite, because the npm package depends on its driver.
- **Version tags:** every image is also tagged `2.0.0-<tag>` (never moves), `2.0-<tag>` and `2-<tag>`. Pin one in production.
- **`latest`**, and the plain `2`, `2.0` and `2.0.0` tags, point to the **`node`** superset, so 1.x users pulling `:latest` still get a Node image with knex migrations.
- **Which language?**
  - Choose `node` if you have 1.x knex migrations or JavaScript customizations.
  - Choose `rust` for new services.
  - Their migration formats differ (see [Schema Migrations](#schema_migrations)), so use one per database.

# <a id="run_via_docker"></a>Run via Docker

Copy [`env.template`](./env.template) to `.env`, set the `DB_*` variables, and run an image:

```sh
# Rust, Postgres image, with your migrations and configuration
docker run --rm -d --env-file .env -p 8080:8080 -p 50051:50051 \
	-v $(pwd)/rust/config:/app/config \
	-v $(pwd)/rust/migrations:/app/migrations \
	sudowing/service-engine:rust-postgres

# Node superset image: mount any of lib/*.js or lib/metadata.json the same way
docker run --rm -d --env-file .env -p 8080:8080 -p 50051:50051 \
	-v $(pwd)/node/lib/metadata.json:/app/lib/metadata.json \
	-v $(pwd)/node/lib/permissions.js:/app/lib/permissions.js \
	-v $(pwd)/node/migrations:/app/migrations \
	sudowing/service-engine:node
```

| URL | |
|---|---|
| http://localhost:8080/healthz, `/readyz` | liveness, and readiness (database, pool, gRPC) |
| http://localhost:8080/openapi, `/proto`, `/schema` | OpenAPI 3, the gRPC `.proto`, the GraphQL SDL |
| http://localhost:8080/some-app-service/service/ | REST (`some-app-service` is `appShortName` in `metadata.json`) |
| http://localhost:8080/some-app-service/graphql/ | GraphQL (the trailing slash is required) |
| `localhost:50051` | gRPC |

- **GraphQL introspection** is off under the default `NODE_ENV=production`. Set `NODE_ENV=development` to explore the schema.
- **`DB_HOST`** is an IP address, a host name, or a container name on the same Docker network (`--network`). Inside the container, `localhost` is the service itself.
- **No authentication is built in.** Put the service behind a gateway, and don't expose the gRPC port or the `/debug/` routes. See the [deployment requirements](https://github.com/sudowing/service-engine#design-philosophy_deployment-requirements).

# <a id="configuration"></a>Configuration

## <a id="configuration-env"></a>Environment Variables

Both implementations read these. [`env.template`](./env.template) has an example block for each database.

| Variable | Default | |
|---|---|---|
| `REST_PORT`, `GRPC_PORT` | `8080`, `50051` | |
| `PAGINATION_LIMIT` | `250` | default and maximum page size |
| `NODE_ENV` | `production` | `development` enables GraphQL introspection |
| `APP_VERSION` | image version | `serviceVersion` in `/healthz` |
| `MIGRATIONS` | on | `false` skips migrations on startup |
| `MIGRATIONS_DIR` | `/app/migrations` | |
| `DB_MIGRATIONS_TABLE` | `migrations` | tracking table, hidden from the API |
| `MIGRATIONS_LOCK_TIMEOUT` | `60` | seconds to wait for another replica's lock (`0` = forever) |
| `DB_CLIENT` | required | `pg`, `redshift`, `mysql2`, `mssql`, `oracledb`, `sqlite3` (aliases: `postgres`, `mysql`, `tedious`, `oracle`, `sqlite`) |
| `DB_HOST`, `DB_PORT` | `127.0.0.1`, the client's port | |
| `DB_USER`, `DB_PASSWORD`, `DB_DATABASE` | | |
| `DB_FILENAME` | | SQLite file |
| `DB_SSL`, `DB_SSL_REJECT_UNAUTHORIZED` | `false`, `true` | TLS for Postgres, Redshift, MySQL |
| `DB_ENCRYPT`, `DB_TRUST_SERVER_CERTIFICATE` | `true`, `false` | TLS for SQL Server |
| `DB_CONNECT_STRING` | `<host>:<port>/<database>` | Oracle |
| `DB_POOL_MAX` | `10` | pool size |
| `DB_POOL_MIN`, `DB_SCHEMA`, `DB_SOCKETPATH` | | Node only (knex) |
| `CONFIG_DIR`, `LOG_FORMAT`, `RUST_LOG` | `/app/config`, `bunyan`, `info` | Rust only |

## <a id="configuration-node"></a>Customizing the Node Image

Mount your own files over `/app/lib`, as with 1.x. Each file is one `ignite()` option:

- [`metadata.json`](./node/lib/metadata.json): `appShortName` (the route prefix and gRPC service name), title and contact details.
- [`permissions.js`](./node/lib/permissions.js): system and per-resource permissions, with `permit()`.
- [`middleware.js`](./node/lib/middleware.js): search payload transforms.
- [`redactions.js`](./node/lib/redactions.js): columns never returned.
- [`complex_resources.js`](./node/lib/complex_resources.js): subqueries.

The service-engine README documents [permissions](https://github.com/sudowing/service-engine#application-configurations_permissions), [middleware](https://github.com/sudowing/service-engine#application-configurations_middleware), [complex resources](https://github.com/sudowing/service-engine#application-configurations_complex-resources-subqueries) and [redactions](https://github.com/sudowing/service-engine#application-configurations_redacted_fields).

## <a id="configuration-rust"></a>Customizing the Rust Image

Mount JSON files into `/app/config`. A missing file means the default.

| File | Example |
|---|---|
| [`metadata.json`](./rust/config/metadata.json) | `{ "appShortName": "my-app", "title": "My App" }` |
| [`permissions.json`](./rust/config/permissions.json) | `{ "system": "r", "resources": { "public_accounts": "crud", "public_audit": "none" } }` (the letters `c`, `r`, `u`, `d`, or `"none"`) |
| [`redactions.json`](./rust/config/redactions.json) | `{ "public_users": ["password_hash"] }` |
| [`complex_resources.json`](./rust/config/complex_resources.json) | `[{ "topResourceName": "…", "subResourceName": "…", "calculatedFields": { "n": "count(*)" }, "groupBy": ["state"] }]` |

- **Search middleware is code:** edit [`rust/src/middleware.rs`](./rust/src/middleware.rs), then [build your own image](./DOCKER_BUILDING.md).
- **`LOG_FORMAT=bunyan`** (the default) writes the Node image's bunyan JSON lines, so one log pipeline parses both images. `json` and `text` use `tracing` instead.
- **`RUST_LOG`** filters the image's own messages, which go to stderr.

# <a id="schema_migrations"></a>Schema Migrations

Pending migrations in `/app/migrations` run on startup, before the schema is read, so changes are published immediately.

|  | `node` | `rust` |
|---|---|---|
| Format | `<ts>_<id>_<name>.js`, with SQL in `sql/<id>/up` and `down` | directory `<ts>_<id>_<name>/`, with `up/*.sql` and `down/*.sql` |
| Command | `npm run migrate:<cmd>` (knex) | `service-engine migrate <cmd>` |

The tracking tables aren't interchangeable, so **one implementation owns a database's migrations**. Run the other with `MIGRATIONS=false`.

## <a id="schema_migrations-node"></a>Node: knex

Commands: `migrate:new <words>` (a `.js` file plus `sql/<id>/{up,down}`, copied from `migrations/template/`), `migrate:make`, `latest`, `rollback`, `rollback-all`, `up`, `down`, `list`, `unlock`.

```sh
cd node && npm run migrate:new atlanta braves
docker run --rm --env-file .env -v $(pwd)/node/migrations:/app/migrations sudowing/service-engine:node npm run migrate:list
```

The SQL files in `sql/<id>/up` and `down` run in sorted order, so number them (`01_`, `02_`).

## <a id="schema_migrations-rust"></a>Rust: SQL Files

The image includes the `service-engine` CLI, which reads the same `DB_*` variables. Commands:

- `create <words>`: a new migration, copying `migrations/template/` if it exists. Needs no database.
- `latest`: everything pending, as one batch.
- `up`, `down`: one migration.
- `rollback`: the last batch.
- `rollback-all`
- `list`: applied, pending, and who holds the lock.
- `status`: exits 1 when migrations are pending, for a CI or deploy gate.
- `unlock`

```sh
docker run --rm --env-file .env -v $(pwd)/rust/migrations:/app/migrations sudowing/service-engine:rust service-engine migrate list
# create files as yourself
docker run --rm --user $(id -u):$(id -g) -v $(pwd)/rust/migrations:/app/migrations sudowing/service-engine:rust service-engine migrate create add users
```

- Files run in name order, so zero-pad them (`001_`).
- Each file is one query. Oracle takes one statement per file, without a trailing `;`.
- Each migration runs in a transaction. Oracle and MySQL commit DDL immediately, so a failed migration there can leave part of it applied.

The [service-engine-rs README](https://github.com/sudowing/service-engine-rs#schema-migrations) covers every error message.

## <a id="schema_migrations-replicas"></a>Several Replicas

Containers that start together take turns. One applies the migrations, and the others wait up to `MIGRATIONS_LOCK_TIMEOUT` seconds, then find nothing left to apply and start. A lock left by a killed container is cleared with `migrate unlock`.

[`docs/SQL_STYLEGUIDE.md`](./docs/SQL_STYLEGUIDE.md) is a SQL style guide, forked from [GitLab's](https://about.gitlab.com/handbook/business-ops/data-team/platform/sql-style-guide/).

# <a id="health_checks"></a>Health Checks

Each image has a Docker `HEALTHCHECK` on `/healthz`. The Rust one uses `service-engine-docker --healthcheck`, which needs no shell or `curl`. In Kubernetes, probe directly:

```yaml
livenessProbe:  { httpGet: { path: /healthz, port: 8080 } }
readinessProbe: { httpGet: { path: /readyz,  port: 8080 } }   # or { grpc: { port: 50051 } }
```

See [Health Probes](https://github.com/sudowing/service-engine#application-recommendations_health-probes).

# <a id="oracle"></a>Oracle

- **`node` images** use `oracledb` thin mode, so no Oracle client is needed.
- **`rust` and `rust-oracle`** include [Instant Client](https://www.oracle.com/database/technologies/instant-client.html) Basic Lite and `libaio`, for both architectures. It's distributed under the [Oracle Free Use Terms](https://www.oracle.com/downloads/licenses/oracle-free-license.html).
- **Names are upper case:** Oracle reports unquoted identifiers that way, so a table `users` in schema `APP` becomes the resource `APP_USERS`, with columns such as `ID`.

# <a id="run_without_docker"></a>Run Without Docker

`.env` is read from the repo root, or from `$ENV_FILE`. Variables already set take precedence.

```sh
cd node && npm ci && npm start                                         # Node 24+
cd rust && cargo run --release                                         # Rust 1.100+, every dialect
cd rust && cargo run --release --no-default-features --features postgres
```

The Rust app's Oracle support needs Instant Client on `LD_LIBRARY_PATH` (`DYLD_LIBRARY_PATH` on macOS).

# <a id="api_documentation"></a>API Docs & Tooling

- **Swagger UI:** `cd node && npm run api-docs`, then open http://localhost:8088.
- **Insomnia:** import [`docs/insomnia.service.json`](./docs/insomnia.service.json) for the framework's calls. Insomnia can also generate REST calls from `/openapi`.
- **Static HTML:** `cd node && npm run make:api-md` writes `docs/service.md` for [Shins](https://github.com/Mermade/shins). I use `--inline`.

# <a id="building_images"></a>Building the Images

[DOCKER_BUILDING.md](./DOCKER_BUILDING.md) covers building and publishing the multi-arch matrix with [`docker-bake.hcl`](./docker-bake.hcl):

```sh
docker buildx bake --print          # every image and tag
docker buildx bake rust-postgres    # one image
docker buildx bake --push           # all 12, both architectures
```

# <a id="upgrading"></a>Upgrading from 1.x

- **Tags:** `latest` and `2.x` point to the `node` superset. New tags name a language and dialect. The 1.x tags are unchanged.
- **service-engine 2.0 has breaking changes**, for example in gRPC and GraphQL error codes, views, and page limits. See [Upgrading to 2.0](https://github.com/sudowing/service-engine#upgrading-to-2-0).
- **`.env` is no longer baked into the image.** Use `--env-file`.
- **Customization files** moved to `node/lib/` in this repo. Inside the image they're at the same paths, so existing mounts still work.
- **Runtime:** Node 26 and knex 3. SQL Server now encrypts by default (`DB_TRUST_SERVER_CERTIFICATE=true` accepts a self-signed certificate). Oracle needs no Instant Client in the Node image. `DB_CLIENT=tedious` still works.
- **gRPC** examples now use port `50051` (1.x showed `50012`).
- **Moving from node to rust:** convert each `<ts>_<id>_<name>.js` and its `sql/<id>/` into a directory `<ts>_<id>_<name>/up` and `down`. The Rust migrator doesn't read knex's table, so run with `MIGRATIONS=false` until the migration history has moved.

# <a id="repository_layout"></a>Repository Layout

```text
docker-bake.hcl      image matrix          DOCKER_BUILDING.md   build & publish guide
env.template         every variable        docs/                Insomnia, SQL style guide
node/                Dockerfile, package.json, lib/ (app + customizations), migrations/
rust/                Dockerfile, Cargo.toml, src/ (server, middleware.rs), config/, migrations/
```

# <a id="versioning"></a>Versioning & License

[SemVer](http://semver.org/): see the [repo tags](https://github.com/sudowing/service-engine-docker/tags) and [Docker Hub tags](https://hub.docker.com/r/sudowing/service-engine/tags). The code is MIT-licensed: see [LICENSE.md](LICENSE.md).
