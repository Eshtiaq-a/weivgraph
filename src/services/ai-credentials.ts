import { invoke } from "@tauri-apps/api/core";
import type { AiProviderId } from "@/contracts/ai";
import {
  TAURI_COMMANDS,
  connectionTestResultSchema,
  credentialClearedResultSchema,
  credentialSetResultSchema,
  credentialsStatusSchema,
} from "@/contracts";

/**
 * Keychain credential commands.
 * `apiKey` crosses IPC once inside `ai_set_credential` and must not be logged,
 * stored, or copied into a rendered error.
 */

export type CredentialsStatus = ReturnType<typeof credentialsStatusSchema.parse>;
export type ConnectionTestResult = ReturnType<typeof connectionTestResultSchema.parse>;

export function messageWithoutSecret(message: string, secret: string): string {
  const trimmed = secret.trim();
  const leaked =
    (secret.length > 0 && message.includes(secret)) ||
    (trimmed.length > 0 && trimmed !== secret && message.includes(trimmed));
  if (leaked) {
    return "Could not update the API key.";
  }
  return message;
}

export async function fetchCredentialsStatus(): Promise<CredentialsStatus> {
  const raw = await invoke<unknown>(TAURI_COMMANDS.aiCredentialsStatus);
  return credentialsStatusSchema.parse(raw);
}

export async function saveApiKey(provider: AiProviderId, apiKey: string): Promise<void> {
  const raw = await invoke<unknown>(TAURI_COMMANDS.aiSetCredential, {
    request: { provider, apiKey },
  });
  credentialSetResultSchema.parse(raw);
}

export async function clearApiKey(provider: AiProviderId): Promise<void> {
  const raw = await invoke<unknown>(TAURI_COMMANDS.aiClearCredential, {
    request: { provider },
  });
  credentialClearedResultSchema.parse(raw);
}

export async function testNimConnection(): Promise<ConnectionTestResult> {
  const raw = await invoke<unknown>(TAURI_COMMANDS.aiTestNimConnection);
  return connectionTestResultSchema.parse(raw);
}

export async function testGeminiConnection(): Promise<ConnectionTestResult> {
  const raw = await invoke<unknown>(TAURI_COMMANDS.aiTestGeminiConnection);
  return connectionTestResultSchema.parse(raw);
}
