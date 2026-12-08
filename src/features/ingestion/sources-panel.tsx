import {
  AlertCircle,
  Camera,
  ChevronDown,
  ChevronRight,
  ClipboardPaste,
  FileSpreadsheet,
  FileText,
  FolderOpen,
  Image as ImageIcon,
  KeyRound,
  Layers,
  NotebookPen,
  Sparkles,
  Trash2,
  Upload,
} from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge, type BadgeProps } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuShortcut,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Spinner } from "@/components/ui/spinner";
import type { SourcePreview } from "@/contracts/assist";
import { LIMITS, type ExtractStatus, type Source, type SourceKind } from "@/domain";
import { cn } from "@/lib/utils";
import { api, isTauri } from "@/services/api";
import { useAiStore } from "@/stores/ai-store";
import { useUiStore } from "@/stores/ui-store";
import { useWorkspaceStore } from "@/stores/workspace-store";
import { isApiKeyError } from "./file-bytes";

export type SourcesPanelProps = {
  /** Trigger macOS region (`⌘⇧2`) or window (`⌘⌥2`) capture. Falls back to `useWorkspaceStore`. */
  onCapture?: (mode: "region" | "window") => void | Promise<void>;
  /** Open native macOS file picker (`⌘O`). Falls back to `useWorkspaceStore`. */
  onImportFiles?: () => void | Promise<void>;
  /** Open Quick Note composer (`⌘⇧N`). Falls back to `useUiStore`. */
  onOpenQuickNote?: () => void;
  className?: string;
};

const KIND_LABELS: Record<SourceKind, string> = {
  note: "Note",
  image: "Image",
  pdf: "PDF",
  docx: "Docx",
  transcript: "Transcript",
};

const STATUS_BADGE: Record<ExtractStatus, { label: string; variant: BadgeProps["variant"] }> = {
  ready: { label: "Ready", variant: "success" },
  pending: { label: "Pending", variant: "warning" },
  failed: { label: "Failed", variant: "destructive" },
};

function KindIcon({ kind, className }: { kind: SourceKind; className?: string }) {
  switch (kind) {
    case "image":
      return <ImageIcon className={className} aria-hidden />;
    case "pdf":
      return <FileText className={className} aria-hidden />;
    case "docx":
      return <FileSpreadsheet className={className} aria-hidden />;
    case "note":
    case "transcript":
      return <NotebookPen className={className} aria-hidden />;
  }
}

