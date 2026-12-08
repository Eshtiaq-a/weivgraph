import { invoke } from "@tauri-apps/api/core";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { DEFAULT_NIM_TEXT_MODEL } from "@/contracts/ai";
import { TAURI_COMMANDS } from "@/contracts";
import { AiKeysPanel } from "@/features/settings/ai-keys-panel";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

const invokeMock = vi.mocked(invoke);
const FAKE_KEY = "nim-key-not-a-secret";

const status = {
  primary: "nim",
  fallback: true,
  nim: { configured: false, keySuffix: null },
  gemini: { configured: true, keySuffix: "lmno" },
};

describe("AI key settings", () => {
  beforeEach(() => {
    localStorage.clear();
    invokeMock.mockReset();
    invokeMock.mockImplementation(async (command: string) => {
      if (command === TAURI_COMMANDS.aiCredentialsStatus) {
        return status;
      }
      if (command === TAURI_COMMANDS.aiSetCredential) {
        return { configured: true, provider: "nim" };
      }
      if (command === TAURI_COMMANDS.aiTestNimConnection) {
        return { ok: true, provider: "nim", model: DEFAULT_NIM_TEXT_MODEL };
      }
      throw new Error(`unexpected command ${command}`);
    });
  });

  it("saves a NIM key through Keychain commands and does not keep it", async () => {
    const user = userEvent.setup();
    const logs = vi.spyOn(console, "log").mockImplementation(() => undefined);
    const infos = vi.spyOn(console, "info").mockImplementation(() => undefined);
    const debugs = vi.spyOn(console, "debug").mockImplementation(() => undefined);
    const warns = vi.spyOn(console, "warn").mockImplementation(() => undefined);
    const errors = vi.spyOn(console, "error").mockImplementation(() => undefined);

    render(<AiKeysPanel />);
    expect(await screen.findByText("Not configured")).toBeInTheDocument();
    expect(screen.getByText("Configured · ending in lmno")).toBeInTheDocument();

    await user.type(screen.getByLabelText("NVIDIA NIM API key"), FAKE_KEY);
    await user.click(screen.getByRole("button", { name: "Save NVIDIA NIM key" }));

    expect(await screen.findByRole("status")).toHaveTextContent(
      "NVIDIA NIM key saved to the Keychain.",
    );
    expect(screen.getByLabelText("NVIDIA NIM API key")).toHaveValue("");
    expect(invokeMock).toHaveBeenCalledWith(TAURI_COMMANDS.aiSetCredential, {
      request: { provider: "nim", apiKey: FAKE_KEY },
    });

    const stored = JSON.stringify(localStorage);
    const logged = [logs, infos, debugs, warns, errors]
      .flatMap((spy) => spy.mock.calls)
      .flat()
      .map((value) => String(value))
      .join("\n");
    expect(stored).not.toContain(FAKE_KEY);
    expect(logged).not.toContain(FAKE_KEY);
    expect(document.body.innerHTML).not.toContain(FAKE_KEY);

    logs.mockRestore();
    infos.mockRestore();
    debugs.mockRestore();
    warns.mockRestore();
    errors.mockRestore();
  });
});
