# Service Engine Docker: `REST`, `GraphQL` & `gRPC` for your database

![service-engine promo art](https://raw.githubusercontent.com/sudowing/service-engine/master/assets/img/readme/service-engine_art.png "Service-Engine | Promo Poster (GraphQL, gRPC & REST)")

A ready-to-run [**service-engine**](https://github.com/sudowing/service-engine) application, published as the public Docker image [`sudowing/service-engine`](https://hub.docker.com/r/sudowing/service-engine). Point it at a database with environment variables, add your migrations, and it serves `REST`, `GraphQL` and `gRPC` CRUD for every table, view and materialized view. You don't write any application code.

The image comes in two implementations that serve the same interfaces and read the same environment variables:

- **`node`**: built on the [`service-engine`](https://www.npmjs.com/package/service-engine) npm package (v2) and [knex](https://knexjs.org).
- **`rust`**: built on the [`service-engine`](https://crates.io/crates/service-engine) crates (v2). It's a single native binary with a smaller footprint and its own SQL-file migrator.

Each implementation is published once per database dialect, and once more as a **superset** image that supports every dialect. Every image is multi-arch (`linux/amd64` and `linux/arm64`).

#  <a id="table-of-contents"></a>Table of Contents

* [Image Matrix](#image_matrix)
	* [Superset Images](#image_matrix-superset)
	* [Dialect Images](#image_matrix-dialect)
	* [Version Tags](#image_matrix-versions)
	* [Choosing an Image](#image_matrix-choosing)
* [Run via Docker](#run_via_docker)
* [Configuration](#configuration)
	* [Environment Variables](#configuration-env)
	* [Customizing the Node Image](#configuration-node)
	* [Customizing the Rust Image](#configuration-rust)
* [Schema Migrations](#schema_migrations)
	* [Node: knex Migrations](#schema_migrations-node)
	* [Rust: SQL-File Migrations](#schema_migrations-rust)
	* [Disable Migrations on Startup](#schema_migrations-disable-on-startup)
	* [Several Replicas](#schema_migrations-replicas)
	* [SQL Style Guide](#schema_migrations-styleguide)
* [Health Checks](#health_checks)
* [Oracle](#oracle)
* [Run Without Docker](#run_without_docker)
* [OpenAPI UI](#open_api_ui)
* [API Documentation](#api_documentation)
* [Static HTML Documentation](#static_html)
* [Building the Images](#building_images)
* [Upgrading from 1.x](#upgrading)
* [Repository Layout](#repository_layout)
* [Versioning](#versioning)
* [License](#license)

# <a id="image_matrix"></a>Image Matrix

All images are published to [`sudowing/service-engine`](https://hub.docker.com/r/sudowing/service-engine) on Docker Hub. A tag names the **language** (`node` or `rust`) and, for a single-dialect image, the **dialect**:

```text
sudowing/service-engine:<lang>             superset: every dialect
sudowing/service-engine:<lang>-<dialect>   one dialect
```

|  | superset | postgres | redshift | mysql | mssql | oracle | sqlite |
|---|---|---|---|---|---|---|---|
| **node** | `node` | `node-postgres` | `node-redshift` | `node-mysql` | `node-mssql` | `node-oracle` | `node-sqlite` |
| **rust** | `rust` | `rust-postgres` | `rust-redshift` | `rust-mysql` | `rust-mssql` | `rust-oracle` | `rust-sqlite` |

That's 12 images, each one a multi-arch manifest for `linux/amd64` and `linux/arm64`. Docker pulls the right architecture automatically. The `redshift` tags aren't separate images: Redshift speaks the Postgres protocol, so `<lang>-redshift` is another tag for the `<lang>-postgres` image, published with it.

## <a id="image_matrix-superset"></a>Superset Images: `node` and `rust`

A superset image contains every driver, so one image works with any supported database: set `DB_CLIENT` and go. It's the fastest way to start, and the right choice when one deployment pipeline serves several databases.

| `DB_CLIENT` | Database | `node` driver | `rust` driver |
|---|---|---|---|
| `pg` | PostgreSQL (+ PostGIS) | `pg` | built in (`postgres` feature) |
| `redshift` | Amazon Redshift | `pg` | built in (`postgres` feature) |
| `mysql2` | MySQL | `mysql2` | built in (`mysql` feature) |
| `mssql` | SQL Server | `tedious` | built in (`mssql` feature) |
| `oracledb` | Oracle | `oracledb` (thin mode) | built in (`oracle` feature) + Oracle Instant Client |
| `sqlite3` | SQLite | `sqlite3` | built in (`sqlite` feature) |

## <a id="image_matrix-dialect"></a>Dialect Images: `<lang>-<dialect>`

A dialect image contains only what one database needs, so it's smaller and has fewer dependencies to patch.

| Dialect tag | `DB_CLIENT` values it serves | Notes |
|---|---|---|
| `postgres` (also tagged `redshift`) | `pg`, `redshift` | Redshift speaks the Postgres protocol, so one image serves both. `rust-redshift` and `rust-postgres` are the same image, and the same goes for `node-redshift` and `node-postgres`. |
| `mysql` | `mysql2` | |
| `mssql` | `mssql` | |
| `oracle` | `oracledb` | `rust-oracle` includes Oracle Instant Client. `node-oracle` doesn't need it. |
| `sqlite` | `sqlite3` | Mount the database file. |

Asking a dialect image for a database it wasn't built for fails at startup: the Rust image names the missing feature, and the Node image reports the missing driver module. SQLite is the one exception: every Node image can open SQLite, because the npm package depends on its driver.

## <a id="image_matrix-versions"></a>Version Tags

Every image is also tagged with the release, in full, minor and major forms. Pin one in production:

| Tag | Moves when |
|---|---|
| `rust-postgres` | any release |
| `2-rust-postgres` | any 2.x release |
| `2.0-rust-postgres` | any 2.0.x release |
| `2.0.0-rust-postgres` | never |

The superset images follow the same pattern: `rust`, `2-rust`, `2.0-rust`, `2.0.0-rust` (and likewise for `node`). So do the `redshift` tags: `2.0.0-rust-redshift` is the same image as `2.0.0-rust-postgres`.

`latest`, `2`, `2.0` and `2.0.0` point to the **`node` superset** image, so anyone pulling `sudowing/service-engine` or `:latest`, as 1.x users did, keeps getting a Node image with knex migrations.

## <a id="image_matrix-choosing"></a>Choosing an Image

- **Language:**
  - Choose **`node`** if you have knex migrations, or customizations written in JavaScript (middleware, permissions), from the 1.x image.
  - Choose **`rust`** for new services: a lower memory footprint, a single native binary, and plain `.sql` migrations. The two implementations' migration formats differ (see [Schema Migrations](#schema_migrations)), so pick one per database.
- **Dialect:**
  - Use a **dialect image** in production: it's smaller and installs only what your database needs.
  - Use a **superset image** to try things out, or when one build has to serve different databases.

# <a id="run_via_docker"></a>Run via Docker

Copy [`env.template`](./env.template) to `.env` and set the `DB_*` variables, then run an image:

```sh
# create a docker network (if the database runs in docker)
docker network create mynetwork

# Rust, Postgres image, with your migrations and configuration
docker run --rm -d \
	--network mynetwork \
	--env-file .env \
	-v $(pwd)/rust/config:/app/config \
	-v $(pwd)/rust/migrations:/app/migrations \
	-p 8080:8080 \
	-p 50051:50051 \
	--name myservice \
	sudowing/service-engine:rust-postgres

# or Node, superset image, mounting the 1.x customization files
docker run --rm -d \
	--network mynetwork \
	--env-file .env \
	-v $(pwd)/node/lib/metadata.json:/app/lib/metadata.json \
	-v $(pwd)/node/lib/permissions.js:/app/lib/permissions.js \
	-v $(pwd)/node/lib/middleware.js:/app/lib/middleware.js \
	-v $(pwd)/node/lib/redactions.js:/app/lib/redactions.js \
	-v $(pwd)/node/lib/complex_resources.js:/app/lib/complex_resources.js \
	-v $(pwd)/node/migrations:/app/migrations \
	-p 8080:8080 \
	-p 50051:50051 \
	--name myservice \
	sudowing/service-engine:node
```

The service should now be available. `some-app-service` is the `appShortName` from `metadata.json`.

| URL | What it is |
|---|---|
| http://localhost:8080/healthz | liveness |
| http://localhost:8080/readyz | readiness (database, pool, gRPC) |
| http://localhost:8080/openapi | the OpenAPI 3 document |
| http://localhost:8080/some-app-service/service/ | the REST resources |
| http://localhost:8080/some-app-service/graphql/ | GraphQL (the trailing slash is required) |
| `localhost:50051` | gRPC, with the `.proto` at http://localhost:8080/proto |

##### **NOTES:**
- **GraphQL landing page:** the images default to `NODE_ENV=production`, which turns off GraphQL introspection and stack traces. Set `NODE_ENV=development` to explore the schema.
- **Networking:** `DB_HOST` is an IP address, a domain name or a Docker container name. For a container name, the database and this service must be on the same Docker network. The `--network` flag is only needed if the database runs in Docker.
- **Oracle in a local container:** use the container's name or IP address for `DB_HOST`. `localhost` inside the service container is the service itself.
- **Deployment:** service-engine has no authentication of its own. Put it behind a gateway, and don't expose the gRPC port or `/debug/` routes publicly. See the service-engine [deployment requirements](https://github.com/sudowing/service-engine#design-philosophy_deployment-requirements).

# <a id="configuration"></a>Configuration

## <a id="configuration-env"></a>Environment Variables

Both implementations read the same variables. [`env.template`](./env.template) lists every one, with an example block per database.

| Variable | Default | |
|---|---|---|
| `REST_PORT` | `8080` | HTTP: REST, GraphQL, docs and health |
| `GRPC_PORT` | `50051` | gRPC |
| `PAGINATION_LIMIT` | `250` | default and maximum page size |
| `NODE_ENV` | `production` | `development` enables GraphQL introspection |
| `APP_VERSION` | the image version | `serviceVersion` in `/healthz` |
| `MIGRATIONS` | on | `false` skips migrations on startup |
| `DB_MIGRATIONS_TABLE` | `migrations` | the migration tracking table, hidden from the API |
| `MIGRATIONS_LOCK_TIMEOUT` | `60` | seconds to wait for another replica's migration lock (`0` waits forever) |
| `MIGRATIONS_DIR` | `/app/migrations` | where migrations are read from |
| `DB_CLIENT` | (required) | `pg`, `redshift`, `mysql2`, `mssql`, `oracledb`, `sqlite3` (aliases: `postgres`, `mysql`, `tedious`, `oracle`, `sqlite`) |
| `DB_HOST`, `DB_PORT` | `127.0.0.1`, the client's standard port | |
| `DB_USER`, `DB_PASSWORD`, `DB_DATABASE` | | |
| `DB_FILENAME` | | SQLite: the database file |
| `DB_SSL`, `DB_SSL_REJECT_UNAUTHORIZED` | `false`, `true` | Postgres, Redshift, MySQL: TLS, and whether to verify the certificate |
| `DB_ENCRYPT`, `DB_TRUST_SERVER_CERTIFICATE` | `true`, `false` | SQL Server TLS |
| `DB_CONNECT_STRING` | `<host>:<port>/<database>` | Oracle |
| `DB_POOL_MAX` | `10` | connection pool size |
| `DB_POOL_MIN`, `DB_SCHEMA`, `DB_SOCKETPATH` | | Node image only (knex options) |
| `LOG_FORMAT`, `RUST_LOG` | `bunyan`, `info` | Rust image only: see [Customizing the Rust Image](#configuration-rust) |

## <a id="configuration-node"></a>Customizing the Node Image

The Node image reads its customizations from JavaScript modules in `/app/lib`, as the 1.x image did. Mount your own over them:

| File | What it sets |
|---|---|
| [`lib/metadata.json`](./node/lib/metadata.json) | `appShortName` (the route prefix and gRPC service name), title, contact details and OpenAPI servers |
| [`lib/permissions.js`](./node/lib/permissions.js) | system and per-resource permissions, with `permit()` |
| [`lib/middleware.js`](./node/lib/middleware.js) | search middleware: functions that transform a resource's search payload |
| [`lib/redactions.js`](./node/lib/redactions.js) | columns that are never returned |
| [`lib/complex_resources.js`](./node/lib/complex_resources.js) | complex resources (subqueries) |

These map one-to-one to `ignite()` options. The service-engine README documents [permissions](https://github.com/sudowing/service-engine#application-configurations_permissions), [middleware](https://github.com/sudowing/service-engine#application-configurations_middleware), [complex resources](https://github.com/sudowing/service-engine#application-configurations_complex-resources-subqueries) and [redacted fields](https://github.com/sudowing/service-engine#application-configurations_redacted_fields).

## <a id="configuration-rust"></a>Customizing the Rust Image

The Rust image reads JSON files from `/app/config` (change the directory with `CONFIG_DIR`). Mount the directory, or individual files. A missing file means the default.

| File | What it sets | Example |
|---|---|---|
| [`config/metadata.json`](./rust/config/metadata.json) | same as the Node image's `metadata.json` | `{ "appShortName": "my-app", "title": "My App" }` |
| [`config/permissions.json`](./rust/config/permissions.json) | the system permission and per-resource overrides, as letters `c`, `r`, `u`, `d`, or `"none"` | `{ "system": "r", "resources": { "public_accounts": "crud", "public_audit": "none" } }` |
| [`config/redactions.json`](./rust/config/redactions.json) | resource → columns never returned | `{ "public_users": ["password_hash"] }` |
| [`config/complex_resources.json`](./rust/config/complex_resources.json) | complex resources, with the same keys as Node's `complexResources` | `[{ "topResourceName": "…", "subResourceName": "…", "calculatedFields": { "n": "count(*)" }, "groupBy": ["state"] }]` |

**Search middleware is code**, so it's compiled into the Rust image rather than read from `config/`. Edit [`rust/src/middleware.rs`](./rust/src/middleware.rs) and [build your own image](./DOCKER_BUILDING.md).

**Logging:**
- `LOG_FORMAT=bunyan` (the default) writes the same bunyan JSON lines as the Node image to stdout, so a log pipeline that parses one parses both.
- `LOG_FORMAT=json` or `text` routes the engine's log through `tracing` instead.
- The image's own messages (migrations, startup errors) go to stderr, filtered by `RUST_LOG`.

# <a id="schema_migrations"></a>Schema Migrations

Each image applies pending migrations from `/app/migrations` on startup, before it reads the schema, so new tables and columns are published immediately. Each implementation has its own migration format and tracking table:

|  | `node` images | `rust` images |
|---|---|---|
| Format | knex: a `.js` file per migration, with its SQL in `sql/<id>/up` and `sql/<id>/down` | a directory per migration, `<timestamp>_<id>_<name>/up/*.sql` and `down/*.sql` |
| Tool in the image | `npm run migrate:*` (knex) | `service-engine migrate *` |
| Tracking | knex's table (`DB_MIGRATIONS_TABLE`) | its own table (`DB_MIGRATIONS_TABLE`) and `<table>_lock` |

The tracking tables aren't interchangeable, so **one implementation owns a database's migrations**. To run both against one database, set `MIGRATIONS=false` on the other.

## <a id="schema_migrations-node"></a>Node: knex Migrations

All knex migration functionality is supported. Run the commands from `node/`, or inside a container:

```sh
# create a new migration as a .js file plus sql/<id>/up and sql/<id>/down
npm run migrate:new atlanta braves

# create a plain knex migration script
npm run migrate:make some_script_name

# run all pending migrations
npm run migrate:latest

# roll back the last batch
npm run migrate:rollback

# roll back every migration
npm run migrate:rollback-all

# run the next pending migration
npm run migrate:up

# undo the last migration
npm run migrate:down

# list migrations and whether each has run
npm run migrate:list

# clear a lock left by a killed process
npm run migrate:unlock

# any of them inside the image
docker run --rm --env-file .env -v $(pwd)/node/migrations:/app/migrations \
	sudowing/service-engine:node npm run migrate:list
```

**Modular migrations.** `npm run migrate:new` keeps the SQL in `.sql` files rather than in JavaScript template strings:

```text
migrations/
├── 20201129005348_0001_atlanta_braves.js
├── 20201129005518_0002_philadelphia_phillies.js
├── sql
│   ├── 0001
│   │   ├── down/01_drop_another_table.sql  02_drop_some_table.sql
│   │   └── up/01_create_some_table.sql     02_create_another_table.sql
│   └── 0002
│       ├── down/…
│       └── up/…
└── template
    ├── down/01_drop_another_table.sql  02_drop_some_table.sql
    └── up/01_create_some_table.sql     02_create_another_table.sql
```

- **file** `20201129005518_0002_philadelphia_phillies.js`: the file knex runs. The number after the timestamp (`0002`) names its directory under `sql/`.
- **directory** `sql/0002/up`: the SQL files applied when the migration rolls forward, in sorted order. Use number prefixes.
- **directory** `sql/0002/down`: the SQL files applied when the migration rolls back, in sorted order.
- **directory** `template`: copied to `sql/<id>` by each `npm run migrate:new`.

## <a id="schema_migrations-rust"></a>Rust: SQL-File Migrations

The Rust image includes the `service-engine` command-line tool. It reads the same `DB_*` variables as the server:

```sh
# create a migration: migrations/<timestamp>_0001_create_users/{up,down}/
# (needs no database; copies migrations/template/ if it exists)
service-engine migrate create create users

# apply every pending migration, as one batch
service-engine migrate latest

# apply or undo one migration
service-engine migrate up
service-engine migrate down

# undo the last batch / every migration
service-engine migrate rollback
service-engine migrate rollback-all

# applied (with batch), pending, missing, and who holds the lock
service-engine migrate list

# exit 0 when up to date, 1 when migrations are pending (a CI or deploy gate)
service-engine migrate status

# clear a lock left by a killed process
service-engine migrate unlock

# any of them inside the image
docker run --rm --env-file .env -v $(pwd)/rust/migrations:/app/migrations \
	sudowing/service-engine:rust service-engine migrate list
```

To create migrations from the image, mount the directory writable and run as your own user, so the new files belong to you:

```sh
docker run --rm --user $(id -u):$(id -g) -v $(pwd)/rust/migrations:/app/migrations \
	sudowing/service-engine:rust service-engine migrate create add email index
```

Each migration is a directory of `.sql` files:

```text
migrations/
  template/                               optional: copied into each new migration
  20261205120000_0001_create_users/
    up/    001_create_users.sql  002_index.sql
    down/  001_drop_users.sql
```

- Files run in name order, so zero-pad the number prefixes (`001_`, `010_`).
- Each file is sent as one query. Oracle accepts one statement per file, without a trailing `;`.
- Each migration runs in a transaction with its tracking row. Oracle and MySQL commit DDL immediately, so there a failed migration can leave its earlier statements applied.

The [service-engine-rs README](https://github.com/sudowing/service-engine-rs#schema-migrations) covers the format and every error message.

## <a id="schema_migrations-disable-on-startup"></a>Disable Migrations on Startup

```sh
MIGRATIONS=false
```

## <a id="schema_migrations-replicas"></a>Several Replicas

When several containers start at once, one takes the migration lock and applies the migrations. The others wait, up to `MIGRATIONS_LOCK_TIMEOUT` seconds (default 60; `0` waits forever), then find nothing left to apply and start serving. If a container is killed while it holds the lock, clear the lock with `migrate unlock`.

## <a id="schema_migrations-styleguide"></a>SQL Style Guide

[`docs/SQL_STYLEGUIDE.md`](./docs/SQL_STYLEGUIDE.md) is a SQL style guide forked from the [GitLab Handbook](https://about.gitlab.com/handbook/business-ops/data-team/platform/sql-style-guide/). Adapt it to your team.

# <a id="health_checks"></a>Health Checks

Every image has a Docker `HEALTHCHECK` that requests `/healthz` on `REST_PORT`. The Node image uses `node`, and the Rust image uses `service-engine-docker --healthcheck`, which needs no shell or `curl`.

In Kubernetes, use the probes directly:

```yaml
livenessProbe:  { httpGet: { path: /healthz, port: 8080 } }
readinessProbe: { httpGet: { path: /readyz,  port: 8080 } }
# or, for gRPC: readinessProbe: { grpc: { port: 50051 } }
```

`/readyz` checks the database, the pool and the gRPC server. `docker compose` can use it with `depends_on: condition: service_healthy`. See [Health Probes](https://github.com/sudowing/service-engine#application-recommendations_health-probes).

# <a id="oracle"></a>Oracle

- **`node` images** use `oracledb` in thin mode, a pure JavaScript driver. No Oracle client is installed or needed.
- **`rust` images** (`rust` and `rust-oracle`) include [Oracle Instant Client](https://www.oracle.com/database/technologies/instant-client.html) Basic Lite for the image's architecture, plus `libaio`, with `LD_LIBRARY_PATH` set. The other Rust dialect images don't include it.
- **Identifiers:** Oracle reports unquoted identifiers in upper case, so resources and columns are named that way. For example, a table `users` in schema `APP` is the resource `APP_USERS`, with columns such as `ID`.
- **Migrations table:** set `DB_MIGRATIONS_TABLE` to a name that's valid in your schema.

Instant Client is distributed under the [Oracle Free Use Terms and Conditions](https://www.oracle.com/downloads/licenses/oracle-free-license.html).

# <a id="run_without_docker"></a>Run Without Docker

Both implementations read `.env` from the repo root (or `$ENV_FILE`). Variables already set in the environment take precedence.

```sh
# Node 24 or newer
cd node && npm ci && npm start

# Rust 1.100 or newer (builds every dialect; Oracle needs Instant Client on
# DYLD_LIBRARY_PATH / LD_LIBRARY_PATH at run time)
cd rust && cargo run --release
# or only what you need
cd rust && cargo run --release --no-default-features --features postgres
```

The Rust app reads `config/` and `migrations/` relative to the directory it runs in, so run it from `rust/` (or set `CONFIG_DIR` and `MIGRATIONS_DIR`).

# <a id="open_api_ui"></a>OpenAPI UI

```sh
# launch Swagger UI in a container, pointed at the running service
cd node && npm run api-docs
```

Swagger UI should now be available at http://localhost:8088/.

# <a id="api_documentation"></a>API Documentation

I use the [Insomnia API Client](https://insomnia.rest) for development, and I've included an export of some general service calls to speed yours up.

The service has two sets of resources:
- static development resources that are part of the framework (`healthz`, `openapi`, and so on);
- resources generated dynamically from your database.

[`docs/insomnia.service.json`](./docs/insomnia.service.json) is a prebuilt Insomnia collection for the development calls. Import it into Insomnia.

Insomnia can also build REST calls from an OpenAPI specification. That's useful here, because the service generates one from your database at http://localhost:8080/openapi.

##### **NOTE:** I like Postman, but I use Insomnia for its better GraphQL support.

# <a id="static_html"></a>Static HTML Documentation

The project can generate the markdown that [Shins](https://github.com/Mermade/shins) turns into static HTML documentation.

```sh
cd node && npm run make:api-md
```

This writes the API documentation in markdown to `docs/service.md`, using the running service's `/openapi`. Generate the HTML with [Mermade/shins](https://github.com/Mermade/shins).

##### **NOTE:** I always use the `--inline` flag when generating the Shins docs.

# <a id="building_images"></a>Building the Images

[DOCKER_BUILDING.md](./DOCKER_BUILDING.md) explains how to build and publish the whole matrix, multi-arch, using `docker buildx bake` and [`docker-bake.hcl`](./docker-bake.hcl):

```sh
docker buildx bake --print            # the plan: every image and tag
docker buildx bake rust-postgres      # one dialect image
docker buildx bake superset           # node and rust superset images
docker buildx bake --push             # all 12 images, both architectures
```

# <a id="upgrading"></a>Upgrading from 1.x

- **New tags:**
  - `latest`, `2` and the other version tags now point to the `node` superset image.
  - New tags name a language and dialect (see the [Image Matrix](#image_matrix)).
  - The 1.x tags (`1`, `1.9`, `1.9.0`) are unchanged.
- **service-engine 2.0.** The interfaces are the same, but there are breaking changes, for example in gRPC status codes, GraphQL error codes, and how views and page limits are handled. Read the service-engine [Upgrading to 2.0](https://github.com/sudowing/service-engine#upgrading-to-2-0) guide.
- **`.env` isn't copied into the image.** Pass it at run time with `--env-file .env`.
- **The customization files moved** to `node/lib/` in this repo. Inside the image they're at the same paths (`/app/lib/…`), so existing `-v` mounts still work.
- **The gRPC port** in the examples is `50051`, the default. 1.x examples published `50012` by mistake.
- **Driver and runtime upgrades:**
  - The images run on Node 26 with knex 3.
  - SQL Server connections are encrypted by default. Set `DB_TRUST_SERVER_CERTIFICATE=true` for a self-signed certificate, or `DB_ENCRYPT=false` to turn encryption off.
  - Oracle no longer needs Instant Client in the Node image.
- **`DB_CLIENT=tedious`** still works; it's an alias for `mssql`.
- **Moving a database from `node` to `rust`:**
  - The migration formats differ. Each knex migration `<ts>_<id>_<name>.js`, with its `sql/<id>/up` and `down` files, becomes a directory `<ts>_<id>_<name>/up` and `down`.
  - The Rust migrator keeps its own tracking table and doesn't read knex's. Until the history is moved, run the Rust image with `MIGRATIONS=false`.

# <a id="repository_layout"></a>Repository Layout

```text
.
├── docker-bake.hcl        the image matrix (buildx bake)
├── DOCKER_BUILDING.md     building and publishing the images
├── env.template           every environment variable
├── docs/                  Insomnia collection, SQL style guide
├── node/                  the Node implementation
│   ├── Dockerfile
│   ├── package.json       service-engine 2.0.0, knex 3 and the drivers
│   ├── lib/               entry point, knexfile and customization modules
│   └── migrations/        knex migrations (sql/, template/)
└── rust/                  the Rust implementation
    ├── Dockerfile
    ├── Cargo.toml         service-engine =2.0.0, one feature per dialect
    ├── src/               server (main.rs, config.rs) and middleware.rs
    ├── config/            metadata, permissions, redactions, complex resources
    └── migrations/        SQL-file migrations (template/)
```

# <a id="versioning"></a>Versioning

[SemVer](http://semver.org/) is used for versioning. For the versions available, see the [tags on this repository](https://github.com/sudowing/service-engine-docker/tags) and on [Docker Hub](https://hub.docker.com/r/sudowing/service-engine/tags).

# <a id="license"></a>License

This project is licensed under the MIT License. See the [LICENSE.md](LICENSE.md) file for details.