export function SourcesPanel({
  onCapture,
  onImportFiles,
  onOpenQuickNote,
  className,
}: SourcesPanelProps) {
  const sources = useWorkspaceStore((s) => s.sources);
  const activeProjectId = useWorkspaceStore(
    (s) => s.activeProject?.id ?? s.activeGraph.projectId,
  );
  const workspaceError = useWorkspaceStore((s) => s.error);
  const clearWorkspaceError = useWorkspaceStore((s) => s.clearError);
  const removeSource = useWorkspaceStore((s) => s.removeSource);

  const aiBusyLabel = useAiStore((s) => s.busyLabel);
  const aiError = useAiStore((s) => s.error);
  const clearAiError = useAiStore((s) => s.clearError);

  const setQuickNoteOpen = useUiStore((s) => s.setQuickNoteOpen);
  const setPermissionHelpOpen = useUiStore((s) => s.setPermissionHelpOpen);
  const setSettingsOpen = useUiStore((s) => s.setSettingsOpen);

  const [selectedMap, setSelectedMap] = useState<Record<string, boolean>>({});
  const [synthesisFocus, setSynthesisFocus] = useState("");
  const [capturing, setCapturing] = useState(false);

  const readySources = useMemo(
    () => sources.filter((source) => source.extractStatus === "ready"),
    [sources],
  );

  const selectedIds = useMemo(() => {
    const readyIdSet = new Set(readySources.map((s) => s.id));
    return Object.keys(selectedMap)
      .filter((id) => selectedMap[id] && readyIdSet.has(id))
      .slice(0, LIMITS.maxSourcesPerAnalyze);
  }, [selectedMap, readySources]);

  const isAiBusy = aiBusyLabel !== null;
  const activeError = aiError ?? workspaceError;

  async function handleCapture(mode: "region" | "window") {
    if (capturing) {
      return;
    }
    setCapturing(true);
    try {
      if (onCapture) {
        await onCapture(mode);
        return;
      }
      const res = await useWorkspaceStore.getState().captureScreenshotSource(mode);
      if (res.unauthorized) {
        setPermissionHelpOpen(true);
      }
    } finally {
      setCapturing(false);
    }
  }

  async function handleImportFiles() {
    if (onImportFiles) {
      await onImportFiles();
      return;
    }
    await useWorkspaceStore.getState().pickAndImportFiles();
  }

  function handleOpenNote() {
    if (onOpenQuickNote) {
      onOpenQuickNote();
      return;
    }
    setQuickNoteOpen(true);
  }

  function toggleSelected(sourceId: string, checked: boolean) {
    setSelectedMap((prev) => {
      const next = { ...prev };
      if (!checked) {
        delete next[sourceId];
        return next;
      }
      const currentCount = Object.values(next).filter(Boolean).length;
      if (currentCount >= LIMITS.maxSourcesPerAnalyze) {
        return prev;
      }
      next[sourceId] = true;
      return next;
    });
  }

  function selectAllReady() {
    const next: Record<string, boolean> = {};
    for (const source of readySources.slice(0, LIMITS.maxSourcesPerAnalyze)) {
      next[source.id] = true;
    }
    setSelectedMap(next);
  }

  function clearSelection() {
    setSelectedMap({});
  }

  async function handleGenerateSingle(sourceId: string) {
    if (isAiBusy) {
      return;
    }
    clearAiError();
    await useAiStore.getState().generateGraph({
      projectId: activeProjectId,
      sourceIds: [sourceId],
      text: null,
      focus: null,
    });
  }

  async function handleSynthesizeSelected() {
    if (selectedIds.length === 0 || isAiBusy) {
      return;
    }
    clearAiError();
    const trimmedFocus = synthesisFocus.trim();
    const outcome = await useAiStore.getState().generateGraph({
      projectId: activeProjectId,
      sourceIds: selectedIds,
      text: null,
      focus: trimmedFocus.length > 0 ? trimmedFocus : null,
    });
    if (outcome) {
      setSynthesisFocus("");
    }
  }

  async function handleDeleteSource(sourceId: string) {
    await removeSource(sourceId);
    setSelectedMap((prev) => {
      if (!prev[sourceId]) {
        return prev;
      }
      const next = { ...prev };
      delete next[sourceId];
      return next;
    });
  }

  return (
    <section
      aria-label="Project Sources"
      className={cn("flex h-full min-h-0 flex-col bg-surface", className)}
    >
      {/* Header Toolbar */}
      <div className="border-border flex flex-col gap-2.5 border-b p-3">
        <div className="flex items-center justify-between gap-2">
          <div className="flex items-center gap-1.5">
            <h3 className="text-sm font-semibold">Sources</h3>
            <Badge variant="secondary" className="tabular-nums">
              {sources.length}
            </Badge>
          </div>
          {readySources.length > 1 ? (
            <button
              type="button"
              className="text-meta hover:text-foreground underline-offset-2 hover:underline"
              onClick={selectedIds.length === readySources.length ? clearSelection : selectAllReady}
            >
              {selectedIds.length === readySources.length ? "Clear selection" : "Select all"}
            </button>
          ) : null}
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          <div className="inline-flex items-center">
            <Button
              type="button"
              size="sm"
              variant="outline"
              className="rounded-r-none border-r-0 px-2.5"
              disabled={capturing}
              title="Capture Region Screenshot (⌘⇧2)"
              onClick={() => void handleCapture("region")}
            >
              <Camera />
              Screenshot
            </Button>
            <DropdownMenu>
              <DropdownMenuTrigger asChild>
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  className="rounded-l-none px-1.5"
                  aria-label="More screenshot capture modes"
                  disabled={capturing}
                >
                  <ChevronDown className="size-3.5" />
                </Button>
              </DropdownMenuTrigger>
              <DropdownMenuContent align="start">
                <DropdownMenuItem onSelect={() => void handleCapture("region")}>
                  Capture Region
                  <DropdownMenuShortcut>⌘⇧2</DropdownMenuShortcut>
                </DropdownMenuItem>
                <DropdownMenuItem onSelect={() => void handleCapture("window")}>
                  Capture Window
                  <DropdownMenuShortcut>⌘⌥2</DropdownMenuShortcut>
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
          </div>

          <Button
            type="button"
            size="sm"
            variant="outline"
            className="px-2.5"
            title="Import PDF, Image, or Markdown (⌘O)"
            onClick={() => void handleImportFiles()}
          >
            <FolderOpen />
            Import…
          </Button>

          <Button
            type="button"
            size="sm"
            variant="outline"
            className="px-2.5"
            title="New Quick Note (⌘⇧N)"
            onClick={handleOpenNote}
          >
            <NotebookPen />
            Note
          </Button>
        </div>
      </div>

      {/* Status & Error Banners */}
      {isAiBusy ? (
        <div
          role="status"
          className="border-border bg-surface-secondary flex items-center gap-2 border-b px-3 py-2 text-xs"
        >
          <Spinner label={aiBusyLabel ?? "Analyzing"} />
          <span className="text-foreground-secondary truncate">{aiBusyLabel}</span>
        </div>
      ) : null}

      {activeError ? (
        <div className="border-border border-b p-3">
          <Alert variant="destructive" className="py-2.5">
            <AlertCircle className="size-4" />
            <AlertTitle className="text-xs font-semibold">Action failed</AlertTitle>
            <AlertDescription className="mt-1 flex flex-col gap-2 text-xs">
              <span>{activeError}</span>
              <div className="flex flex-wrap items-center gap-2">
                {isApiKeyError(activeError) ? (
                  <Button
                    type="button"
                    size="sm"
                    variant="outline"
                    onClick={() => setSettingsOpen(true)}
                  >
                    <KeyRound />
                    Configure API Key…
                  </Button>
                ) : null}
                <Button
                  type="button"
                  size="sm"
                  variant="ghost"
                  onClick={() => {
                    clearAiError();
                    clearWorkspaceError();
                  }}
                >
                  Dismiss
                </Button>
              </div>
            </AlertDescription>
          </Alert>
        </div>
      ) : null}

      {/* Main Content */}
      <ScrollArea className="min-h-0 flex-1">
        {sources.length === 0 ? (
          <SourcesEmptyGuidance
            onCapture={handleCapture}
            onImportFiles={handleImportFiles}
            onOpenNote={handleOpenNote}
          />
        ) : (
          <ul aria-label="Imported sources" className="flex flex-col gap-2.5 p-3">
            {sources.map((source) => (
              <SourceCard
                key={source.id}
                source={source}
                checked={Boolean(selectedMap[source.id])}
                aiBusy={isAiBusy}
                onCheckedChange={(checked) => toggleSelected(source.id, checked)}
                onGenerate={() => void handleGenerateSingle(source.id)}
                onDelete={() => void handleDeleteSource(source.id)}
              />
            ))}
          </ul>
        )}
      </ScrollArea>

      {/* Sticky Multi-Source Synthesis Action Bar (Journey E) */}
      {selectedIds.length > 0 ? (
        <div className="border-border bg-surface-elevated flex flex-col gap-2 border-t p-3 shadow-sm">
          <div className="flex items-center justify-between text-xs">
            <span className="text-foreground font-medium">
              <Layers className="mr-1 inline size-3.5" aria-hidden />
              {selectedIds.length} {selectedIds.length === 1 ? "source" : "sources"} selected
            </span>
            <button
              type="button"
              className="text-meta hover:text-foreground"
              onClick={clearSelection}
            >
              Clear
            </button>
          </div>
          <Input
            aria-label="Focus prompt for multi-source synthesis"
            placeholder="Optional focus (e.g. connect shared concepts)…"
            maxLength={LIMITS.focusMax}
            value={synthesisFocus}
            disabled={isAiBusy}
            className="h-8 text-xs"
            onChange={(e) => setSynthesisFocus(e.target.value)}
          />
          <Button
            type="button"
            size="sm"
            disabled={isAiBusy}
            onClick={() => void handleSynthesizeSelected()}
          >
            <Sparkles />
            Synthesize Selected ({selectedIds.length}) into Graph
          </Button>
        </div>
      ) : null}
    </section>
  );
}

