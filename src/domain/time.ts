import { z } from "zod";

/**
 * UTC timestamp used on the IPC boundary and in SQLite TEXT columns.
 * Always include an offset (`Z` or `±hh:mm`). Rust serde and this schema must agree.
 */
export const isoDateTimeSchema = z.string().datetime({ offset: true });
