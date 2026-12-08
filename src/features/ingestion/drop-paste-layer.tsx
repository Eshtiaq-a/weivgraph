import { getCurrentWebview } from "@tauri-apps/api/webview";
import { FileUp, Sparkles, X } from "lucide-react";
import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type DragEvent,
  type ReactNode,
} from "react";
import { Button } from "@/components/ui/button";
import { Spinner } from "@/components/ui/spinner";
import type { IngestionResult } from "@/contracts/ingestion";
import { LIMITS } from "@/domain";
import { cn } from "@/lib/utils";
import { errorMessage, isTauri } from "@/services/api";
import { useAiStore } from "@/stores/ai-store";
import { useUiStore } from "@/stores/ui-store";
import { useWorkspaceStore } from "@/stores/workspace-store";
import {
  blobToBase64,
  isEditableTarget,
  isImportableFileName,
  pastedScreenshotFileName,
} from "./file-bytes";
import { setQueuedPasteText } from "./paste-buffer";

const MIN_PASTE_TEXT_CHARS = 20;
const NATIVE_DROP_DEDUP_MS = 400;

export type DropPasteLayerProps = {
  children?: ReactNode;
  /** Invoked when plain text (`>= 20` chars) is pasted outside a text input. */
  onPasteText?: (text: string) => void;
  className?: string;
};

type RecentImportBanner = {
  sourceIds: string[];
  label: string;
};

function hasFileTransfer(event: DragEvent<HTMLElement>): boolean {
  const types = event.dataTransfer?.types;
  if (!types) {
    return false;
  }
  return Array.from(types).includes("Files");
}

