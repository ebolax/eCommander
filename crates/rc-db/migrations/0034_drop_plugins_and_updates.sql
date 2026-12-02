-- The plugin system, the server inventories, the secret sources and the self-update are gone from
-- this fork: no plugin runtime loads a package, so no source, inventory or update has anything to
-- store. The rows go with the tables. The settings themselves left the database earlier, for
-- ecommander.json beside it.
DROP TABLE IF EXISTS plugin_executions;
DROP TABLE IF EXISTS plugin_digest_revocations;
DROP TABLE IF EXISTS plugin_keys;
DROP TABLE IF EXISTS plugins;
DROP TABLE IF EXISTS inventory_source_secrets;
DROP TABLE IF EXISTS inventory_sources;
DROP TABLE IF EXISTS secret_sources;
