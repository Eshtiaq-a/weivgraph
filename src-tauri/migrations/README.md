# SQLite migrations

`0001_init.sql` is the schema contract. The app does not open a database or run this file yet.

The backend agent owns the runner. After a successful apply, the runner inserts `version = 1` into `schema_migrations`. Do not put that insert in the migration body.

Column names match `src/contracts/database.ts` and `docs/DATABASE_SCHEMA.md`.