export function DropPasteLayer({
  children,
  onPasteText,
  className,
}: DropPasteLayerProps) {
  const [isDragging, setIsDragging] = useState(false);
  const [importingLabel, setImportingLabel] = useState<string | null>(null);
  const [bannerError, setBannerError] = useState<string | null>(null);
  const [recentBanner, setRecentBanner] = useState<RecentImportBanner | null>(null);

  const aiBusyLabel = useAiStore((s) => s.busyLabel);
  const activeProjectId = useWorkspaceStore(
    (s) => s.activeProject?.id ?? s.activeGraph.projectId,
  );

  const dragDepthRef = useRef(0);
  const lastNativeDropAtRef = useRef(0);

  useEffect(() => {
    setRecentBanner(null);
    setBannerError(null);
  }, [activeProjectId]);

  const announceImportedResults = useCallback((results: IngestionResult[]) => {
    const ready = results.filter((r) => r.source.extractStatus === "ready");
    const failed = results.find((r) => r.source.extractStatus === "failed");

    if (ready.length > 0) {
      useUiStore.getState().openInspectorTab("sources");
      const firstTitle = ready[0]?.source.title ?? "source";
      const label =
        ready.length === 1
          ? `Imported “${firstTitle}”`
          : `Imported ${ready.length} sources`;
      setRecentBanner({
        sourceIds: ready.map((r) => r.source.id).slice(0, LIMITS.maxSourcesPerAnalyze),
        label,
      });
      setBannerError(null);
    } else if (failed) {
      setBannerError(
        failed.error?.message ?? failed.source.extractError ?? "Failed to import file.",
      );
    }
  }, []);

  const importNativePaths = useCallback(
    async (rawPaths: string[]) => {
      const validPaths = rawPaths
        .filter((p) => p.trim().length > 0 && isImportableFileName(p))
        .slice(0, LIMITS.maxImportFiles);

      if (validPaths.length === 0) {
        setBannerError(
          "Unsupported file format. Drop PDF, PNG, JPG, WebP, Markdown, or TXT files.",
        );
        return;
      }

      setBannerError(null);
      setImportingLabel(
        validPaths.length === 1 ? "Importing dropped file…" : `Importing ${validPaths.length} files…`,
      );
      try {
        const results = await useWorkspaceStore.getState().importFilePaths(validPaths);
        announceImportedResults(results);
      } catch (caught) {
        setBannerError(errorMessage(caught));
      } finally {
        setImportingLabel(null);
      }
    },
    [announceImportedResults],
  );

  const importBrowserFiles = useCallback(
    async (files: File[]) => {
      const validFiles = files
        .filter((file) => isImportableFileName(file.name))
        .slice(0, LIMITS.maxImportFiles);

      if (validFiles.length === 0) {
        setBannerError(
          "Unsupported file format. Drop PDF, PNG, JPG, WebP, Markdown, or TXT files.",
        );
        return;
      }

      if (!isTauri()) {
        setBannerError("File import requires the native macOS backend (`pnpm tauri dev`).");
        return;
      }

      setBannerError(null);
      setImportingLabel(
        validFiles.length === 1
          ? `Importing ${validFiles[0]?.name ?? "file"}…`
          : `Importing ${validFiles.length} files…`,
      );
      try {
        const collected: IngestionResult[] = [];
        for (const file of validFiles) {
          const base64 = await blobToBase64(file);
          const result = await useWorkspaceStore
            .getState()
            .importBytesSource(file.name, base64);
          if (result) {
            collected.push(result);
          }
        }
        announceImportedResults(collected);
      } catch (caught) {
        setBannerError(errorMessage(caught));
      } finally {
        setImportingLabel(null);
      }
    },
    [announceImportedResults],
  );

  // Tauri native macOS Webview drag-drop listener
  useEffect(() => {
    if (!isTauri()) {
      return;
    }
    let active = true;
    let unlisten: (() => void) | null = null;

    void getCurrentWebview()
      .onDragDropEvent((event) => {
        if (!active) {
          return;
        }
        const payload = event.payload;
        if (payload.type === "enter" || payload.type === "over") {
          setIsDragging(true);
        } else if (payload.type === "leave") {
          dragDepthRef.current = 0;
          setIsDragging(false);
        } else if (payload.type === "drop") {
          lastNativeDropAtRef.current = Date.now();
          dragDepthRef.current = 0;
          setIsDragging(false);
          if (payload.paths.length > 0) {
            void importNativePaths(payload.paths);
          }
        }
      })
      .then((fn) => {
        if (!active) {
          fn();
        } else {
          unlisten = fn;
        }
      })
      .catch(() => {
        // Ignore if running in a unit test mock without webview internals.
      });

    return () => {
      active = false;
      unlisten?.();
    };
  }, [importNativePaths]);

  // Global macOS Clipboard Paste (`⌘V`) listener
  useEffect(() => {
    function handleWindowPaste(event: ClipboardEvent) {
      if (isEditableTarget(event.target) || isEditableTarget(document.activeElement)) {
        return;
      }
      const clipboard = event.clipboardData;
      if (!clipboard) {
        return;
      }

      // 1. Prefer image/* blobs (e.g. macOS ⌘⌃⇧4 screenshot to clipboard -> ⌘V)
      let imageBlob: Blob | null = null;
      if (clipboard.items) {
        for (const item of Array.from(clipboard.items)) {
          if (item.kind === "file" && item.type.startsWith("image/")) {
            imageBlob = item.getAsFile();
            if (imageBlob) {
              break;
            }
          }
        }
      }
      if (!imageBlob && clipboard.files) {
        for (const file of Array.from(clipboard.files)) {
          if (file.type.startsWith("image/")) {
            imageBlob = file;
            break;
          }
        }
      }

      if (imageBlob) {
        event.preventDefault();
        if (!isTauri()) {
          setBannerError("Clipboard image import requires the native macOS backend.");
          return;
        }
        const blob = imageBlob;
        const fileName = pastedScreenshotFileName(blob.type);
        setBannerError(null);
        setImportingLabel("Importing pasted screenshot…");
        void (async () => {
          try {
            const base64 = await blobToBase64(blob);
            const result = await useWorkspaceStore
              .getState()
              .importBytesSource(fileName, base64);
            if (result) {
              announceImportedResults([result]);
            }
          } catch (caught) {
            setBannerError(errorMessage(caught));
          } finally {
            setImportingLabel(null);
          }
        })();
        return;
      }

      // 2. Plain text (`>= 20` chars) opens QuickNoteDialog prefilled
      const plainText = clipboard.getData("text/plain");
      if (plainText && plainText.trim().length >= MIN_PASTE_TEXT_CHARS) {
        event.preventDefault();
        setQueuedPasteText(plainText);
        if (onPasteText) {
          onPasteText(plainText);
        }
        useUiStore.getState().setQuickNoteOpen(true);
      }
    }

    window.addEventListener("paste", handleWindowPaste);
    return () => {
      window.removeEventListener("paste", handleWindowPaste);
    };
  }, [announceImportedResults, onPasteText]);

  function handleDragEnter(event: DragEvent<HTMLDivElement>) {
    if (!hasFileTransfer(event)) {
      return;
    }
    event.preventDefault();
    dragDepthRef.current += 1;
    setIsDragging(true);
  }

  function handleDragOver(event: DragEvent<HTMLDivElement>) {
    if (!hasFileTransfer(event)) {
      return;
    }
    event.preventDefault();
    event.dataTransfer.dropEffect = "copy";
    if (!isDragging) {
      setIsDragging(true);
    }
  }

  function handleDragLeave(event: DragEvent<HTMLDivElement>) {
    if (!hasFileTransfer(event)) {
      return;
    }
    event.preventDefault();
    dragDepthRef.current = Math.max(0, dragDepthRef.current - 1);
    if (dragDepthRef.current === 0) {
      setIsDragging(false);
    }
  }

  function handleDrop(event: DragEvent<HTMLDivElement>) {
    if (!hasFileTransfer(event)) {
      return;
    }
    event.preventDefault();
    dragDepthRef.current = 0;
    setIsDragging(false);

    if (Date.now() - lastNativeDropAtRef.current < NATIVE_DROP_DEDUP_MS) {
      return;
    }

    const files = Array.from(event.dataTransfer.files);
    if (files.length === 0) {
      return;
    }
    void importBrowserFiles(files);
  }

  async function handleGenerateFromRecent() {
    if (!recentBanner || aiBusyLabel !== null) {
      return;
    }
    const sourceIds = recentBanner.sourceIds;
    setRecentBanner(null);
    await useAiStore.getState().generateGraph({
      projectId: activeProjectId,
      sourceIds,
      text: null,
      focus: null,
    });
  }

  return (
    <div
      onDragEnter={handleDragEnter}
      onDragOver={handleDragOver}
      onDragLeave={handleDragLeave}
      onDrop={handleDrop}
      className={cn("relative flex size-full min-h-0 flex-1 flex-col", className)}
    >
      {children}

      {/* Full-window translucent drop overlay */}
      {isDragging ? (
        <div
          role="region"
          aria-label="Drop files to import"
          className="bg-background/80 pointer-events-none absolute inset-0 z-40 flex items-center justify-center p-6 backdrop-blur-xs"
        >
          <div className="border-primary bg-surface-elevated shadow-elevated flex max-w-md flex-col items-center gap-3 rounded-xl border-2 border-dashed px-8 py-10 text-center">
            <div className="bg-accent text-accent-foreground rounded-full p-3">
              <FileUp className="size-6" aria-hidden />
            </div>
            <div className="space-y-1">
              <p className="text-foreground text-base font-semibold">
                Drop PDF, screenshot, image, or Markdown to import
              </p>
              <p className="text-small">
                Supported formats: PDF, PNG, JPG, WebP, Markdown, TXT
              </p>
            </div>
          </div>
        </div>
      ) : null}

      {/* Floating import progress / error / 1-click Generate Graph toast banner */}
      {importingLabel || recentBanner || bannerError ? (
        <div className="pointer-events-none absolute bottom-4 left-1/2 z-30 flex -translate-x-1/2 flex-col items-center gap-2 px-4">
          {importingLabel ? (
            <div
              role="status"
              className="border-border bg-surface-elevated shadow-elevated pointer-events-auto flex items-center gap-2.5 rounded-full border px-4 py-2 text-xs font-medium"
            >
              <Spinner label={importingLabel} />
              <span>{importingLabel}</span>
            </div>
          ) : null}

          {bannerError ? (
            <div
              role="alert"
              className="border-destructive/40 bg-surface-elevated text-destructive shadow-elevated pointer-events-auto flex items-center gap-3 rounded-lg border px-3.5 py-2 text-xs"
            >
              <span>{bannerError}</span>
              <button
                type="button"
                aria-label="Dismiss import error"
                onClick={() => setBannerError(null)}
                className="text-muted-foreground hover:text-foreground"
              >
                <X className="size-3.5" />
              </button>
            </div>
          ) : null}

          {recentBanner && !importingLabel ? (
            <div
              role="status"
              className="border-border bg-surface-elevated shadow-elevated pointer-events-auto flex items-center gap-3 rounded-full border py-1.5 pr-2 pl-4 text-xs"
            >
              <span className="text-foreground font-medium">{recentBanner.label}</span>
              <Button
                type="button"
                size="sm"
                className="h-7 rounded-full px-3 text-xs"
                disabled={aiBusyLabel !== null}
                onClick={() => void handleGenerateFromRecent()}
              >
                <Sparkles className="size-3.5" />
                Generate Graph from imported{" "}
                {recentBanner.sourceIds.length === 1 ? "source" : "sources"}
              </Button>
              <button
                type="button"
                aria-label="Dismiss imported source prompt"
                onClick={() => setRecentBanner(null)}
                className="text-muted-foreground hover:text-foreground rounded-full p-1"
              >
                <X className="size-3.5" />
              </button>
            </div>
          ) : null}
        </div>
      ) : null}
    </div>
  );
}
