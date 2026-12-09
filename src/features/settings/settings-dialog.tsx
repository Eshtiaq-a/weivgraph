import {
  AlertTriangle,
  CheckCircle2,
  Database,
  ExternalLink,
  Info,
  KeyRound,
  Monitor,
  Moon,
  RotateCcw,
  ShieldCheck,
  Sparkles,
  Sun,
  XCircle,
} from "lucide-react";
import { useEffect, useState } from "react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Spinner } from "@/components/ui/spinner";
import { Switch } from "@/components/ui/switch";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import {
  DEFAULT_GEMINI_MODEL,
  DEFAULT_GEMINI_VISION_MODEL,
  DEFAULT_NIM_BASE_URL,
  DEFAULT_NIM_TEXT_MODEL,
  DEFAULT_NIM_VISION_MODEL,
  GEMINI_TEXT_MODELS,
  GEMINI_VISION_MODELS,
  NIM_TEXT_MODELS,
  NIM_VISION_MODELS,
  type AiProviderId,
  type ModelPreset,
} from "@/contracts/ai";
import type { ThemePreference } from "@/lib/theme";
import { cn } from "@/lib/utils";
import { errorMessage, isTauri } from "@/services/api";
import { useAiStore } from "@/stores/ai-store";
import { useThemeStore } from "@/stores/theme-store";
import { useUiStore } from "@/stores/ui-store";

const KEY_MIN_LENGTH = 10;
const KEY_MAX_LENGTH = 512;

const THEME_OPTIONS: ReadonlyArray<{
  value: ThemePreference;
  label: string;
  description: string;
  Icon: typeof Sun;
}> = [
  {
    value: "light",
    label: "Light",
    description: "Warm paper canvas with daylight macOS translucency.",
    Icon: Sun,
  },
  {
    value: "dark",
    label: "Dark",
    description: "Low-glare charcoal surfaces tuned for deep focus.",
    Icon: Moon,
  },
  {
    value: "system",
    label: "System",
    description: "Follows your macOS Appearance setting automatically.",
    Icon: Monitor,
  },
];

