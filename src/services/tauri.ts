import { invoke } from "@tauri-apps/api/core";
import { appInfoSchema, type AppInfo } from "@/types/ipc";

/**
 * Typed wrappers around Tauri commands.
 * Keep raw `invoke` calls out of React components.
 */
export async function fetchAppInfo(): Promise<AppInfo> {
  const raw = await invoke<unknown>("get_app_info");
  return appInfoSchema.parse(raw);
}
