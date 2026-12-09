import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import {
  DEFAULT_GEMINI_MODEL,
  DEFAULT_NIM_BASE_URL,
  DEFAULT_NIM_TEXT_MODEL,
  DEFAULT_NIM_VISION_MODEL,
} from "@/contracts/ai";
import { useAiStore } from "@/stores/ai-store";
import { useThemeStore } from "@/stores/theme-store";
import { useUiStore } from "@/stores/ui-store";
import { SettingsDialog } from "./settings-dialog";

describe("SettingsDialog", () => {
  const refreshConfigMock = vi.fn(async () => {});
  const saveKeyMock = vi.fn(async () => {});
  const clearKeyMock = vi.fn(async () => {});
  const testProviderMock = vi.fn(async () => true);
  const updateSettingsMock = vi.fn(async () => {});

  beforeEach(() => {
    vi.clearAllMocks();
    useUiStore.setState({ settingsOpen: true });
    useThemeStore.setState({ preference: "system", resolved: "light", hydrated: true });
    useAiStore.setState({
      credentials: {
        primary: "nim",
        fallback: true,
        nim: { configured: true, keySuffix: "7f2a" },
        gemini: { configured: false, keySuffix: null },
      },
      settings: {
        engineMode: "local",
        primary: "nim",
        fallback: true,
        nimBaseUrl: DEFAULT_NIM_BASE_URL,
        nimTextModel: DEFAULT_NIM_TEXT_MODEL,
        nimVisionModel: DEFAULT_NIM_VISION_MODEL,
        geminiTextModel: DEFAULT_GEMINI_MODEL,
        geminiVisionModel: DEFAULT_GEMINI_MODEL,
      },
      loadingConfig: false,
      testingProvider: null,
      lastConnectionResult: null,
      error: null,
      refreshConfig: refreshConfigMock,
      saveKey: saveKeyMock,
      clearKey: clearKeyMock,
      testProvider: testProviderMock,
      updateSettings: updateSettingsMock,
    });
  });

  it("renders AI Providers tab, refreshes config on open, and shows Keychain status badges", () => {
    render(<SettingsDialog />);

    expect(screen.getByRole("dialog")).toBeInTheDocument();
    expect(refreshConfigMock).toHaveBeenCalledTimes(1);
    expect(screen.getByText("Browser Preview Mode")).toBeInTheDocument();
    expect(screen.getByText("Configured ••••7f2a")).toBeInTheDocument();
    expect(screen.getByText("Not configured")).toBeInTheDocument();
    expect(screen.getByLabelText("NIM Base URL")).toHaveValue(DEFAULT_NIM_BASE_URL);
    expect(screen.getByLabelText("Automatic Fallback")).toHaveAttribute(
      "aria-checked",
      "true",
    );
  });

  it("validates API key length and clears React input state immediately after saveKey", async () => {
    const user = userEvent.setup();
    render(<SettingsDialog />);

    const nimSection = screen.getByRole("region", { name: "NVIDIA NIM" });
    const keyInput = within(nimSection).getByLabelText(
      "API Key (stored in macOS Keychain)",
    );
    const saveButton = within(nimSection).getByRole("button", { name: "Save Key" });

    expect(saveButton).toBeDisabled();

    await user.type(keyInput, "short");
    expect(saveButton).toBeDisabled();

    await user.clear(keyInput);
    await user.type(keyInput, "nvapi-secret-key-123456");
    expect(saveButton).toBeEnabled();

    await user.click(saveButton);
    expect(saveKeyMock).toHaveBeenCalledWith("nim", "nvapi-secret-key-123456");
    expect(keyInput).toHaveValue("");
  });

  it("switches to Appearance tab and updates theme preference", async () => {
    const user = userEvent.setup();
    render(<SettingsDialog />);

    await user.click(screen.getByRole("tab", { name: "Appearance" }));

    const darkRadio = screen.getByRole("radio", { name: /Dark/i });
    await user.click(darkRadio);

    expect(useThemeStore.getState().preference).toBe("dark");
    expect(darkRadio).toHaveAttribute("aria-checked", "true");
  });

  it("switches to Privacy & Storage tab and explains local SQLite and Keychain isolation", async () => {
    const user = userEvent.setup();
    render(<SettingsDialog />);

    await user.click(screen.getByRole("tab", { name: /Privacy & Storage/i }));

    expect(screen.getByText("100% Local-First Workspace Data")).toBeInTheDocument();
    expect(screen.getByText("macOS Keychain Credential Isolation")).toBeInTheDocument();
    expect(screen.getByText("Explicit, Opt-In AI Requests")).toBeInTheDocument();
  });

  it("switches Graph Generation Engine between Instant Local and Cloud AI", async () => {
    const user = userEvent.setup();
    render(<SettingsDialog />);

    const localRadio = screen.getByRole("radio", { name: /Instant Local/i });
    const cloudRadio = screen.getByRole("radio", { name: /Cloud AI/i });
    expect(localRadio).toHaveAttribute("aria-checked", "true");
    expect(cloudRadio).toHaveAttribute("aria-checked", "false");

    await user.click(cloudRadio);
    expect(updateSettingsMock).toHaveBeenCalledWith({ engineMode: "cloud" });
  });

  it("lets the user pick a recommended NIM model from the curated list and save it", async () => {
    const user = userEvent.setup();
    render(<SettingsDialog />);

    const nimSection = screen.getByRole("region", { name: "NVIDIA NIM" });
    const textSelect = within(nimSection).getByLabelText("Text Model");
    await user.selectOptions(textSelect, "meta/llama-3.3-70b-instruct");

    await user.click(
      within(nimSection).getByRole("button", { name: "Save Model Settings" }),
    );
    expect(updateSettingsMock).toHaveBeenCalledWith(
      expect.objectContaining({
        nimTextModel: "meta/llama-3.3-70b-instruct",
      }),
    );
  });
});