function SourcesEmptyGuidance({
  onCapture,
  onImportFiles,
  onOpenNote,
}: {
  onCapture: (mode: "region" | "window") => Promise<void>;
  onImportFiles: () => Promise<void>;
  onOpenNote: () => void;
}) {
  return (
    <div className="flex flex-col gap-3 p-4">
      <div className="border-border bg-surface-secondary/70 rounded-lg border border-dashed p-4 text-center">
        <h4 className="text-sm font-semibold">Feed your Knowledge Space</h4>
        <p className="text-small mt-1">
          Bring in lecture screenshots, PDFs, or rough notes and turn them into structured
          visual concepts.
        </p>
      </div>

      <div className="grid gap-2">
        <button
          type="button"
          onClick={() => void onCapture("region")}
          className="border-border bg-surface hover:bg-muted/60 flex items-start gap-2.5 rounded-md border p-2.5 text-left transition-colors"
        >
          <Camera className="text-primary mt-0.5 size-4 shrink-0" aria-hidden />
          <div className="min-w-0 flex-1">
            <div className="flex items-center justify-between gap-2">
              <span className="text-xs font-medium">Capture Screenshot</span>
              <kbd className="text-meta bg-surface-secondary rounded border px-1.5 py-0.5">
                ⌘⇧2
              </kbd>
            </div>
            <p className="text-meta mt-0.5">
              Snap any slide, diagram, or article region on your Mac (or window with ⌘⌥2).
            </p>
          </div>
        </button>

        <div className="border-border bg-surface flex items-start gap-2.5 rounded-md border p-2.5 text-left">
          <ClipboardPaste className="text-primary mt-0.5 size-4 shrink-0" aria-hidden />
          <div className="min-w-0 flex-1">
            <div className="flex items-center justify-between gap-2">
              <span className="text-xs font-medium">Paste Anywhere</span>
              <kbd className="text-meta bg-surface-secondary rounded border px-1.5 py-0.5">
                ⌘V
              </kbd>
            </div>
            <p className="text-meta mt-0.5">
              Paste a clipboard screenshot (⌘⌃⇧4) or copied paragraphs directly onto the canvas.
            </p>
          </div>
        </div>

        <div className="border-border bg-surface flex items-start gap-2.5 rounded-md border p-2.5 text-left">
          <Upload className="text-primary mt-0.5 size-4 shrink-0" aria-hidden />
          <div className="min-w-0 flex-1">
            <span className="text-xs font-medium">Drop PDF, Images, or Markdown</span>
            <p className="text-meta mt-0.5">
              Drag files from Finder or Desktop anywhere onto the WeivGraph window.
            </p>
          </div>
        </div>

        <div className="grid grid-cols-2 gap-2">
          <button
            type="button"
            onClick={() => void onImportFiles()}
            className="border-border bg-surface hover:bg-muted/60 flex flex-col gap-1 rounded-md border p-2.5 text-left transition-colors"
          >
            <div className="flex items-center justify-between">
              <FolderOpen className="text-primary size-4" aria-hidden />
              <kbd className="text-meta bg-surface-secondary rounded border px-1 py-0.5">⌘O</kbd>
            </div>
            <span className="text-xs font-medium">Import Files…</span>
          </button>

          <button
            type="button"
            onClick={onOpenNote}
            className="border-border bg-surface hover:bg-muted/60 flex flex-col gap-1 rounded-md border p-2.5 text-left transition-colors"
          >
            <div className="flex items-center justify-between">
              <NotebookPen className="text-primary size-4" aria-hidden />
              <kbd className="text-meta bg-surface-secondary rounded border px-1 py-0.5">⌘⇧N</kbd>
            </div>
            <span className="text-xs font-medium">Quick Note</span>
          </button>
        </div>
      </div>
    </div>
  );
}

