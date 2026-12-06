// Loads a .env file, if there is one, without overriding variables already
// set (docker --env-file / -e win). Searched in order: $ENV_FILE, ./.env,
// then the .env next to package.json, then the repo root's.
const fs = require("fs");
const path = require("path");

const candidates = [
  process.env.ENV_FILE,
  path.resolve(".env"),
  path.join(__dirname, "..", ".env"),
  path.join(__dirname, "..", "..", ".env"),
].filter(Boolean);

const found = candidates.find((file) => fs.existsSync(file));
if (found) {
  process.loadEnvFile(found);
}

// `/healthz` reports APP_VERSION; default to the image's version.
process.env.APP_VERSION ||= require("../package.json").version;
