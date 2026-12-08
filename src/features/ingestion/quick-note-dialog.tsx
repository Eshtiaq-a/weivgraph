import { AlertCircle, BookmarkPlus, KeyRound, Sparkles } from "lucide-react";
import { useEffect, useState, type FormEvent } from "react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Spinner } from "@/components/ui/spinner";
import { Textarea } from "@/components/ui/textarea";
import { LIMITS } from "@/domain";
import { isTauri } from "@/services/api";
import { useAiStore } from "@/stores/ai-store";
import { useUiStore } from "@/stores/ui-store";
import { useWorkspaceStore } from "@/stores/workspace-store";
import { deriveNoteTitle, isApiKeyError } from "./file-bytes";
import { consumeQueuedPasteText, subscribeQueuedPasteText } from "./paste-buffer";

export type QuickNoteDialogProps = {
  /** Optional text prefilled into the note composer (e.g. from global `⌘V` paste). */
  initialText?: string;
  /** Optional callback fired when dialog closes or consumes `initialText`. */
  onInitialTextConsumed?: () => void;
};

export function QuickNoteDialog({
  initialText,
  onInitialTextConsumed,
}: QuickNoteDialogProps) {
  const open = useUiStore((s) => s.quickNoteOpen);
  const setQuickNoteOpen = useUiStore((s) => s.setQuickNoteOpen);
  const openInspectorTab = useUiStore((s) => s.openInspectorTab);
  const setSettingsOpen = useUiStore((s) => s.setSettingsOpen);

  const activeProjectId = useWorkspaceStore(
    (s) => s.activeProject?.id ?? s.activeGraph.projectId,
  );
  const aiBusyLabel = useAiStore((s) => s.busyLabel);
  const aiError = useAiStore((s) => s.error);
  const clearAiError = useAiStore((s) => s.clearError);

  const [title, setTitle] = useState("");
  const [text, setText] = useState("");
  const [focus, setFocus] = useState("");
  const [saveProvenance, setSaveProvenance] = useState(true);
  const [savedSourceId, setSavedSourceId] = useState<string | null>(null);
  const [submittingAction, setSubmittingAction] = useState<"save" | "generate" | null>(null);
  const [localError, setLocalError] = useState<string | null>(null);

  useEffect(() => {
    if (!open) {
      return;
    }
    setLocalError(null);
    clearAiError();
    const buffered = consumeQueuedPasteText();
    if (initialText && initialText.length > 0) {
      setText(initialText.slice(0, LIMITS.maxExtractCharsPerSource));
      setSavedSourceId(null);
    } else if (buffered && buffered.length > 0) {
      setText(buffered.slice(0, LIMITS.maxExtractCharsPerSource));
      setSavedSourceId(null);
    }
  }, [open, initialText, clearAiError]);

  useEffect(() => {
    return subscribeQueuedPasteText(() => {
      if (!useUiStore.getState().quickNoteOpen) {
        return;
      }
      const buffered = consumeQueuedPasteText();
      if (buffered && buffered.length > 0) {
        setText(buffered.slice(0, LIMITS.maxExtractCharsPerSource));
        setSavedSourceId(null);
      }
    });
  }, []);

  const isBusy = submittingAction !== null || aiBusyLabel !== null;
  const trimmedText = text.trim();
  const canSubmit = trimmedText.length > 0 && !isBusy;
  const displayError = localError ?? (open ? aiError : null);
  const showKeyButton = isApiKeyError(displayError);

  function resetForm() {
    setTitle("");
    setText("");
    setFocus("");
    setSavedSourceId(null);
    setLocalError(null);
  }

  function handleOpenChange(nextOpen: boolean) {
    if (!nextOpen && isBusy) {
      return;
    }
    setQuickNoteOpen(nextOpen);
    if (!nextOpen) {
      setLocalError(null);
      clearAiError();
      onInitialTextConsumed?.();
    }
  }

  async function handleSaveOnly() {
    if (!canSubmit) {
      return;
    }
    setLocalError(null);
    clearAiError();
    if (!isTauri()) {
      setLocalError("Saving sources requires the native macOS backend (`pnpm tauri dev`).");
      return;
    }
    setSubmittingAction("save");
    try {
      const derived = deriveNoteTitle(title, trimmedText);
      const workspace = useWorkspaceStore.getState();
      workspace.clearError();
      const result = await workspace.createNoteSource(derived, trimmedText);
      if (!result) {
        setLocalError(useWorkspaceStore.getState().error ?? "Could not save note source.");
        return;
      }
      if (result.source.extractStatus === "failed") {
        setLocalError(result.error?.message ?? result.source.extractError ?? "Note extraction failed.");
        return;
      }
      resetForm();
      onInitialTextConsumed?.();
      setQuickNoteOpen(false);
      openInspectorTab("sources");
    } finally {
      setSubmittingAction(null);
    }
  }

  async function handleGenerate(event?: FormEvent) {
    event?.preventDefault();
    if (!canSubmit) {
      return;
    }
    setLocalError(null);
    clearAiError();
    setSubmittingAction("generate");

    try {
      let sourceIdToAnalyze: string | null = savedSourceId;

      if (!sourceIdToAnalyze && saveProvenance && isTauri()) {
        const derived = deriveNoteTitle(title, trimmedText);
        const result = await useWorkspaceStore.getState().createNoteSource(derived, trimmedText);
        if (result && result.source.extractStatus === "ready") {
          sourceIdToAnalyze = result.source.id;
          setSavedSourceId(result.source.id);
        }
      }

      const trimmedFocus = focus.trim();
      const outcome = await useAiStore.getState().generateGraph(
        sourceIdToAnalyze
          ? {
              projectId: activeProjectId,
              sourceIds: [sourceIdToAnalyze],
              text: null,
              focus: trimmedFocus.length > 0 ? trimmedFocus : null,
            }
          : {
              projectId: activeProjectId,
              sourceIds: [],
              text: trimmedText,
              focus: trimmedFocus.length > 0 ? trimmedFocus : null,
            },
      );

      if (outcome) {
        resetForm();
        onInitialTextConsumed?.();
        setQuickNoteOpen(false);
      }
    } finally {
      setSubmittingAction(null);
    }
  }

  return (
    <Dialog open={open} onOpenChange={handleOpenChange}>
      <DialogContent className="max-w-xl">
        <DialogHeader>
          <DialogTitle>Quick Note &amp; Knowledge Capture</DialogTitle>
          <DialogDescription>
            Jot down what you understood from a lecture or video, paste transcripts, or unload
            scattered thoughts — save as a source or synthesize straight into a graph.
          </DialogDescription>
        </DialogHeader>

        <form className="grid gap-4" onSubmit={(e) => void handleGenerate(e)}>
          <div className="grid gap-1.5">
            <div className="flex items-center justify-between">
              <Label htmlFor="quick-note-title">Title (optional)</Label>
              <span className="text-meta">
                {title.length}/{LIMITS.noteTitleMax}
              </span>
            </div>
            <Input
              id="quick-note-title"
              placeholder="Auto-derived from first line or timestamp"
              maxLength={LIMITS.noteTitleMax}
              value={title}
              disabled={isBusy}
              onChange={(e) => {
                setTitle(e.target.value);
                setSavedSourceId(null);
              }}
            />
          </div>

          <div className="grid gap-1.5">
            <div className="flex items-center justify-between">
              <Label htmlFor="quick-note-body">Notes, transcript, or thoughts</Label>
              <span className="text-meta tabular-nums">
                {text.length.toLocaleString()} / {LIMITS.maxExtractCharsPerSource.toLocaleString()}
              </span>
            </div>
            <Textarea
              id="quick-note-body"
              className="min-h-44 resize-y leading-relaxed"
              placeholder="Paste video notes, key takeaways, definitions, or raw ideas here…"
              maxLength={LIMITS.maxExtractCharsPerSource}
              value={text}
              disabled={isBusy}
              autoFocus
              onChange={(e) => {
                setText(e.target.value);
                setSavedSourceId(null);
              }}
            />
          </div>

          <div className="grid gap-1.5">
            <div className="flex items-center justify-between">
              <Label htmlFor="quick-note-focus">Focus / Goal for AI (optional)</Label>
              <span className="text-meta">
                {focus.length}/{LIMITS.focusMax}
              </span>
            </div>
            <Input
              id="quick-note-focus"
              placeholder="e.g., Focus on causal relationships, key actors, and hierarchy"
              maxLength={LIMITS.focusMax}
              value={focus}
              disabled={isBusy}
              onChange={(e) => setFocus(e.target.value)}
            />
          </div>

          <div className="flex items-center gap-2">
            <Checkbox
              id="quick-note-save-provenance"
              checked={saveProvenance}
              disabled={isBusy}
              onCheckedChange={(checked) => setSaveProvenance(checked === true)}
            />
            <Label
              htmlFor="quick-note-save-provenance"
              className="text-small cursor-pointer font-normal"
            >
              Keep note in Sources so generated concepts preserve source provenance
            </Label>
          </div>

          {isBusy ? (
            <div
              role="status"
              className="border-border bg-surface-secondary flex items-center gap-2.5 rounded-md border px-3 py-2 text-sm"
            >
              <Spinner label={aiBusyLabel ?? "Working"} />
              <span className="text-foreground-secondary">
                {submittingAction === "save"
                  ? "Saving note to project sources…"
                  : (aiBusyLabel ?? "Generating knowledge graph proposal…")}
              </span>
            </div>
          ) : null}

          {displayError ? (
            <Alert variant="destructive">
              <AlertCircle className="size-4" />
              <AlertTitle>Unable to complete action</AlertTitle>
              <AlertDescription className="mt-1 flex flex-col gap-2.5">
                <span>{displayError}</span>
                {showKeyButton ? (
                  <div>
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      onClick={() => setSettingsOpen(true)}
                    >
                      <KeyRound />
                      Configure API Key…
                    </Button>
                  </div>
                ) : null}
              </AlertDescription>
            </Alert>
          ) : null}

          <DialogFooter className="gap-2 sm:justify-between">
            <Button
              type="button"
              variant="ghost"
              disabled={isBusy}
              onClick={() => handleOpenChange(false)}
            >
              Cancel
            </Button>
            <div className="flex flex-col-reverse gap-2 sm:flex-row">
              <Button
                type="button"
                variant="outline"
                disabled={!canSubmit}
                onClick={() => void handleSaveOnly()}
              >
                <BookmarkPlus />
                Save as Source Only
              </Button>
              <Button type="submit" disabled={!canSubmit}>
                <Sparkles />
                Generate Knowledge Graph
              </Button>
            </div>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