export function SettingsDialog() {
  const open = useUiStore((s) => s.settingsOpen);
  const setOpen = useUiStore((s) => s.setSettingsOpen);

  const credentials = useAiStore((s) => s.credentials);
  const settings = useAiStore((s) => s.settings);
  const testingProvider = useAiStore((s) => s.testingProvider);
  const lastConnectionResult = useAiStore((s) => s.lastConnectionResult);
  const storeError = useAiStore((s) => s.error);
  const saveKey = useAiStore((s) => s.saveKey);
  const clearKey = useAiStore((s) => s.clearKey);
  const testProvider = useAiStore((s) => s.testProvider);
  const updateSettings = useAiStore((s) => s.updateSettings);
  const clearError = useAiStore((s) => s.clearError);

  const themePreference = useThemeStore((s) => s.preference);
  const resolvedTheme = useThemeStore((s) => s.resolved);
  const setThemePreference = useThemeStore((s) => s.setPreference);

  const [nimKeyInput, setNimKeyInput] = useState("");
  const [geminiKeyInput, setGeminiKeyInput] = useState("");

  const [nimBaseUrl, setNimBaseUrl] = useState(DEFAULT_NIM_BASE_URL);
  const [nimTextModel, setNimTextModel] = useState(DEFAULT_NIM_TEXT_MODEL);
  const [nimVisionModel, setNimVisionModel] = useState(DEFAULT_NIM_VISION_MODEL);

  const [geminiTextModel, setGeminiTextModel] = useState(DEFAULT_GEMINI_MODEL);
  const [geminiVisionModel, setGeminiVisionModel] = useState(DEFAULT_GEMINI_VISION_MODEL);

  const [busyAction, setBusyAction] = useState<string | null>(null);
  const [localFeedback, setLocalFeedback] = useState<{
    tone: "error" | "success";
    message: string;
  } | null>(null);

  const nativeRuntime = isTauri();

  useEffect(() => {
    if (open) {
      setLocalFeedback(null);
      clearError();
      void useAiStore.getState().refreshConfig();
    } else {
      setNimKeyInput("");
      setGeminiKeyInput("");
      setLocalFeedback(null);
    }
  }, [open, clearError]);

  useEffect(() => {
    if (!settings) {
      return;
    }
    setNimBaseUrl(settings.nimBaseUrl);
    setNimTextModel(settings.nimTextModel);
    setNimVisionModel(settings.nimVisionModel);
    setGeminiTextModel(settings.geminiTextModel);
    setGeminiVisionModel(settings.geminiVisionModel);
  }, [settings]);

  const engineMode = settings?.engineMode ?? "local";
  const primaryProvider: AiProviderId =
    settings?.primary ?? credentials?.primary ?? "nim";
  const automaticFallback = settings?.fallback ?? credentials?.fallback ?? true;

  const nimConfigured = Boolean(credentials?.nim.configured);
  const nimSuffix = credentials?.nim.keySuffix ?? null;

  const geminiConfigured = Boolean(credentials?.gemini.configured);
  const geminiSuffix = credentials?.gemini.keySuffix ?? null;

  const nimKeyTrimmed = nimKeyInput.trim();
  const nimKeyValid =
    nimKeyTrimmed.length >= KEY_MIN_LENGTH && nimKeyTrimmed.length <= KEY_MAX_LENGTH;

  const geminiKeyTrimmed = geminiKeyInput.trim();
  const geminiKeyValid =
    geminiKeyTrimmed.length >= KEY_MIN_LENGTH &&
    geminiKeyTrimmed.length <= KEY_MAX_LENGTH;

  async function handleSelectPrimary(nextPrimary: AiProviderId) {
    if (nextPrimary === primaryProvider) {
      return;
    }
    setLocalFeedback(null);
    setBusyAction("primary");
    try {
      await updateSettings({ primary: nextPrimary });
    } catch (caught) {
      setLocalFeedback({ tone: "error", message: errorMessage(caught) });
    } finally {
      setBusyAction(null);
    }
  }

  async function handleSelectEngineMode(mode: "local" | "cloud") {
    setLocalFeedback(null);
    setBusyAction("engine-mode");
    try {
      await updateSettings({ engineMode: mode });
      setLocalFeedback({
        tone: "success",
        message:
          mode === "local"
            ? "Switched to Instant Local Engine (offline, no API key required)."
            : "Switched to Cloud AI mode (NVIDIA NIM / Google Gemini).",
      });
    } catch (caught) {
      setLocalFeedback({ tone: "error", message: errorMessage(caught) });
    } finally {
      setBusyAction(null);
    }
  }

  async function handleToggleFallback(checked: boolean) {
    setLocalFeedback(null);
    setBusyAction("fallback");
    try {
      await updateSettings({ fallback: checked });
    } catch (caught) {
      setLocalFeedback({ tone: "error", message: errorMessage(caught) });
    } finally {
      setBusyAction(null);
    }
  }

  async function handleSaveKey(provider: AiProviderId) {
    const raw = provider === "nim" ? nimKeyTrimmed : geminiKeyTrimmed;
    if (raw.length < KEY_MIN_LENGTH || raw.length > KEY_MAX_LENGTH) {
      setLocalFeedback({
        tone: "error",
        message: `API key must be between ${KEY_MIN_LENGTH} and ${KEY_MAX_LENGTH} characters.`,
      });
      return;
    }

    setLocalFeedback(null);
    setBusyAction(`save-key-${provider}`);
    try {
      await saveKey(provider, raw);
      if (provider === "nim") {
        setNimKeyInput("");
      } else {
        setGeminiKeyInput("");
      }
      setLocalFeedback({
        tone: "success",
        message: `${provider === "nim" ? "NVIDIA NIM" : "Google Gemini"} key saved to macOS Keychain.`,
      });
    } catch (caught) {
      if (provider === "nim") {
        setNimKeyInput("");
      } else {
        setGeminiKeyInput("");
      }
      setLocalFeedback({ tone: "error", message: errorMessage(caught) });
    } finally {
      setBusyAction(null);
    }
  }

  async function handleClearKey(provider: AiProviderId) {
    setLocalFeedback(null);
    setBusyAction(`clear-key-${provider}`);
    try {
      await clearKey(provider);
      setLocalFeedback({
        tone: "success",
        message: `${provider === "nim" ? "NVIDIA NIM" : "Google Gemini"} key removed from Keychain.`,
      });
    } catch (caught) {
      setLocalFeedback({ tone: "error", message: errorMessage(caught) });
    } finally {
      setBusyAction(null);
    }
  }

  async function handleSaveNimModels() {
    const baseUrl = nimBaseUrl.trim() || DEFAULT_NIM_BASE_URL;
    const textModel = nimTextModel.trim() || DEFAULT_NIM_TEXT_MODEL;
    const visionModel = nimVisionModel.trim() || DEFAULT_NIM_VISION_MODEL;
    setNimBaseUrl(baseUrl);
    setNimTextModel(textModel);
    setNimVisionModel(visionModel);

    setLocalFeedback(null);
    setBusyAction("nim-models");
    try {
      await updateSettings({
        nimBaseUrl: baseUrl,
        nimTextModel: textModel,
        nimVisionModel: visionModel,
      });
      setLocalFeedback({
        tone: "success",
        message: "NVIDIA NIM model settings saved.",
      });
    } catch (caught) {
      setLocalFeedback({ tone: "error", message: errorMessage(caught) });
    } finally {
      setBusyAction(null);
    }
  }

  async function handleResetNimDefaults() {
    setNimBaseUrl(DEFAULT_NIM_BASE_URL);
    setNimTextModel(DEFAULT_NIM_TEXT_MODEL);
    setNimVisionModel(DEFAULT_NIM_VISION_MODEL);
    if (!nativeRuntime) {
      return;
    }
    setLocalFeedback(null);
    setBusyAction("nim-models");
    try {
      await updateSettings({
        nimBaseUrl: DEFAULT_NIM_BASE_URL,
        nimTextModel: DEFAULT_NIM_TEXT_MODEL,
        nimVisionModel: DEFAULT_NIM_VISION_MODEL,
      });
      setLocalFeedback({
        tone: "success",
        message: "NVIDIA NIM defaults restored.",
      });
    } catch (caught) {
      setLocalFeedback({ tone: "error", message: errorMessage(caught) });
    } finally {
      setBusyAction(null);
    }
  }

  async function handleSaveGeminiModels() {
    const textModel = geminiTextModel.trim() || DEFAULT_GEMINI_MODEL;
    const visionModel = geminiVisionModel.trim() || DEFAULT_GEMINI_VISION_MODEL;
    setGeminiTextModel(textModel);
    setGeminiVisionModel(visionModel);

    setLocalFeedback(null);
    setBusyAction("gemini-models");
    try {
      await updateSettings({
        geminiTextModel: textModel,
        geminiVisionModel: visionModel,
      });
      setLocalFeedback({
        tone: "success",
        message: "Google Gemini model settings saved.",
      });
    } catch (caught) {
      setLocalFeedback({ tone: "error", message: errorMessage(caught) });
    } finally {
      setBusyAction(null);
    }
  }

  async function handleResetGeminiDefaults() {
    setGeminiTextModel(DEFAULT_GEMINI_MODEL);
    setGeminiVisionModel(DEFAULT_GEMINI_VISION_MODEL);
    if (!nativeRuntime) {
      return;
    }
    setLocalFeedback(null);
    setBusyAction("gemini-models");
    try {
      await updateSettings({
        geminiTextModel: DEFAULT_GEMINI_MODEL,
        geminiVisionModel: DEFAULT_GEMINI_VISION_MODEL,
      });
      setLocalFeedback({
        tone: "success",
        message: "Google Gemini defaults restored.",
      });
    } catch (caught) {
      setLocalFeedback({ tone: "error", message: errorMessage(caught) });
    } finally {
      setBusyAction(null);
    }
  }

  const activeBannerError =
    localFeedback?.tone === "error" ? localFeedback.message : storeError;

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogContent className="glass-floating flex max-h-[86vh] max-w-2xl flex-col gap-4 overflow-hidden p-0">
        <DialogHeader className="shrink-0 border-b border-border/80 px-6 pt-5 pb-3.5">
          <DialogTitle>Preferences</DialogTitle>
          <DialogDescription>
            Configure AI providers, macOS Keychain credentials, appearance, and local
            storage behavior.
          </DialogDescription>
        </DialogHeader>

        <Tabs defaultValue="providers" className="flex min-h-0 flex-1 flex-col">
          <div className="shrink-0 px-6">
            <TabsList className="grid w-full grid-cols-3">
              <TabsTrigger value="providers">AI Providers</TabsTrigger>
              <TabsTrigger value="appearance">Appearance</TabsTrigger>
              <TabsTrigger value="privacy">Privacy &amp; Storage</TabsTrigger>
            </TabsList>
          </div>

          {/* TAB 1: AI PROVIDERS */}
          <TabsContent
            value="providers"
            className="mt-0 min-h-0 flex-1 overflow-y-auto px-6 py-4"
          >
            <div className="grid gap-4">
              {!nativeRuntime ? (
                <Alert variant="warning">
                  <AlertTriangle className="size-4" aria-hidden />
                  <AlertTitle>Browser Preview Mode</AlertTitle>
                  <AlertDescription>
                    macOS Keychain storage and live provider connection checks require
                    running the native desktop app via <code>pnpm tauri dev</code>.
                  </AlertDescription>
                </Alert>
              ) : null}

              {activeBannerError ? (
                <Alert variant="destructive">
                  <XCircle className="size-4" aria-hidden />
                  <AlertTitle>Configuration Error</AlertTitle>
                  <AlertDescription>{activeBannerError}</AlertDescription>
                </Alert>
              ) : localFeedback?.tone === "success" ? (
                <Alert variant="success">
                  <CheckCircle2 className="size-4" aria-hidden />
                  <AlertTitle>Saved</AlertTitle>
                  <AlertDescription>{localFeedback.message}</AlertDescription>
                </Alert>
              ) : null}

              {/* Engine Mode: Instant Local vs Optional Cloud AI */}
              <section
                aria-labelledby="engine-mode-heading"
                className="rounded-lg border border-border bg-surface/85 p-4 shadow-2xs"
              >
                <div className="mb-3">
                  <h4
                    id="engine-mode-heading"
                    className="text-sm font-semibold text-foreground"
                  >
                    Graph Generation Engine
                  </h4>
                  <p className="text-xs text-muted-foreground">
                    Instant Local builds graphs in milliseconds offline with zero API keys
                    (using macOS Apple Vision OCR for screenshots). Switch to Cloud AI
                    anytime for LLM expansion.
                  </p>
                </div>

                <div
                  role="radiogroup"
                  aria-label="Graph Generation Engine"
                  className="grid gap-2 sm:grid-cols-2"
                >
                  <button
                    type="button"
                    role="radio"
                    aria-checked={engineMode === "local"}
                    disabled={busyAction === "engine-mode"}
                    onClick={() => void handleSelectEngineMode("local")}
                    className={cn(
                      "flex flex-col items-start gap-1 rounded-md border p-3 text-left transition-theme focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring",
                      engineMode === "local"
                        ? "border-primary bg-accent/70 text-accent-foreground"
                        : "border-border bg-surface text-foreground hover:bg-muted/60",
                    )}
                  >
                    <div className="flex w-full items-center justify-between">
                      <span className="text-xs font-semibold">Instant Local</span>
                      {engineMode === "local" ? (
                        <Badge variant="default" className="text-[10px]">
                          Active
                        </Badge>
                      ) : null}
                    </div>
                    <span className="text-[11px] text-muted-foreground">
                      100% offline · Apple Vision OCR · No API key
                    </span>
                  </button>

                  <button
                    type="button"
                    role="radio"
                    aria-checked={engineMode === "cloud"}
                    disabled={busyAction === "engine-mode"}
                    onClick={() => void handleSelectEngineMode("cloud")}
                    className={cn(
                      "flex flex-col items-start gap-1 rounded-md border p-3 text-left transition-theme focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring",
                      engineMode === "cloud"
                        ? "border-primary bg-accent/70 text-accent-foreground"
                        : "border-border bg-surface text-foreground hover:bg-muted/60",
                    )}
                  >
                    <div className="flex w-full items-center justify-between">
                      <span className="text-xs font-semibold">Cloud AI</span>
                      {engineMode === "cloud" ? (
                        <Badge variant="default" className="text-[10px]">
                          Active
                        </Badge>
                      ) : null}
                    </div>
                    <span className="text-[11px] text-muted-foreground">
                      NVIDIA NIM / Google Gemini (Keychain keys)
                    </span>
                  </button>
                </div>
              </section>

              {/* Routing & Automatic Fallback */}
              <section
                aria-labelledby="ai-routing-heading"
                className="rounded-lg border border-border bg-surface/85 p-4 shadow-2xs"
              >
                <div className="mb-3">
                  <h4
                    id="ai-routing-heading"
                    className="text-sm font-semibold text-foreground"
                  >
                    Provider Routing
                  </h4>
                  <p className="text-xs text-muted-foreground">
                    Choose which AI engine runs first for graph generation and assist
                    actions.
                  </p>
                </div>

                <div
                  role="radiogroup"
                  aria-label="Primary AI Provider"
                  className="grid gap-2 sm:grid-cols-2"
                >
                  <button
                    type="button"
                    role="radio"
                    aria-checked={primaryProvider === "nim"}
                    disabled={busyAction === "primary"}
                    onClick={() => void handleSelectPrimary("nim")}
                    className={cn(
                      "flex flex-col items-start gap-1 rounded-md border p-3 text-left transition-theme focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring",
                      primaryProvider === "nim"
                        ? "border-primary bg-accent/70 text-accent-foreground"
                        : "border-border bg-surface text-foreground hover:bg-muted/60",
                    )}
                  >
                    <div className="flex w-full items-center justify-between">
                      <span className="text-xs font-semibold">NVIDIA NIM</span>
                      {primaryProvider === "nim" ? (
                        <Badge variant="default" className="text-[10px]">
                          Primary
                        </Badge>
                      ) : null}
                    </div>
                    <span className="text-[11px] text-muted-foreground">
                      Nemotron 120B text &amp; vision models
                    </span>
                  </button>

                  <button
                    type="button"
                    role="radio"
                    aria-checked={primaryProvider === "gemini"}
                    disabled={busyAction === "primary"}
                    onClick={() => void handleSelectPrimary("gemini")}
                    className={cn(
                      "flex flex-col items-start gap-1 rounded-md border p-3 text-left transition-theme focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring",
                      primaryProvider === "gemini"
                        ? "border-primary bg-accent/70 text-accent-foreground"
                        : "border-border bg-surface text-foreground hover:bg-muted/60",
                    )}
                  >
                    <div className="flex w-full items-center justify-between">
                      <span className="text-xs font-semibold">Google Gemini</span>
                      {primaryProvider === "gemini" ? (
                        <Badge variant="default" className="text-[10px]">
                          Primary
                        </Badge>
                      ) : null}
                    </div>
                    <span className="text-[11px] text-muted-foreground">
                      Gemini 2.5 Flash multimodal reasoning
                    </span>
                  </button>
                </div>

                <div className="mt-3.5 flex items-start justify-between gap-4 border-t border-border/70 pt-3.5">
                  <div className="grid gap-0.5">
                    <Label htmlFor="automatic-fallback-switch" className="text-xs">
                      Automatic Fallback
                    </Label>
                    <p className="text-xs text-muted-foreground">
                      If primary provider fails or hits an outage, automatically fall back
                      to the backup provider when its key is configured.
                    </p>
                  </div>
                  <Switch
                    id="automatic-fallback-switch"
                    checked={automaticFallback}
                    disabled={busyAction === "fallback"}
                    onCheckedChange={(checked) => void handleToggleFallback(checked)}
                    aria-label="Automatic Fallback"
                  />
                </div>
              </section>

              {/* NVIDIA NIM Card */}
              <section
                aria-labelledby="nim-provider-heading"
                className="grid gap-3.5 rounded-lg border border-border bg-surface/85 p-4 shadow-2xs"
              >
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    <Sparkles className="size-4 text-primary" aria-hidden />
                    <h4
                      id="nim-provider-heading"
                      className="text-sm font-semibold text-foreground"
                    >
                      NVIDIA NIM
                    </h4>
                  </div>
                  <Badge variant={nimConfigured ? "success" : "secondary"}>
                    {nimConfigured
                      ? `Configured ••••${nimSuffix ?? "••••"}`
                      : "Not configured"}
                  </Badge>
                </div>

                <div className="grid gap-2">
                  <Label htmlFor="nim-api-key" className="text-xs">
                    API Key (stored in macOS Keychain)
                  </Label>
                  <div className="flex flex-wrap items-center gap-2">
                    <Input
                      id="nim-api-key"
                      type="password"
                      value={nimKeyInput}
                      onChange={(e) => setNimKeyInput(e.target.value)}
                      placeholder="nvapi-…"
                      autoComplete="off"
                      spellCheck={false}
                      className="min-w-48 flex-1 font-mono text-xs"
                    />
                    <Button
                      type="button"
                      size="sm"
                      disabled={!nimKeyValid || busyAction === "save-key-nim"}
                      onClick={() => void handleSaveKey("nim")}
                    >
                      {busyAction === "save-key-nim" ? (
                        <Spinner label="Saving NIM key" />
                      ) : null}
                      Save Key
                    </Button>
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      disabled={busyAction === "clear-key-nim"}
                      onClick={() => void handleClearKey("nim")}
                    >
                      Clear Key
                    </Button>
                    <Button
                      type="button"
                      size="sm"
                      variant="secondary"
                      disabled={testingProvider !== null}
                      onClick={() => void testProvider("nim")}
                    >
                      {testingProvider === "nim" ? (
                        <Spinner label="Testing NIM connection" />
                      ) : null}
                      Test Connection
                    </Button>
                  </div>
                  {nimKeyTrimmed.length > 0 && !nimKeyValid ? (
                    <p className="text-[11px] text-muted-foreground">
                      Enter between {KEY_MIN_LENGTH} and {KEY_MAX_LENGTH} characters to
                      save.
                    </p>
                  ) : null}
                  {lastConnectionResult?.provider === "nim" ? (
                    <div
                      role="status"
                      className={cn(
                        "flex items-center gap-1.5 text-xs font-medium",
                        lastConnectionResult.ok ? "text-success" : "text-destructive",
                      )}
                    >
                      {lastConnectionResult.ok ? (
                        <CheckCircle2 className="size-3.5 shrink-0" aria-hidden />
                      ) : (
                        <XCircle className="size-3.5 shrink-0" aria-hidden />
                      )}
                      <span>{lastConnectionResult.detail}</span>
                    </div>
                  ) : null}
                </div>

                <div className="grid gap-2.5 border-t border-border/70 pt-3">
                  <div className="grid gap-1.5">
                    <Label htmlFor="nim-base-url" className="text-xs">
                      NIM Base URL
                    </Label>
                    <Input
                      id="nim-base-url"
                      value={nimBaseUrl}
                      onChange={(e) => setNimBaseUrl(e.target.value)}
                      placeholder={DEFAULT_NIM_BASE_URL}
                      className="h-8 font-mono text-xs"
                    />
                  </div>

                  <div className="grid gap-3 sm:grid-cols-2">
                    <ModelPickerField
                      id="nim-text-model"
                      label="Text Model"
                      value={nimTextModel}
                      onChange={setNimTextModel}
                      presets={NIM_TEXT_MODELS}
                      placeholder={DEFAULT_NIM_TEXT_MODEL}
                    />
                    <ModelPickerField
                      id="nim-vision-model"
                      label="Vision Model"
                      value={nimVisionModel}
                      onChange={setNimVisionModel}
                      presets={NIM_VISION_MODELS}
                      placeholder={DEFAULT_NIM_VISION_MODEL}
                    />
                  </div>

                  <div className="flex items-center justify-end gap-2 pt-1">
                    <Button
                      type="button"
                      size="sm"
                      variant="ghost"
                      disabled={busyAction === "nim-models"}
                      onClick={() => void handleResetNimDefaults()}
                    >
                      <RotateCcw className="size-3.5" />
                      Reset Defaults
                    </Button>
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      disabled={busyAction === "nim-models"}
                      onClick={() => void handleSaveNimModels()}
                    >
                      Save Model Settings
                    </Button>
                  </div>
                </div>
              </section>

              {/* Google Gemini Card */}
              <section
                aria-labelledby="gemini-provider-heading"
                className="grid gap-3.5 rounded-lg border border-border bg-surface/85 p-4 shadow-2xs"
              >
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    <Sparkles className="size-4 text-primary" aria-hidden />
                    <h4
                      id="gemini-provider-heading"
                      className="text-sm font-semibold text-foreground"
                    >
                      Google Gemini
                    </h4>
                  </div>
                  <Badge variant={geminiConfigured ? "success" : "secondary"}>
                    {geminiConfigured
                      ? `Configured ••••${geminiSuffix ?? "••••"}`
                      : "Not configured"}
                  </Badge>
                </div>

                <div className="grid gap-2">
                  <Label htmlFor="gemini-api-key" className="text-xs">
                    API Key (stored in macOS Keychain)
                  </Label>
                  <div className="flex flex-wrap items-center gap-2">
                    <Input
                      id="gemini-api-key"
                      type="password"
                      value={geminiKeyInput}
                      onChange={(e) => setGeminiKeyInput(e.target.value)}
                      placeholder="AIza…"
                      autoComplete="off"
                      spellCheck={false}
                      className="min-w-48 flex-1 font-mono text-xs"
                    />
                    <Button
                      type="button"
                      size="sm"
                      disabled={!geminiKeyValid || busyAction === "save-key-gemini"}
                      onClick={() => void handleSaveKey("gemini")}
                    >
                      {busyAction === "save-key-gemini" ? (
                        <Spinner label="Saving Gemini key" />
                      ) : null}
                      Save Key
                    </Button>
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      disabled={busyAction === "clear-key-gemini"}
                      onClick={() => void handleClearKey("gemini")}
                    >
                      Clear Key
                    </Button>
                    <Button
                      type="button"
                      size="sm"
                      variant="secondary"
                      disabled={testingProvider !== null}
                      onClick={() => void testProvider("gemini")}
                    >
                      {testingProvider === "gemini" ? (
                        <Spinner label="Testing Gemini connection" />
                      ) : null}
                      Test Connection
                    </Button>
                  </div>
                  {geminiKeyTrimmed.length > 0 && !geminiKeyValid ? (
                    <p className="text-[11px] text-muted-foreground">
                      Enter between {KEY_MIN_LENGTH} and {KEY_MAX_LENGTH} characters to
                      save.
                    </p>
                  ) : null}
                  {lastConnectionResult?.provider === "gemini" ? (
                    <div
                      role="status"
                      className={cn(
                        "flex items-center gap-1.5 text-xs font-medium",
                        lastConnectionResult.ok ? "text-success" : "text-destructive",
                      )}
                    >
                      {lastConnectionResult.ok ? (
                        <CheckCircle2 className="size-3.5 shrink-0" aria-hidden />
                      ) : (
                        <XCircle className="size-3.5 shrink-0" aria-hidden />
                      )}
                      <span>{lastConnectionResult.detail}</span>
                    </div>
                  ) : null}
                </div>

                <div className="grid gap-2.5 border-t border-border/70 pt-3">
                  <div className="grid gap-3 sm:grid-cols-2">
                    <ModelPickerField
                      id="gemini-text-model"
                      label="Text Model"
                      value={geminiTextModel}
                      onChange={setGeminiTextModel}
                      presets={GEMINI_TEXT_MODELS}
                      placeholder={DEFAULT_GEMINI_MODEL}
                    />
                    <ModelPickerField
                      id="gemini-vision-model"
                      label="Vision Model"
                      value={geminiVisionModel}
                      onChange={setGeminiVisionModel}
                      presets={GEMINI_VISION_MODELS}
                      placeholder={DEFAULT_GEMINI_VISION_MODEL}
                    />
                  </div>

                  <div className="flex items-center justify-end gap-2 pt-1">
                    <Button
                      type="button"
                      size="sm"
                      variant="ghost"
                      disabled={busyAction === "gemini-models"}
                      onClick={() => void handleResetGeminiDefaults()}
                    >
                      <RotateCcw className="size-3.5" />
                      Reset Defaults
                    </Button>
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      disabled={busyAction === "gemini-models"}
                      onClick={() => void handleSaveGeminiModels()}
                    >
                      Save Model Settings
                    </Button>
                  </div>
                </div>
              </section>
            </div>
          </TabsContent>

          {/* TAB 2: APPEARANCE */}
          <TabsContent
            value="appearance"
            className="mt-0 min-h-0 flex-1 overflow-y-auto px-6 py-4"
          >
            <div className="grid gap-4">
              <div>
                <h4 className="text-sm font-semibold text-foreground">Theme</h4>
                <p className="text-xs text-muted-foreground">
                  Select how WeivGraph renders surfaces, chrome vibrancy, and high-contrast
                  graph canvases. Currently active:{" "}
                  <strong className="font-medium text-foreground capitalize">
                    {resolvedTheme}
                  </strong>
                  .
                </p>
              </div>

              <div
                role="radiogroup"
                aria-label="Application theme"
                className="grid gap-3 sm:grid-cols-3"
              >
                {THEME_OPTIONS.map(({ value, label, description, Icon }) => {
                  const selected = themePreference === value;
                  return (
                    <button
                      key={value}
                      type="button"
                      role="radio"
                      aria-checked={selected}
                      onClick={() => setThemePreference(value)}
                      className={cn(
                        "flex flex-col items-start gap-2.5 rounded-lg border p-4 text-left transition-theme focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring",
                        selected
                          ? "border-primary bg-accent/70 text-accent-foreground shadow-xs"
                          : "border-border bg-surface/85 text-foreground hover:bg-muted/60",
                      )}
                    >
                      <div className="flex w-full items-center justify-between">
                        <span className="inline-flex size-8 items-center justify-center rounded-md bg-surface text-primary ring-1 ring-border">
                          <Icon className="size-4" aria-hidden />
                        </span>
                        {selected ? (
                          <Badge variant="default" className="text-[10px]">
                            Active
                          </Badge>
                        ) : null}
                      </div>
                      <div>
                        <div className="text-sm font-semibold">{label}</div>
                        <p className="mt-0.5 text-xs leading-snug text-muted-foreground">
                          {description}
                        </p>
                      </div>
                    </button>
                  );
                })}
              </div>

              <Alert variant="info">
                <Info className="size-4" aria-hidden />
                <AlertTitle>macOS Accessibility Integration</AlertTitle>
                <AlertDescription>
                  Liquid Glass toolbars and sidebars automatically fall back to opaque,
                  high-contrast surfaces when <em>Reduce transparency</em> or{" "}
                  <em>Increase contrast</em> is enabled in macOS System Settings.
                </AlertDescription>
              </Alert>
            </div>
          </TabsContent>

          {/* TAB 3: PRIVACY & STORAGE */}
          <TabsContent
            value="privacy"
            className="mt-0 min-h-0 flex-1 overflow-y-auto px-6 py-4"
          >
            <div className="grid gap-3.5">
              <div className="flex items-start gap-3 rounded-lg border border-border bg-surface/85 p-4">
                <span className="mt-0.5 inline-flex size-8 shrink-0 items-center justify-center rounded-md bg-accent text-accent-foreground">
                  <Database className="size-4" aria-hidden />
                </span>
                <div className="grid gap-1">
                  <h4 className="text-sm font-semibold text-foreground">
                    100% Local-First Workspace Data
                  </h4>
                  <p className="text-xs leading-relaxed text-foreground-secondary">
                    Your projects, knowledge graphs, view layouts, and imported files
                    (PDFs, screenshots, notes, and images) live locally on your Mac inside
                    SQLite and your application data directory. No cloud account or sync
                    service is required.
                  </p>
                </div>
              </div>

              <div className="flex items-start gap-3 rounded-lg border border-border bg-surface/85 p-4">
                <span className="mt-0.5 inline-flex size-8 shrink-0 items-center justify-center rounded-md bg-accent text-accent-foreground">
                  <KeyRound className="size-4" aria-hidden />
                </span>
                <div className="grid gap-1">
                  <h4 className="text-sm font-semibold text-foreground">
                    macOS Keychain Credential Isolation
                  </h4>
                  <p className="text-xs leading-relaxed text-foreground-secondary">
                    API keys for NVIDIA NIM and Google Gemini are stored exclusively in the
                    native macOS Keychain. Keys cross IPC once when saved, are cleared from
                    memory immediately, and never enter SQLite, localStorage, or logs.
                  </p>
                </div>
              </div>

              <div className="flex items-start gap-3 rounded-lg border border-border bg-surface/85 p-4">
                <span className="mt-0.5 inline-flex size-8 shrink-0 items-center justify-center rounded-md bg-accent text-accent-foreground">
                  <ShieldCheck className="size-4" aria-hidden />
                </span>
                <div className="grid gap-1">
                  <h4 className="text-sm font-semibold text-foreground">
                    Explicit, Opt-In AI Requests
                  </h4>
                  <p className="text-xs leading-relaxed text-foreground-secondary">
                    Source content and graph context are transmitted to NVIDIA NIM or
                    Google Gemini only when you explicitly run <strong>Generate</strong> or
                    an <strong>AI Assist</strong> action. Every AI output arrives as a
                    reviewable proposal before modifying your graph.
                  </p>
                </div>
              </div>

              <div className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-border bg-surface/85 p-4">
                <div className="grid gap-0.5">
                  <h4 className="text-sm font-semibold text-foreground">
                    WeivGraph v0.4.2
                  </h4>
                  <p className="text-xs text-foreground-secondary">
                    Replacing WeivGraph.app in Applications preserves all local projects and Keychain API keys.
                  </p>
                </div>
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  onClick={() => {
                    const url = "https://github.com/Eshtiaq-a/weivgraph/releases/latest";
                    void import("@tauri-apps/plugin-opener")
                      .then(({ openUrl }) => openUrl(url))
                      .catch(() => {
                        window.open(url, "_blank", "noopener,noreferrer");
                      });
                  }}
                >
                  <ExternalLink className="size-3.5" />
                  Check for Updates…
                </Button>
              </div>
            </div>
          </TabsContent>
        </Tabs>
      </DialogContent>
    </Dialog>
  );
}

