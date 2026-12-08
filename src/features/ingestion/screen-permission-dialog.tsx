import { Camera, ClipboardPaste, ExternalLink, ShieldAlert } from "lucide-react";
import { useState } from "react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { isTauri } from "@/services/api";
import { useUiStore } from "@/stores/ui-store";
import { useWorkspaceStore } from "@/stores/workspace-store";

export type ScreenPermissionDialogProps = {
  /** Optional custom handler when the user clicks "Retry Capture". */
  onRetryCapture?: (mode: "region" | "window") => void | Promise<void>;
};

export function ScreenPermissionDialog({ onRetryCapture }: ScreenPermissionDialogProps) {
  const open = useUiStore((s) => s.permissionHelpOpen);
  const setPermissionHelpOpen = useUiStore((s) => s.setPermissionHelpOpen);
  const openInspectorTab = useUiStore((s) => s.openInspectorTab);
  const [retrying, setRetrying] = useState(false);

  async function handleOpenSystemSettings() {
    if (!isTauri()) {
      return;
    }
    try {
      const { openUrl } = await import("@tauri-apps/plugin-opener");
      await openUrl(
        "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture",
      );
    } catch {
      // Ignore if macOS restricts deep-linking on a given OS build; manual steps remain visible.
    }
  }

  async function handleRetry() {
    setRetrying(true);
    try {
      if (onRetryCapture) {
        setPermissionHelpOpen(false);
        await onRetryCapture("region");
        return;
      }
      const outcome = await useWorkspaceStore.getState().captureScreenshotSource("region");
      if (!outcome.unauthorized) {
        setPermissionHelpOpen(false);
        if (!outcome.cancelled && outcome.result) {
          openInspectorTab("sources");
        }
      }
    } finally {
      setRetrying(false);
    }
  }

  return (
    <Dialog open={open} onOpenChange={setPermissionHelpOpen}>
      <DialogContent className="max-w-lg">
        <DialogHeader>
          <div className="flex items-center gap-2">
            <ShieldAlert className="text-warning size-5 shrink-0" aria-hidden />
            <DialogTitle>Allow Screen Recording on macOS</DialogTitle>
          </div>
          <DialogDescription>
            macOS requires Screen Recording permission before WeivGraph can capture a screen
            region or window directly.
          </DialogDescription>
        </DialogHeader>

        <div className="grid gap-4">
          <ol className="border-border bg-surface-secondary grid gap-2.5 rounded-lg border p-4 text-sm">
            <li className="flex gap-2.5">
              <span className="bg-surface text-foreground flex size-5 shrink-0 items-center justify-center rounded-full border text-xs font-semibold">
                1
              </span>
              <span>
                Open <strong>System Settings → Privacy &amp; Security → Screen Recording</strong>.
              </span>
            </li>
            <li className="flex gap-2.5">
              <span className="bg-surface text-foreground flex size-5 shrink-0 items-center justify-center rounded-full border text-xs font-semibold">
                2
              </span>
              <span>
                Toggle on <strong>WeivGraph</strong> (or your terminal app when running{" "}
                <code className="bg-muted rounded px-1 py-0.5 text-xs">pnpm tauri dev</code>).
              </span>
            </li>
            <li className="flex gap-2.5">
              <span className="bg-surface text-foreground flex size-5 shrink-0 items-center justify-center rounded-full border text-xs font-semibold">
                3
              </span>
              <span>
                Restart WeivGraph if prompted by macOS, or click <strong>Retry Capture</strong>{" "}
                below.
              </span>
            </li>
          </ol>

          <Alert variant="info">
            <ClipboardPaste className="size-4" />
            <AlertTitle>Instant zero-permission alternative</AlertTitle>
            <AlertDescription>
              Press <kbd className="bg-surface rounded border px-1.5 py-0.5 text-xs">⌘⌃⇧4</kbd>{" "}
              anywhere on macOS to copy a screenshot to your clipboard, then press{" "}
              <kbd className="bg-surface rounded border px-1.5 py-0.5 text-xs">⌘V</kbd> inside
              WeivGraph. Clipboard paste works immediately without Screen Recording permission.
            </AlertDescription>
          </Alert>
        </div>

        <DialogFooter className="gap-2 sm:justify-between">
          {isTauri() ? (
            <Button
              type="button"
              variant="outline"
              onClick={() => void handleOpenSystemSettings()}
            >
              <ExternalLink />
              Open System Settings
            </Button>
          ) : (
            <div />
          )}
          <div className="flex flex-col-reverse gap-2 sm:flex-row">
            <Button
              type="button"
              variant="ghost"
              onClick={() => setPermissionHelpOpen(false)}
            >
              Close
            </Button>
            <Button type="button" disabled={retrying} onClick={() => void handleRetry()}>
              <Camera />
              {retrying ? "Retrying…" : "Retry Capture"}
            </Button>
          </div>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
