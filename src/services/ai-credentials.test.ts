import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { DEFAULT_GEMINI_MODEL, DEFAULT_NIM_TEXT_MODEL } from "@/contracts/ai";
import { TAURI_COMMANDS } from "@/contracts";
import {
  clearApiKey,
  messageWithoutSecret,
  saveApiKey,
  testGeminiConnection,
  testNimConnection,
} from "@/services/ai-credentials";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

const invokeMock = vi.mocked(invoke);
const FAKE_KEY = "nim-key-not-a-secret";

describe("ai credential commands", () => {
  beforeEach(() => {
    invokeMock.mockReset();
  });

  it("hides a key that leaks into an error message", () => {
    expect(messageWithoutSecret(`rejected ${FAKE_KEY}`, FAKE_KEY)).toBe(
      "Could not update the API key.",
    );
    expect(messageWithoutSecret("NVIDIA NIM API key is not configured", "")).toBe(
      "NVIDIA NIM API key is not configured",
    );
  });

  it("sends a key once and does not return it", async () => {
    invokeMock.mockResolvedValue({ configured: true, provider: "nim" });

    await saveApiKey("nim", FAKE_KEY);

    expect(invokeMock).toHaveBeenCalledTimes(1);
    expect(invokeMock).toHaveBeenCalledWith(TAURI_COMMANDS.aiSetCredential, {
      request: { provider: "nim", apiKey: FAKE_KEY },
    });
  });

  it("clears a provider without sending a key", async () => {
    invokeMock.mockResolvedValue({ configured: false, provider: "gemini" });

    await clearApiKey("gemini");

    expect(invokeMock).toHaveBeenCalledWith(TAURI_COMMANDS.aiClearCredential, {
      request: { provider: "gemini" },
    });
  });

  it("tests each provider through its own command", async () => {
    invokeMock
      .mockResolvedValueOnce({
        ok: true,
        provider: "nim",
        model: DEFAULT_NIM_TEXT_MODEL,
      })
      .mockResolvedValueOnce({
        ok: true,
        provider: "gemini",
        model: DEFAULT_GEMINI_MODEL,
      });

    await testNimConnection();
    await testGeminiConnection();

    expect(invokeMock).toHaveBeenNthCalledWith(1, TAURI_COMMANDS.aiTestNimConnection);
    expect(invokeMock).toHaveBeenNthCalledWith(2, TAURI_COMMANDS.aiTestGeminiConnection);
  });
});
