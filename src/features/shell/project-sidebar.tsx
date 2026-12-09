import {
  Crop,
  FilePenLine,
  FileUp,
  FolderGit2,
  MoreHorizontal,
  PanelLeftClose,
  Pencil,
  Plus,
  Settings,
  Trash2,
} from "lucide-react";
import { useEffect, useMemo, useState, type KeyboardEvent } from "react";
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
import { buttonVariants } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { IconButton } from "@/components/ui/icon-button";
import { Input } from "@/components/ui/input";
import { SearchInput } from "@/components/ui/search-input";
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { LIMITS } from "@/domain/limits";
import type { ProjectSummary } from "@/domain/project";
import { cn } from "@/lib/utils";
import { isTauri } from "@/services/api";
import { useAiStore } from "@/stores/ai-store";
import { useUiStore } from "@/stores/ui-store";
import { useWorkspaceStore } from "@/stores/workspace-store";
import { formatRelativeTime } from "./format-relative-time";

export type ProjectSidebarProps = {
  onCaptureRegion: () => void;
  onImportFiles: () => void;
  className?: string;
};

type ProjectListTab = "recent" | "all";

export function ProjectSidebar({
  onCaptureRegion,
  onImportFiles,
  className,
}: ProjectSidebarProps) {
  const sidebarOpen = useUiStore((s) => s.sidebarOpen);
  const toggleSidebar = useUiStore((s) => s.toggleSidebar);
  const setQuickNoteOpen = useUiStore((s) => s.setQuickNoteOpen);
  const setNewProjectOpen = useUiStore((s) => s.setNewProjectOpen);
  const setSettingsOpen = useUiStore((s) => s.setSettingsOpen);

  const projects = useWorkspaceStore((s) => s.projects);
  const activeProject = useWorkspaceStore((s) => s.activeProject);
  const openProject = useWorkspaceStore((s) => s.openProject);
  const renameProject = useWorkspaceStore((s) => s.renameProject);
  const deleteProject = useWorkspaceStore((s) => s.deleteProject);

  const credentials = useAiStore((s) => s.credentials);
  const aiSettings = useAiStore((s) => s.settings);

  const [filterQuery, setFilterQuery] = useState("");
  const [listTab, setListTab] = useState<ProjectListTab>("recent");
  const [editingId, setEditingId] = useState<string | null>(null);
  const [editingName, setEditingName] = useState("");
  const [deletingProject, setDeletingProject] = useState<ProjectSummary | null>(null);

  useEffect(() => {
    if (isTauri() && credentials === null) {
      void useAiStore.getState().refreshConfig();
    }
  }, [credentials]);

  const visibleProjects = useMemo(() => {
    const normalized = filterQuery.trim().toLowerCase();
    const filtered = normalized
      ? projects.filter((project) => project.name.toLowerCase().includes(normalized))
      : projects;

    const copy = [...filtered];
    if (listTab === "recent") {
      copy.sort((a, b) => Date.parse(b.updatedAt) - Date.parse(a.updatedAt));
      return normalized ? copy : copy.slice(0, 12);
    }

    copy.sort((a, b) => a.name.localeCompare(b.name, undefined, { sensitivity: "base" }));
    return copy;
  }, [projects, filterQuery, listTab]);

  if (!sidebarOpen) {
    return null;
  }

  const engineMode = aiSettings?.engineMode ?? "local";
  const primaryProvider = credentials?.primary ?? aiSettings?.primary ?? "nim";
  const primaryLabel =
    engineMode === "local" ? "Local" : primaryProvider === "nim" ? "NIM" : "Gemini";
  const primaryConfigured =
    engineMode === "local"
      ? true
      : primaryProvider === "nim"
        ? Boolean(credentials?.nim.configured)
        : Boolean(credentials?.gemini.configured);
  const backupConfigured =
    Boolean(credentials?.fallback) &&
    (primaryProvider === "nim"
      ? Boolean(credentials?.gemini.configured)
      : Boolean(credentials?.nim.configured));

  function beginRename(project: ProjectSummary) {
    setEditingId(project.id);
    setEditingName(project.name);
  }

  async function commitRename(projectId: string) {
    const trimmed = editingName.trim();
    setEditingId(null);
    if (trimmed.length >= 1 && trimmed.length <= LIMITS.projectNameMax) {
      await renameProject(projectId, trimmed);
    }
  }

  function handleRenameKeyDown(event: KeyboardEvent<HTMLInputElement>, projectId: string) {
    if (event.key === "Enter") {
      event.preventDefault();
      void commitRename(projectId);
    } else if (event.key === "Escape") {
      event.preventDefault();
      setEditingId(null);
    }
  }

  return (
    <TooltipProvider delayDuration={250}>
      <aside
        aria-label="Workspace sidebar"
        className={cn(
          "glass-sidebar flex h-full w-64 shrink-0 flex-col border-r border-border select-none",
          className,
        )}
      >
        {/* Top macOS Titlebar Safe Area & Drag Strip */}
        <div
          data-tauri-drag-region
          className="macos-titlebar-drag macos-traffic-inset flex h-11 shrink-0 items-center justify-between pr-2.5"
        >
          <span
            data-tauri-drag-region
            className="truncate text-xs font-semibold tracking-tight text-foreground-secondary"
          >
            WeivGraph
          </span>
          <div className="macos-no-drag">
            <Tooltip>
              <TooltipTrigger asChild>
                <IconButton
                  variant="ghost"
                  label="Collapse Sidebar"
                  onClick={toggleSidebar}
                  className="size-7 text-muted-foreground hover:text-foreground"
                >
                  <PanelLeftClose className="size-4" />
                </IconButton>
              </TooltipTrigger>
              <TooltipContent side="right">Toggle Sidebar (⌘⌥S)</TooltipContent>
            </Tooltip>
          </div>
        </div>

        {/* Quick Capture & Input Section */}
        <div className="px-2.5 pt-1 pb-2.5">
          <p className="px-2 pb-1.5 text-[11px] font-medium tracking-wide text-muted-foreground uppercase">
            Capture & Input
          </p>
          <div className="grid gap-0.5">
            <button
              type="button"
              onClick={onCaptureRegion}
              className="group flex w-full items-center justify-between rounded-md px-2 py-1.5 text-left text-xs font-medium text-foreground transition-theme hover:bg-muted/75 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
            >
              <span className="flex items-center gap-2">
                <Crop className="size-3.5 text-primary" aria-hidden />
                <span>Capture Region</span>
              </span>
              <kbd className="rounded bg-surface/70 px-1.5 py-0.5 text-[10px] font-medium text-muted-foreground ring-1 ring-border/70">
                ⌘⇧2
              </kbd>
            </button>

            <button
              type="button"
              onClick={() => setQuickNoteOpen(true)}
              className="group flex w-full items-center justify-between rounded-md px-2 py-1.5 text-left text-xs font-medium text-foreground transition-theme hover:bg-muted/75 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
            >
              <span className="flex items-center gap-2">
                <FilePenLine className="size-3.5 text-primary" aria-hidden />
                <span>Quick Note</span>
              </span>
              <kbd className="rounded bg-surface/70 px-1.5 py-0.5 text-[10px] font-medium text-muted-foreground ring-1 ring-border/70">
                ⌘⇧N
              </kbd>
            </button>

            <button
              type="button"
              onClick={onImportFiles}
              className="group flex w-full items-center justify-between rounded-md px-2 py-1.5 text-left text-xs font-medium text-foreground transition-theme hover:bg-muted/75 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
            >
              <span className="flex items-center gap-2">
                <FileUp className="size-3.5 text-primary" aria-hidden />
                <span>Import File…</span>
              </span>
              <kbd className="rounded bg-surface/70 px-1.5 py-0.5 text-[10px] font-medium text-muted-foreground ring-1 ring-border/70">
                ⌘O
              </kbd>
            </button>
          </div>
        </div>

        <div className="mx-3 h-px bg-border/70" />

        {/* Spaces Explorer Header & Filter */}
        <div className="flex flex-col gap-2 px-2.5 pt-3 pb-2">
          <div className="flex items-center justify-between px-1.5">
            <div className="flex items-center gap-1.5">
              <span className="text-[11px] font-medium tracking-wide text-muted-foreground uppercase">
                Spaces
              </span>
              <div
                role="tablist"
                aria-label="Project sort order"
                className="inline-flex items-center rounded-md bg-muted/75 p-0.5 text-[10px]"
              >
                <button
                  type="button"
                  role="tab"
                  aria-selected={listTab === "recent"}
                  onClick={() => setListTab("recent")}
                  className={cn(
                    "rounded px-1.5 py-0.5 font-medium transition-theme",
                    listTab === "recent"
                      ? "bg-surface text-foreground shadow-2xs"
                      : "text-muted-foreground hover:text-foreground",
                  )}
                >
                  Recent
                </button>
                <button
                  type="button"
                  role="tab"
                  aria-selected={listTab === "all"}
                  onClick={() => setListTab("all")}
                  className={cn(
                    "rounded px-1.5 py-0.5 font-medium transition-theme",
                    listTab === "all"
                      ? "bg-surface text-foreground shadow-2xs"
                      : "text-muted-foreground hover:text-foreground",
                  )}
                >
                  All
                </button>
              </div>
            </div>

            <Tooltip>
              <TooltipTrigger asChild>
                <IconButton
                  variant="ghost"
                  label="New Space"
                  onClick={() => setNewProjectOpen(true)}
                  className="size-6 text-muted-foreground hover:text-foreground"
                >
                  <Plus className="size-3.5" />
                </IconButton>
              </TooltipTrigger>
              <TooltipContent side="right">New Knowledge Space</TooltipContent>
            </Tooltip>
          </div>

          <SearchInput
            value={filterQuery}
            onChange={(e) => setFilterQuery(e.target.value)}
            placeholder="Filter spaces…"
            aria-label="Filter spaces"
            className="h-7 bg-surface/65 text-xs"
          />
        </div>

        {/* Projects List */}
        <div className="min-h-0 flex-1 overflow-y-auto px-2.5 pb-2">
          {visibleProjects.length === 0 ? (
            <div className="flex flex-col items-center justify-center gap-1.5 rounded-lg border border-dashed border-border/80 px-3 py-6 text-center">
              <FolderGit2 className="size-5 text-muted-foreground" aria-hidden />
              <p className="text-xs text-muted-foreground">
                {filterQuery.trim()
                  ? "No spaces match your filter."
                  : "No knowledge spaces yet."}
              </p>
              {!filterQuery.trim() ? (
                <button
                  type="button"
                  onClick={() => setNewProjectOpen(true)}
                  className="text-xs font-medium text-primary hover:underline"
                >
                  Create your first space
                </button>
              ) : null}
            </div>
          ) : (
            <ul className="grid gap-0.5" aria-label="Knowledge spaces">
              {visibleProjects.map((project) => {
                const isActive = activeProject?.id === project.id;
                const isEditing = editingId === project.id;

                return (
                  <li key={project.id} className="group relative">
                    {isEditing ? (
                      <div className="px-1.5 py-1">
                        <Input
                          value={editingName}
                          onChange={(e) => setEditingName(e.target.value)}
                          onKeyDown={(e) => handleRenameKeyDown(e, project.id)}
                          onBlur={() => void commitRename(project.id)}
                          maxLength={LIMITS.projectNameMax}
                          aria-label={`Rename ${project.name}`}
                          className="h-7 text-xs"
                          autoFocus
                        />
                      </div>
                    ) : (
                      <div
                        className={cn(
                          "flex items-start justify-between gap-1 rounded-md px-2 py-1.5 transition-theme",
                          isActive
                            ? "bg-accent text-accent-foreground ring-1 ring-primary/20"
                            : "text-foreground hover:bg-muted/70",
                        )}
                      >
                        <button
                          type="button"
                          onClick={() => void openProject(project.id)}
                          aria-current={isActive ? "page" : undefined}
                          className="min-w-0 flex-1 text-left focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                        >
                          <div className="truncate text-xs font-medium leading-snug">
                            {project.name}
                          </div>
                          <div
                            className={cn(
                              "mt-0.5 flex items-center gap-1.5 truncate text-[11px]",
                              isActive
                                ? "text-accent-foreground/80"
                                : "text-muted-foreground",
                            )}
                          >
                            <span className="tabular-nums">
                              {project.nodeCount}n · {project.edgeCount}e
                            </span>
                            <span aria-hidden>·</span>
                            <span>{formatRelativeTime(project.updatedAt)}</span>
                          </div>
                        </button>

                        <DropdownMenu>
                          <DropdownMenuTrigger asChild>
                            <button
                              type="button"
                              aria-label={`Actions for ${project.name}`}
                              className={cn(
                                "mt-0.5 inline-flex size-6 shrink-0 items-center justify-center rounded text-muted-foreground opacity-0 transition-opacity hover:bg-surface/75 hover:text-foreground focus-visible:opacity-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring group-hover:opacity-100 data-[state=open]:opacity-100",
                                isActive && "opacity-80",
                              )}
                            >
                              <MoreHorizontal className="size-3.5" />
                            </button>
                          </DropdownMenuTrigger>
                          <DropdownMenuContent align="end" className="w-40">
                            <DropdownMenuItem onSelect={() => beginRename(project)}>
                              <Pencil className="size-3.5" />
                              Rename
                            </DropdownMenuItem>
                            <DropdownMenuSeparator />
                            <DropdownMenuItem
                              onSelect={() => setDeletingProject(project)}
                              className="text-destructive focus:text-destructive"
                            >
                              <Trash2 className="size-3.5" />
                              Delete Space…
                            </DropdownMenuItem>
                          </DropdownMenuContent>
                        </DropdownMenu>
                      </div>
                    )}
                  </li>
                );
              })}
            </ul>
          )}
        </div>

        {/* Bottom Status & Preferences Bar */}
        <div className="flex shrink-0 items-center justify-between gap-2 border-t border-border/80 px-2.5 py-2">
          <button
            type="button"
            onClick={() => setSettingsOpen(true)}
            aria-label={`AI Provider: ${primaryLabel}. Click to configure AI settings`}
            className="glass-pill inline-flex min-w-0 items-center gap-2 rounded-full px-2.5 py-1 text-xs font-medium text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
          >
            <span
              aria-hidden
              className={cn(
                "size-2 shrink-0 rounded-full",
                primaryConfigured
                  ? "bg-success"
                  : backupConfigured
                    ? "bg-warning"
                    : "bg-muted-foreground/60",
              )}
            />
            <span className="truncate">{primaryLabel}</span>
            <span className="truncate text-[11px] text-muted-foreground">
              {engineMode === "local"
                ? "Instant"
                : primaryConfigured
                  ? "Ready"
                  : backupConfigured
                    ? "Fallback"
                    : "Setup"}
            </span>
          </button>

          <Tooltip>
            <TooltipTrigger asChild>
              <IconButton
                variant="ghost"
                label="Settings"
                onClick={() => setSettingsOpen(true)}
                className="size-7 text-muted-foreground hover:text-foreground"
              >
                <Settings className="size-4" />
              </IconButton>
            </TooltipTrigger>
            <TooltipContent side="top">Settings (⌘,)</TooltipContent>
          </Tooltip>
        </div>

        {/* Delete Space Confirmation */}
        <AlertDialog
          open={deletingProject !== null}
          onOpenChange={(open) => {
            if (!open) {
              setDeletingProject(null);
            }
          }}
        >
          <AlertDialogContent>
            <AlertDialogHeader>
              <AlertDialogTitle>
                Delete &ldquo;{deletingProject?.name}&rdquo;?
              </AlertDialogTitle>
              <AlertDialogDescription>
                This permanently deletes the knowledge space, its graph nodes and
                connections, and imported source records from your local database. This
                action cannot be undone.
              </AlertDialogDescription>
            </AlertDialogHeader>
            <AlertDialogFooter>
              <AlertDialogCancel>Cancel</AlertDialogCancel>
              <AlertDialogAction
                className={cn(buttonVariants({ variant: "destructive" }))}
                onClick={() => {
                  if (deletingProject) {
                    const targetId = deletingProject.id;
                    setDeletingProject(null);
                    void deleteProject(targetId);
                  }
                }}
              >
                Delete Space
              </AlertDialogAction>
            </AlertDialogFooter>
          </AlertDialogContent>
        </AlertDialog>
      </aside>
    </TooltipProvider>
  );
}