function ModelPickerField({
  id,
  label,
  value,
  onChange,
  presets,
  placeholder,
}: {
  id: string;
  label: string;
  value: string;
  onChange: (next: string) => void;
  presets: readonly ModelPreset[];
  placeholder: string;
}) {
  const matchedPreset = presets.find((p) => p.id === value.trim());
  const [customMode, setCustomMode] = useState(false);
  const showCustomInput = customMode || (!matchedPreset && value.trim().length > 0);
  const selectValue = showCustomInput ? "__custom__" : (matchedPreset?.id ?? "__custom__");

  return (
    <div className="grid gap-1.5">
      <Label htmlFor={id} className="text-xs">
        {label}
      </Label>
      <select
        id={id}
        value={selectValue}
        onChange={(e) => {
          const next = e.target.value;
          if (next === "__custom__") {
            setCustomMode(true);
          } else {
            setCustomMode(false);
            onChange(next);
          }
        }}
        className="border-border bg-surface text-foreground focus-visible:ring-ring flex h-8 w-full rounded-md border px-2.5 text-xs shadow-2xs focus-visible:ring-2 focus-visible:outline-none"
      >
        {presets.map((preset) => (
          <option key={preset.id} value={preset.id}>
            {preset.label} — {preset.badge}
          </option>
        ))}
        <option value="__custom__">Custom model ID…</option>
      </select>
      {showCustomInput ? (
        <Input
          aria-label={`Custom ${label} ID`}
          value={value}
          onChange={(e) => onChange(e.target.value)}
          placeholder={placeholder}
          className="h-8 font-mono text-xs"
        />
      ) : matchedPreset ? (
        <p className="text-[11px] leading-snug text-muted-foreground">
          {matchedPreset.description}{" "}
          <span className="font-mono text-[10px] opacity-75">({matchedPreset.id})</span>
        </p>
      ) : null}
    </div>
  );
}
