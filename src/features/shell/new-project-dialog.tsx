import { useEffect, useState, type FormEvent } from "react";
import { Button } from "@/components/ui/button";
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
import { LIMITS } from "@/domain/limits";
import { useUiStore } from "@/stores/ui-store";
import { useWorkspaceStore } from "@/stores/workspace-store";

export function NewProjectDialog() {
  const open = useUiStore((s) => s.newProjectOpen);
  const setOpen = useUiStore((s) => s.setNewProjectOpen);
  const createProject = useWorkspaceStore((s) => s.createProject);
  const workspaceError = useWorkspaceStore((s) => s.error);

  const [name, setName] = useState("");
  const [validationError, setValidationError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  useEffect(() => {
    if (open) {
      setName("");
      setValidationError(null);
      setSubmitting(false);
    }
  }, [open]);

  const trimmed = name.trim();
  const tooLong = trimmed.length > LIMITS.projectNameMax;

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (trimmed.length === 0) {
      setValidationError("Enter a name for your knowledge space.");
      return;
    }
    if (trimmed.length > LIMITS.projectNameMax) {
      setValidationError(`Name must be ${LIMITS.projectNameMax} characters or fewer.`);
      return;
    }

    setValidationError(null);
    setSubmitting(true);
    try {
      const created = await createProject(trimmed);
      if (created) {
        setOpen(false);
      }
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogContent className="glass-floating sm:max-w-md">
        <DialogHeader>
          <DialogTitle>New Knowledge Space</DialogTitle>
          <DialogDescription>
            Create an isolated local workspace with its own graph, views, and sources.
          </DialogDescription>
        </DialogHeader>

        <form onSubmit={(e) => void handleSubmit(e)} className="grid gap-4">
          <div className="grid gap-2">
            <div className="flex items-center justify-between">
              <Label htmlFor="new-space-name">Space Name</Label>
              <span className="text-meta tabular-nums">
                {trimmed.length}/{LIMITS.projectNameMax}
              </span>
            </div>
            <Input
              id="new-space-name"
              value={name}
              onChange={(e) => {
                setName(e.target.value);
                if (validationError) {
                  setValidationError(null);
                }
              }}
              placeholder="e.g. Distributed Systems Notes"
              maxLength={LIMITS.projectNameMax + 20}
              autoFocus
              aria-invalid={Boolean(validationError) || tooLong}
            />
            {validationError ? (
              <p className="text-xs text-destructive" role="alert">
                {validationError}
              </p>
            ) : tooLong ? (
              <p className="text-xs text-destructive" role="alert">
                Name must be {LIMITS.projectNameMax} characters or fewer.
              </p>
            ) : workspaceError ? (
              <p className="text-xs text-destructive" role="alert">
                {workspaceError}
              </p>
            ) : null}
          </div>

          <DialogFooter>
            <Button
              type="button"
              variant="outline"
              onClick={() => setOpen(false)}
              disabled={submitting}
            >
              Cancel
            </Button>
            <Button
              type="submit"
              disabled={submitting || trimmed.length === 0 || tooLong}
            >
              {submitting ? <Spinner label="Creating space" /> : null}
              Create Space
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
