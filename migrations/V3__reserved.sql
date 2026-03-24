-- Reserved refinery migration.
--
-- The project currently bootstraps schema from V1 and applies later structural
-- changes through idempotent Rust migrations in src/db/mod.rs.
--
-- This file intentionally remains a no-op to preserve refinery history slots
-- used by older databases and to avoid renumbering embedded migration history.
SELECT 1;
