import { useEffect, useState } from "react";
import type { AiProviderId } from "@/contracts/ai";
import { parseCommandError } from "@/contracts";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { SectionHeader } from "@/components/ui/section-header";
import {
  clearApiKey,
  fetchCredentialsStatus,
  messageWithoutSecret,
  saveApiKey,
  testGeminiConnection,
  testNimConnection,
  type CredentialsStatus,
} from "@/services/ai-credentials";

const KEY_MIN = 10;
const KEY_MAX = 512;

type Drafts = Record<AiProviderId, string>;

const EMPTY_DRAFTS: Drafts = { nim: "", gemini: "" };

type KeyFields = {
  title: string;
  description: string;
  provider: AiProviderId;
};

const FIELDS: KeyFields[] = [
  {
    provider: "nim",
    title: "NVIDIA NIM",
    description: "Primary provider. The key is saved in the macOS Keychain.",
  },
  {
    provider: "gemini",
    title: "Gemini",
    description: "Backup provider. Used when NIM is unavailable.",
  },
];

function statusLabel(configured: boolean, keySuffix: string | null): string {
  if (!configured) {
    return "Not configured";
  }
  if (keySuffix) {
    return `Configured · ending in ${keySuffix}`;
  }
  return "Configured";
}

export function AiKeysPanel() {
  const [status, setStatus] = useState<CredentialsStatus | null>(null);
  const [drafts, setDrafts] = useState<Drafts>(EMPTY_DRAFTS);
  const [busy, setBusy] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);

  async function refresh() {
    const next = await fetchCredentialsStatus();
    setStatus(next);
  }

  useEffect(() => {
    let active = true;
    void fetchCredentialsStatus()
      .then((next) => {
        if (active) {
          setStatus(next);
        }
      })
      .catch((caught: unknown) => {
        if (active) {
          setMessage(messageWithoutSecret(parseCommandError(caught).message, ""));
        }
      });
    return () => {
      active = false;
    };
  }, []);

  function report(caught: unknown, secret: string) {
    setMessage(messageWithoutSecret(parseCommandError(caught).message, secret));
  }

  async function save(provider: AiProviderId) {
    const apiKey = drafts[provider];
    if (apiKey.length < KEY_MIN || apiKey.length > KEY_MAX) {
      return;
    }
    setBusy(`${provider}-save`);
    setMessage(null);
    try {
      await saveApiKey(provider, apiKey);
      setDrafts((current) => ({ ...current, [provider]: "" }));
      setMessage(
        provider === "nim"
          ? "NVIDIA NIM key saved to the Keychain."
          : "Gemini key saved to the Keychain.",
      );
      await refresh();
    } catch (caught) {
      report(caught, apiKey);
    } finally {
      setBusy(null);
    }
  }

  async function clear(provider: AiProviderId) {
    setBusy(`${provider}-clear`);
    setMessage(null);
    try {
      await clearApiKey(provider);
      setDrafts((current) => ({ ...current, [provider]: "" }));
      setMessage(provider === "nim" ? "NVIDIA NIM key removed." : "Gemini key removed.");
      await refresh();
    } catch (caught) {
      report(caught, drafts[provider]);
    } finally {
      setBusy(null);
    }
  }

  async function test(provider: AiProviderId) {
    setBusy(`${provider}-test`);
    setMessage(null);
    try {
      const result =
        provider === "nim" ? await testNimConnection() : await testGeminiConnection();
      setMessage(
        provider === "nim"
          ? `NVIDIA NIM connection succeeded (${result.model}).`
          : `Gemini connection succeeded (${result.model}).`,
      );
    } catch (caught) {
      report(caught, drafts[provider]);
    } finally {
      setBusy(null);
    }
  }

  return (
    <div className="space-y-6">
      <SectionHeader
        title="AI Provider"
        description="NVIDIA NIM is primary. Gemini is the backup. Keys are not stored in the app."
      />
      {message ? (
        <p role="status" className="text-foreground-secondary text-sm">
          {message}
        </p>
      ) : null}
      {FIELDS.map((field) => {
        const slot = status?.[field.provider];
        const configured = slot?.configured ?? false;
        const draft = drafts[field.provider];
        const canSave =
          draft.length >= KEY_MIN && draft.length <= KEY_MAX && busy === null;
        return (
          <Card key={field.provider}>
            <CardHeader>
              <div className="flex flex-wrap items-center justify-between gap-2">
                <CardTitle>{field.title}</CardTitle>
                <Badge variant={configured ? "success" : "secondary"}>
                  {status
                    ? statusLabel(configured, slot?.keySuffix ?? null)
                    : "Checking Keychain"}
                </Badge>
              </div>
              <CardDescription>{field.description}</CardDescription>
            </CardHeader>
            <CardContent className="space-y-3">
              <div className="space-y-1.5">
                <Label htmlFor={`${field.provider}-api-key`}>{field.title} API key</Label>
                <Input
                  id={`${field.provider}-api-key`}
                  type="password"
                  autoComplete="off"
                  spellCheck={false}
                  value={draft}
                  onChange={(event) => {
                    const value = event.target.value;
                    setDrafts((current) => ({ ...current, [field.provider]: value }));
                  }}
                  placeholder="Paste a key to save it in the Keychain"
                />
              </div>
              <div className="flex flex-wrap gap-2">
                <Button
                  type="button"
                  disabled={!canSave}
                  onClick={() => void save(field.provider)}
                >
                  Save {field.title} key
                </Button>
                <Button
                  type="button"
                  variant="outline"
                  disabled={busy !== null || !configured}
                  onClick={() => void test(field.provider)}
                >
                  Test {field.title} connection
                </Button>
                <Button
                  type="button"
                  variant="outline"
                  disabled={busy !== null || !configured}
                  onClick={() => void clear(field.provider)}
                >
                  Remove {field.title} key
                </Button>
              </div>
            </CardContent>
          </Card>
        );
      })}
    </div>
  );
}
