require("./env");

const knex = require("knex");
const { ignite, initPostProcessing } = require("service-engine");

// APP SPECIFIC DETAILS
const complexResources = require("./complex_resources");
const knexConfig = require("./knexfile");
const resourceSearchMiddleware = require("./middleware");
const metadata = require("./metadata");
const redactedFields = require("./redactions");
const { systemPermissions, resourcePermissions } = require("./permissions");

const port = Number(process.env.REST_PORT || 8080);
const grpcPort = Number(process.env.GRPC_PORT || 50051);
const paginationLimit = process.env.PAGINATION_LIMIT;
const migrate = process.env.MIGRATIONS !== "false";

// seconds to wait while another replica holds the migration lock; 0 = forever
const lockTimeout = Number(process.env.MIGRATIONS_LOCK_TIMEOUT || 60);

metadata.servers = [`http://localhost:${port}`, ...(metadata.servers || [])];

const db = knex(initPostProcessing(knexConfig));

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

// knex fails at once when another process holds its lock; wait for it instead,
// so replicas started together take turns rather than crash
const migrateLatest = async () => {
  const deadline = lockTimeout > 0 ? Date.now() + lockTimeout * 1000 : Infinity;
  let announced = false;
  for (;;) {
    try {
      return await db.migrate.latest();
    } catch (err) {
      if (err.name !== "MigrationLocked" || Date.now() >= deadline) throw err;
      if (!announced) {
        console.log(`waiting ${lockTimeout > 0 ? `up to ${lockTimeout}s` : "indefinitely"} for the migration lock`);
        announced = true;
      }
      await sleep(1000);
    }
  }
};

const main = async () => {
  try {
    let applied = [];
    if (migrate) {
      // run migrations BEFORE ignite because you want db changes reflected
      [, applied] = await migrateLatest();
    }

    const { App, logger, grpcService, apolloServer } = await ignite({
      db,
      metadata,
      resourceSearchMiddleware,
      complexResources,
      systemPermissions,
      resourcePermissions,
      paginationLimit,
      grpcPort,
      redactedFields,
    });

    if (migrate) {
      logger.info({ applied }, "DB Migrations Run 🔧");
    }

    const server = App.listen({ port }, () => {
      logger.info({ port }, "App Started 🔥");
      logger.info({ port, graphql: apolloServer.graphqlPath }, "REST & GraphQL service available 🛠");
      logger.info({ port: grpcPort }, "gRPC service available 🤖");
    });

    // docker stop / Kubernetes send SIGTERM; PID 1 has no default handler
    const shutdown = (signal) => {
      logger.info({ signal }, "App Stopping");
      server.close();
      grpcService.tryShutdown(() => {
        db.destroy().finally(() => process.exit(0));
      });
      setTimeout(() => process.exit(0), 10000).unref();
    };
    process.once("SIGTERM", shutdown);
    process.once("SIGINT", shutdown);
  } catch (err) {
    // a StartupError carries `code` and `detail`
    console.error(err, "STARTUP FAILED");
    await db.destroy().catch(() => {});
    process.exit(1);
  }
};

main();