function SourceCard({
  source,
  checked,
  aiBusy,
  onCheckedChange,
  onGenerate,
  onDelete,
}: {
  source: Source;
  checked: boolean;
  aiBusy: boolean;
  onCheckedChange: (checked: boolean) => void;
  onGenerate: () => void;
  onDelete: () => void;
}) {
  const [preview, setPreview] = useState<SourcePreview | null>(null);
  const [snippetExpanded, setSnippetExpanded] = useState(false);

  const isReady = source.extractStatus === "ready";
  const statusInfo = STATUS_BADGE[source.extractStatus];

  useEffect(() => {
    let cancelled = false;
    if (!isReady || !isTauri()) {
      setPreview(null);
      return;
    }
    void api
      .previewSource(source.id)
      .then((res) => {
        if (!cancelled) {
          setPreview(res);
        }
      })
      .catch(() => {
        // Non-fatal preview error; card metadata and actions remain usable.
      });
    return () => {
      cancelled = true;
    };
  }, [source.id, source.updatedAt, isReady]);

  const snippetText = preview?.text?.trim() ?? "";

  return (
    <li
      className={cn(
        "border-border bg-surface-secondary/50 flex flex-col gap-2 rounded-lg border p-2.5 transition-colors",
        checked && "border-primary/60 bg-accent/40",
      )}
    >
      <div className="flex items-start gap-2">
        {isReady ? (
          <Checkbox
            aria-label={`Select ${source.title}`}
            checked={checked}
            onCheckedChange={(next) => onCheckedChange(next === true)}
            className="mt-0.5"
          />
        ) : (
          <span className="mt-0.5 size-4 shrink-0" aria-hidden />
        )}

        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-1.5">
            <KindIcon kind={source.kind} className="text-muted-foreground size-3.5 shrink-0" />
            <span className="text-foreground truncate text-xs font-medium" title={source.title}>
              {source.title}
            </span>
          </div>

          <div className="mt-1 flex flex-wrap items-center gap-1">
            <Badge variant="outline" className="px-1.5 py-0 text-[10px]">
              {KIND_LABELS[source.kind]}
            </Badge>
            <Badge variant={statusInfo.variant} className="px-1.5 py-0 text-[10px]">
              {statusInfo.label}
            </Badge>
            {preview?.pageCount != null && preview.pageCount > 0 ? (
              <Badge variant="secondary" className="px-1.5 py-0 text-[10px] tabular-nums">
                {preview.pageCount} {preview.pageCount === 1 ? "page" : "pages"}
              </Badge>
            ) : null}
          </div>
        </div>
      </div>

      {source.extractStatus === "failed" && source.extractError ? (
        <p className="border-destructive/30 bg-destructive/10 text-destructive rounded border px-2 py-1 text-xs">
          {source.extractError}
        </p>
      ) : null}

      {preview?.imageDataUrl ? (
        <div className="border-border bg-surface overflow-hidden rounded-md border">
          <img
            src={preview.imageDataUrl}
            alt={`Preview of ${source.title}`}
            loading="lazy"
            className="max-h-32 w-full object-cover"
          />
        </div>
      ) : null}

      {snippetText.length > 0 ? (
        <div className="border-border bg-surface rounded-md border px-2 py-1.5">
          <button
            type="button"
            onClick={() => setSnippetExpanded((v) => !v)}
            className="text-meta hover:text-foreground flex w-full items-center gap-1 text-left font-medium"
          >
            {snippetExpanded ? (
              <ChevronDown className="size-3 shrink-0" />
            ) : (
              <ChevronRight className="size-3 shrink-0" />
            )}
            <span>Preview excerpt</span>
          </button>
          <p
            className={cn(
              "text-foreground-secondary mt-1 text-xs leading-relaxed whitespace-pre-wrap",
              !snippetExpanded && "line-clamp-2",
            )}
          >
            {snippetText}
          </p>
        </div>
      ) : null}

      <div className="flex items-center justify-between gap-1.5 pt-0.5">
        <Button
          type="button"
          size="sm"
          variant="secondary"
          className="h-7 flex-1 px-2 text-xs"
          disabled={!isReady || aiBusy}
          onClick={onGenerate}
        >
          <Sparkles className="size-3.5" />
          Generate Graph
        </Button>
        <Button
          type="button"
          size="sm"
          variant="ghost"
          className="text-muted-foreground hover:text-destructive h-7 px-2"
          aria-label={`Delete ${source.title}`}
          onClick={onDelete}
        >
          <Trash2 className="size-3.5" />
        </Button>
      </div>
    </li>
  );
}
