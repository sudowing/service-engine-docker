# Changelog
All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [2.0.0] - 2026-12-06
### Added
- **Rust implementation** (`rust/`) on the `service-engine` 2.0.0 crates. It reads the same environment variables as the Node image, and its customization files are JSON (`config/`). Search middleware is compiled in from `src/middleware.rs`. It includes the `service-engine migrate` CLI and SQL-file migrations, handles SIGTERM gracefully, and has a `--healthcheck` mode.
- **Image matrix**: `node` and `rust`, each as a superset image (every dialect) and as single-dialect images (`postgres`, `mysql`, `mssql`, `oracle`, `sqlite`), multi-arch (`linux/amd64`, `linux/arm64`), built with `docker-bake.hcl`. See `DOCKER_BUILDING.md`. The `postgres` images are also tagged `node-redshift` / `rust-redshift`.
- Oracle in the Rust images: Oracle Instant Client Basic Lite for both architectures, in `rust` and `rust-oracle`.
- `DB_SSL`, `DB_SSL_REJECT_UNAUTHORIZED`, `DB_ENCRYPT`, `DB_TRUST_SERVER_CERTIFICATE`, `DB_CONNECT_STRING`, `MIGRATIONS_DIR` and `MIGRATIONS_LOCK_TIMEOUT`, in both implementations.
- `DB_CLIENT` aliases: `postgres`, `postgresql`, `mysql`, `tedious`, `sqlite`, `oracle`.
- Replicas started together wait for the migration lock instead of failing (Node retries knex's lock; Rust uses the migrator's lock).
- Docker `HEALTHCHECK` on `/healthz` in every image.

### Changed
- **Node implementation** moved to `node/`. It now uses `service-engine` 2.0.0 (see its "Upgrading to 2.0" guide), knex 3, Node 26, `pg` 8, `mysql2` 3, `tedious` 20 and `oracledb` 26 (thin mode: no Instant Client).
- The Node image runs `node lib/index.js` directly and shuts down on SIGTERM.
- `.env` is no longer copied into the image. Pass it with `--env-file`.
- The images run as a non-root user (uid 1000).
- The connection pool now applies to every network database, including `mysql2`, which 1.x missed.
- The SQL style guide moved to `docs/SQL_STYLEGUIDE.md`.
- `latest` and the plain version tags point to the `node` superset image.

## [1.9.0] - 2021-11-14
### Added
- Distinct support via `query.context`.
- Support for Oracle. not yet supported `returning` data from SML for Oracle. Cannot get knex.js to build functional query. Will revisit at later date.

## [1.8.0] - 2021-10-28
### Note
    skipping this to sync tags between NPM package & Docker image.

## [1.7.0] - 2021-10-30
### Added
- Support for Oracle

## [1.6.0] - 2021-07-02
### Added
- Support for MSSQL (sql-server)
- Support for Redshift
### Patched
- Fixed bug with permissions when set to `permit.none()`

## [1.5.0] - 2020-12-13
### Patched
- Bumped NPM package for better GraphQL & gRPC interfaces for `in` & `not_in`.

## [1.4.0] - 2020-12-07
### Patched
- Bumped NPM package for service-engine (adding psql partition support)

## [1.3.1] - 2020-12-06
### Patched
- Bumped NPM package for service-engine (patching `metadata.appShortName` bug)

## [1.3.0] - 2020-12-06
### Added
- Support for redacted fields
- Bumped NPM package for service-engine (patching premissions & seperator bugs)

## [1.2.0] - 2020-12-04
### Added
- Bumped NPM package for service-engine

## [1.1.1] - 2020-12-01
### Added
- Bumped NPM package for service-engine (contained a patch)

## [1.1.0] - 2020-11-28
### Added
- Support for modular schema migration scripts. SQL content for related migrations are held within `migrations/sql/{id}` & **up**/**down** directories.
- Initial Changelog

## [1.0.0] - 2020-11-08
### Added
- Initial Release

[Unreleased]: https://github.com/sudowing/service-engine-docker/compare/v1.9.0...HEAD
[1.9.0]: https://github.com/sudowing/service-engine-docker/compare/v1.8.0...v1.9.0
[1.8.0]: https://github.com/sudowing/service-engine-docker/compare/v1.7.0...v1.8.0
[1.7.0]: https://github.com/sudowing/service-engine-docker/compare/v1.6.0...v1.7.0
[1.6.0]: https://github.com/sudowing/service-engine-docker/compare/v1.5.0...v1.6.0
[1.5.0]: https://github.com/sudowing/service-engine-docker/compare/v1.4.0...v1.5.0
[1.4.0]: https://github.com/sudowing/service-engine-docker/compare/v1.3.1...v1.4.0
[1.3.1]: https://github.com/sudowing/service-engine-docker/compare/v1.3.0...v1.3.1
[1.3.0]: https://github.com/sudowing/service-engine-docker/compare/v1.3.0...v1.3.0
[1.2.0]: https://github.com/sudowing/service-engine-docker/compare/v1.1.1...v1.2.0
[1.1.1]: https://github.com/sudowing/service-engine-docker/compare/v1.1.0...v1.1.1
[1.1.0]: https://github.com/sudowing/service-engine-docker/compare/v1.0.0...v1.1.0
[1.0.0]: https://github.com/sudowing/service-engine-docker/releases/tag/v1.0.0
