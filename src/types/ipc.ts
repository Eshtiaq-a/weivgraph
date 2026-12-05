import { z } from "zod";

/** Mirrors Rust `AppInfo` from `get_app_info`. */
export const appInfoSchema = z.object({
  name: z.string(),
  version: z.string(),
  platform: z.string(),
});

export type AppInfo = z.infer<typeof appInfoSchema>;
