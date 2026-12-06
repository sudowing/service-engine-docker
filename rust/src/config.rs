//! Everything the image reads at startup: `DB_*` and service environment
//! variables, and the JSON files in `CONFIG_DIR` (default `./config`).
//!
//! The variable names are shared with the Node implementation and with the
//! `service-engine migrate` command in the image, so one `.env` file works
//! for all three.

use std::path::{Path, PathBuf};
use std::time::Duration;

use indexmap::IndexMap;
use serde::de::DeserializeOwned;
use service_engine::migrate::DEFAULT_LOCK_TIMEOUT;
use service_engine::{
    Client, ComplexResourceConfig, ConnectionConfig, DbConfig, Metadata, MigrationsConfig,
    Permission, SslConfig, permit,
};

/// A non-empty environment variable.
pub fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

fn env_flag(name: &str, default: bool) -> bool {
    match env(name).as_deref() {
        Some("true" | "1" | "yes") => true,
        Some("false" | "0" | "no") => false,
        _ => default,
    }
}

fn env_number<T: std::str::FromStr>(name: &str) -> Result<Option<T>, String> {
    env(name)
        .map(|v| v.parse::<T>().map_err(|_| format!("{name} {v:?} is not a number")))
        .transpose()
}

/// The HTTP port (`REST_PORT`, default 8080).
pub fn rest_port() -> Result<u16, String> {
    Ok(env_number("REST_PORT")?.unwrap_or(8080))
}

/// The gRPC port (`GRPC_PORT`, default 50051).
pub fn grpc_port() -> Result<u16, String> {
    Ok(env_number("GRPC_PORT")?.unwrap_or(50051))
}

/// `PAGINATION_LIMIT`: the default and maximum page size (engine default 250).
pub fn pagination_limit() -> Result<Option<f64>, String> {
    env_number("PAGINATION_LIMIT")
}

/// Migrations run on startup unless `MIGRATIONS=false`.
pub fn migrations_enabled() -> bool {
    env("MIGRATIONS").as_deref() != Some("false")
}

/// `MIGRATIONS_DIR`, default `./migrations`.
pub fn migrations_dir() -> String {
    env("MIGRATIONS_DIR").unwrap_or_else(|| "migrations".into())
}

/// `MIGRATIONS_LOCK_TIMEOUT` in seconds (default 60; 0 waits indefinitely).
pub fn migrations_lock_timeout() -> Result<Option<Duration>, String> {
    Ok(match env_number::<u64>("MIGRATIONS_LOCK_TIMEOUT")? {
        Some(0) => None,
        Some(secs) => Some(Duration::from_secs(secs)),
        None => Some(DEFAULT_LOCK_TIMEOUT),
    })
}

fn client() -> Result<Client, String> {
    let name = env("DB_CLIENT").ok_or("DB_CLIENT is not set")?;
    let name = match name.as_str() {
        "postgres" | "postgresql" => "pg",
        "tedious" => "mssql",
        "sqlite" => "sqlite3",
        "oracle" => "oracledb",
        other => other,
    };
    Client::from_knex_name(name)
}

/// The database, from `DB_*` variables.
pub fn db_config() -> Result<DbConfig, String> {
    let client = client()?;
    let default_port = match client {
        Client::Pg => 5432,
        Client::Redshift => 5439,
        Client::Mysql | Client::Mysql2 => 3306,
        Client::Mssql => 1433,
        Client::Oracledb => 1521,
        Client::Sqlite3 => 0,
    };
    let host = env("DB_HOST").unwrap_or_else(|| "127.0.0.1".into());
    let port = env_number("DB_PORT")?.unwrap_or(default_port);
    let user = env("DB_USER").unwrap_or_default();
    let password = env("DB_PASSWORD").unwrap_or_default();
    let database = env("DB_DATABASE").unwrap_or_default();
    let connection = match client {
        Client::Sqlite3 => ConnectionConfig::Sqlite {
            filename: env("DB_FILENAME").ok_or("DB_FILENAME is not set (sqlite3)")?,
        },
        Client::Mssql => ConnectionConfig::Mssql {
            server: host,
            port,
            user,
            password,
            database,
            encrypt: env_flag("DB_ENCRYPT", true),
            trust_server_certificate: env_flag("DB_TRUST_SERVER_CERTIFICATE", false),
        },
        Client::Oracledb => ConnectionConfig::Oracle {
            connect_string: env("DB_CONNECT_STRING")
                .unwrap_or_else(|| format!("{host}:{port}/{database}")),
            user,
            password,
        },
        _ => ConnectionConfig::Network {
            host,
            port,
            user,
            password,
            database,
            ssl: env_flag("DB_SSL", false).then(|| SslConfig {
                reject_unauthorized: env_flag("DB_SSL_REJECT_UNAUTHORIZED", true),
                ..SslConfig::default()
            }),
        },
    };
    Ok(DbConfig {
        client,
        connection,
        // named so the tracking table is not published as a resource
        migrations: Some(MigrationsConfig {
            table_name: Some(env("DB_MIGRATIONS_TABLE").unwrap_or_else(|| "migrations".into())),
        }),
        pool_max: env_number("DB_POOL_MAX")?,
        use_null_as_default: client == Client::Sqlite3,
    })
}

