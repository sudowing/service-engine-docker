// The knex configuration, from DB_* variables. The names are shared with the
// Rust implementation and its `service-engine migrate` command.
require("./env");
const path = require("path");

const env = (name) => (process.env[name] ? process.env[name] : undefined);
const flag = (name, fallback) => {
  const value = env(name);
  if (["true", "1", "yes"].includes(value)) return true;
  if (["false", "0", "no"].includes(value)) return false;
  return fallback;
};

// accept the same client aliases as the Rust image
const aliases = { postgres: "pg", postgresql: "pg", mysql: "mysql2", tedious: "mssql", sqlite: "sqlite3", oracle: "oracledb" };
const rawClient = env("DB_CLIENT");
if (!rawClient) {
  throw new Error("DB_CLIENT is not set (pg | redshift | mysql2 | mssql | oracledb | sqlite3)");
}
const client = aliases[rawClient] || rawClient;

const defaultPorts = { pg: 5432, redshift: 5439, mysql2: 3306, mssql: 1433, oracledb: 1521 };

const migrations = {
  tableName: env("DB_MIGRATIONS_TABLE") || "migrations",
  directory: path.resolve(env("MIGRATIONS_DIR") || path.join(__dirname, "..", "migrations")),
  stub: path.join(__dirname, "knex.stub.template"),
};

const dbConfig = { client, migrations };

if (client === "sqlite3") {
  if (!env("DB_FILENAME")) throw new Error("DB_FILENAME is not set (sqlite3)");
  dbConfig.connection = { filename: env("DB_FILENAME") };
  dbConfig.useNullAsDefault = true;
} else {
  dbConfig.connection = {
    host: env("DB_HOST") || "127.0.0.1",
    port: env("DB_PORT") ? Number(env("DB_PORT")) : defaultPorts[client],
    user: env("DB_USER"),
    password: env("DB_PASSWORD"),
    database: env("DB_DATABASE"),
  };
  dbConfig.pool = {
    min: env("DB_POOL_MIN") ? Number(env("DB_POOL_MIN")) : 2,
    max: env("DB_POOL_MAX") ? Number(env("DB_POOL_MAX")) : 10,
  };
}

if (["pg", "redshift", "mysql2"].includes(client) && flag("DB_SSL", false)) {
  dbConfig.connection.ssl = { rejectUnauthorized: flag("DB_SSL_REJECT_UNAUTHORIZED", true) };
}

if (["pg", "redshift"].includes(client) && env("DB_SCHEMA")) {
  dbConfig.searchPath = env("DB_SCHEMA");
}

if (env("DB_SOCKETPATH")) {
  dbConfig.connection.socketPath = env("DB_SOCKETPATH");
  delete dbConfig.connection.host;
}

if (client === "mssql") {
  dbConfig.connection.options = {
    encrypt: flag("DB_ENCRYPT", true),
    trustServerCertificate: flag("DB_TRUST_SERVER_CERTIFICATE", false),
  };
}

if (client === "oracledb") {
  const { host, port, database } = dbConfig.connection;
  dbConfig.connection.connectString = env("DB_CONNECT_STRING") || `${host}:${port}/${database}`;
  dbConfig.fetchAsString = ["date", "clob"];
}

module.exports = dbConfig;
