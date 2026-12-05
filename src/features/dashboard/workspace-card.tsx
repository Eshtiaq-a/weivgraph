import { Copy, MoreHorizontal, Pencil, Star, Trash2 } from "lucide-react";
import { useState } from "react";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from "@/components/ui/context-menu";
import {
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { formatRelativeDate, visualizationLabel } from "@/lib/workspaces";
import type { Workspace } from "@/types/workspace";
import { useWorkspaceStore } from "@/stores/workspace-store";
import { toast } from "sonner";

type WorkspaceCardProps = {
  workspace: Workspace;
  onOpen: (workspace: Workspace) => void;
};

export function WorkspaceCard({ workspace, onOpen }: WorkspaceCardProps) {
  const renameWorkspace = useWorkspaceStore((s) => s.renameWorkspace);
  const duplicateWorkspace = useWorkspaceStore((s) => s.duplicateWorkspace);
  const toggleFavorite = useWorkspaceStore((s) => s.toggleFavorite);
  const deleteWorkspace = useWorkspaceStore((s) => s.deleteWorkspace);

  const [renameOpen, setRenameOpen] = useState(false);
  const [deleteOpen, setDeleteOpen] = useState(false);
  const [titleDraft, setTitleDraft] = useState(workspace.title);

  const menu = (
    <>
      <DropdownMenuItem onSelect={() => onOpen(workspace)}>Open</DropdownMenuItem>
      <DropdownMenuItem
        onSelect={() => {
          setTitleDraft(workspace.title);
          setRenameOpen(true);
        }}
      >
        <Pencil className="size-4" />
        Rename
      </DropdownMenuItem>
      <DropdownMenuItem
        onSelect={() => {
          duplicateWorkspace(workspace.id);
          toast.success("Workspace duplicated");
        }}
      >
        <Copy className="size-4" />
        Duplicate
      </DropdownMenuItem>
      <DropdownMenuItem onSelect={() => toggleFavorite(workspace.id)}>
        <Star className="size-4" />
        {workspace.favorite ? "Remove from favorites" : "Add to favorites"}
      </DropdownMenuItem>
      <DropdownMenuSeparator />
      <DropdownMenuItem
        className="text-destructive focus:text-destructive"
        onSelect={() => setDeleteOpen(true)}
      >
        <Trash2 className="size-4" />
        Delete
      </DropdownMenuItem>
    </>
  );

  return (
    <>
      <ContextMenu>
        <ContextMenuTrigger asChild>
          <Card className="group transition-theme hover:border-border-strong">
            <CardHeader className="flex-row items-start justify-between gap-2 space-y-0">
              <button
                type="button"
                className="min-w-0 flex-1 text-left"
                onClick={() => onOpen(workspace)}
              >
                <CardTitle className="truncate text-base">{workspace.title}</CardTitle>
                <p className="text-meta mt-1">
                  Updated {formatRelativeDate(workspace.updatedAt)}
                </p>
              </button>
              <div className="flex items-center gap-1">
                {workspace.favorite ? (
                  <Star className="size-4 fill-current text-warning" aria-label="Favorite" />
                ) : null}
                <DropdownMenu>
                  <DropdownMenuTrigger asChild>
                    <Button
                      variant="ghost"
                      size="icon"
                      aria-label={`Actions for ${workspace.title}`}
                    >
                      <MoreHorizontal className="size-4" />
                    </Button>
                  </DropdownMenuTrigger>
                  <DropdownMenuContent align="end">{menu}</DropdownMenuContent>
                </DropdownMenu>
              </div>
            </CardHeader>
            <CardContent className="flex flex-wrap gap-2">
              <Badge variant="secondary">
                {visualizationLabel(workspace.visualizationPreference)}
              </Badge>
              <Badge variant="outline">
                {workspace.sourceCount} source{workspace.sourceCount === 1 ? "" : "s"}
              </Badge>
            </CardContent>
          </Card>
        </ContextMenuTrigger>
        <ContextMenuContent>
          <ContextMenuItem onSelect={() => onOpen(workspace)}>Open</ContextMenuItem>
          <ContextMenuItem
            onSelect={() => {
              setTitleDraft(workspace.title);
              setRenameOpen(true);
            }}
          >
            Rename
          </ContextMenuItem>
          <ContextMenuItem
            onSelect={() => {
              duplicateWorkspace(workspace.id);
              toast.success("Workspace duplicated");
            }}
          >
            Duplicate
          </ContextMenuItem>
          <ContextMenuItem onSelect={() => toggleFavorite(workspace.id)}>
            {workspace.favorite ? "Remove from favorites" : "Add to favorites"}
          </ContextMenuItem>
          <ContextMenuSeparator />
          <ContextMenuItem
            className="text-destructive focus:text-destructive"
            onSelect={() => setDeleteOpen(true)}
          >
            Delete
          </ContextMenuItem>
        </ContextMenuContent>
      </ContextMenu>

      <Dialog open={renameOpen} onOpenChange={setRenameOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Rename workspace</DialogTitle>
          </DialogHeader>
          <Input
            value={titleDraft}
            onChange={(e) => setTitleDraft(e.target.value)}
            aria-label="Workspace title"
            autoFocus
          />
          <DialogFooter>
            <Button variant="outline" onClick={() => setRenameOpen(false)}>
              Cancel
            </Button>
            <Button
              onClick={() => {
                renameWorkspace(workspace.id, titleDraft);
                setRenameOpen(false);
                toast.success("Workspace renamed");
              }}
            >
              Save
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <AlertDialog open={deleteOpen} onOpenChange={setDeleteOpen}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Delete “{workspace.title}”?</AlertDialogTitle>
            <AlertDialogDescription>
              This removes the workspace from local storage. Graph generation and
              SQLite persistence are not connected yet, so this only deletes the
              local dashboard entry.
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>Cancel</AlertDialogCancel>
            <AlertDialogAction
              onClick={() => {
                deleteWorkspace(workspace.id);
                toast.success("Workspace deleted");
              }}
            >
              Delete
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  );
}