/// The directory holding the JSON configuration files.
pub fn config_dir() -> PathBuf {
    PathBuf::from(env("CONFIG_DIR").unwrap_or_else(|| "config".into()))
}

/// Read `dir/name` as JSON; a missing file gives `None`.
fn read_json<T: DeserializeOwned>(dir: &Path, name: &str) -> Result<Option<T>, String> {
    let path = dir.join(name);
    match std::fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text)
            .map(Some)
            .map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// `metadata.json`, with `http://localhost:<REST_PORT>` added first to
/// `servers` (as the Node implementation does).
pub fn metadata(dir: &Path, rest_port: u16) -> Result<Metadata, String> {
    let mut map: IndexMap<String, serde_json::Value> =
        read_json(dir, "metadata.json")?.unwrap_or_default();
    let mut servers = vec![serde_json::Value::from(format!("http://localhost:{rest_port}"))];
    match map.shift_remove("servers") {
        Some(serde_json::Value::Array(list)) => servers.extend(list),
        Some(serde_json::Value::String(one)) => servers.push(one.into()),
        _ => {}
    }
    map.insert("servers".into(), servers.into());
    Ok(Metadata(map))
}

/// A permission written as letters: `"crud"`, `"r"`, `"cru"`, or `"none"`.
fn parse_permission(text: &str) -> Result<Permission, String> {
    let p = permit();
    if text == "none" || text.is_empty() {
        return Ok(p.none());
    }
    for c in text.chars() {
        match c {
            'c' => p.create(),
            'r' => p.read(),
            'u' => p.update(),
            'd' => p.delete(),
            _ => {
                return Err(format!(
                    "permission {text:?}: use the letters c, r, u, d (e.g. \"crud\", \"r\") or \"none\""
                ));
            }
        };
    }
    Ok(p)
}

#[derive(serde::Deserialize, Default)]
struct PermissionsFile {
    system: Option<String>,
    #[serde(default)]
    resources: IndexMap<String, String>,
}

/// `permissions.json`: the system permission and per-resource overrides.
pub fn permissions(dir: &Path) -> Result<(Option<Permission>, IndexMap<String, Permission>), String> {
    let file: PermissionsFile = read_json(dir, "permissions.json")?.unwrap_or_default();
    let system = file.system.as_deref().map(parse_permission).transpose()?;
    let resources = file
        .resources
        .iter()
        .map(|(name, p)| Ok((name.clone(), parse_permission(p)?)))
        .collect::<Result<_, String>>()
        .map_err(|e| format!("permissions.json: {e}"))?;
    Ok((system, resources))
}

/// `redactions.json`: resource name -> columns never returned.
pub fn redactions(dir: &Path) -> Result<IndexMap<String, Vec<String>>, String> {
    Ok(read_json(dir, "redactions.json")?.unwrap_or_default())
}

/// `complex_resources.json`: the `complexResources` array, same keys as Node.
pub fn complex_resources(dir: &Path) -> Result<Vec<ComplexResourceConfig>, String> {
    Ok(read_json(dir, "complex_resources.json")?.unwrap_or_default())
}
