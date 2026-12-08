import { z } from "zod";

/**
 * Host and renderer share these codes. Rust `AppErrorCode` uses serde
 * `snake_case`, which must stay identical to this list.
 * A failed Tauri command rejects with `JSON.stringify(AppError)`.
 */
export const APP_ERROR_CODES = [
  "validation",
  "not_found",
  "conflict",
  "unauthorized",
  "unconfigured",
  "network",
  "provider",
  "cancelled",
  "io",
  "database",
  "invariant",
  "unsupported",
  "internal",
] as const;

export const appErrorCodeSchema = z.enum(APP_ERROR_CODES);
export type AppErrorCode = z.infer<typeof appErrorCodeSchema>;

export const appErrorSchema = z
  .object({
    code: appErrorCodeSchema,
    message: z.string().min(1).max(2_000),
    details: z.record(z.string(), z.unknown()).nullable().default(null),
  })
  .strict();

export type AppError = z.infer<typeof appErrorSchema>;

export class WeivGraphError extends Error {
  readonly code: AppErrorCode;
  readonly details: Record<string, unknown> | null;

  constructor(error: AppError) {
    super(error.message);
    this.name = "WeivGraphError";
    this.code = error.code;
    this.details = error.details;
  }
}

function readMessage(caught: unknown): string {
  if (typeof caught === "string") {
    return caught;
  }
  if (caught instanceof Error) {
    return caught.message;
  }
  if (typeof caught === "object" && caught !== null && "message" in caught) {
    const message = (caught as { message: unknown }).message;
    if (typeof message === "string") {
      return message;
    }
  }
  return "";
}

/** Normalize a Tauri rejection or thrown value into the shared error shape. */
export function parseCommandError(caught: unknown): AppError {
  if (caught instanceof WeivGraphError) {
    return {
      code: caught.code,
      message: caught.message,
      details: caught.details,
    };
  }

  const direct = appErrorSchema.safeParse(caught);
  if (direct.success) {
    return direct.data;
  }

  const message = readMessage(caught);
  if (message) {
    try {
      const parsed = appErrorSchema.safeParse(JSON.parse(message));
      if (parsed.success) {
        return parsed.data;
      }
    } catch {
      // The host message was not JSON. Fall through to a generic internal error.
    }
  }

  const fallback = message.trim().slice(0, 2_000);
  return {
    code: "internal",
    message: fallback.length > 0 ? fallback : "Unknown host error",
    details: null,
  };
}
