import * as DialogPrimitive from "@radix-ui/react-dialog";
import {
  AppWindow,
  Columns2,
  CornerDownLeft,
  Crop,
  Download,
  FilePenLine,
  FileUp,
  FolderGit2,
  GitFork,
  LayoutGrid,
  Maximize2,
  Minimize2,
  Monitor,
  Moon,
  Network,
  PanelLeft,
  Plus,
  Search,
  Settings,
  Sparkles,
  Sun,
  WandSparkles,
  Waypoints,
  type LucideIcon,
} from "lucide-react";
import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import { Badge } from "@/components/ui/badge";
import type { AssistAction, MenuAction } from "@/contracts/assist";
import { cn } from "@/lib/utils";
import { useAiStore } from "@/stores/ai-store";
import { useThemeStore } from "@/stores/theme-store";
import { useUiStore } from "@/stores/ui-store";
import { useWorkspaceStore } from "@/stores/workspace-store";

export type CommandMenuProps = {
  onAction: (action: MenuAction) => void;
  onFocusNode: (nodeId: string) => void;
  onAssist?: (action: AssistAction) => void;
};

type CommandGroup =
  | "Jump to Node"
  | "Input & Capture"
  | "Views & Canvas"
  | "AI Actions"
  | "Switch Space"
  | "App";

type CommandEntry = {
  id: string;
  group: CommandGroup;
  label: string;
  subtitle?: string;
  badge?: string;
  shortcut?: string;
  keywords: string;
  Icon: LucideIcon;
  execute: () => void;
};

const GROUP_ORDER: readonly CommandGroup[] = [
  "Jump to Node",
  "Input & Capture",
  "Views & Canvas",
  "AI Actions",
  "Switch Space",
  "App",
];

export function CommandMenu({ onAction, onFocusNode, onAssist }: CommandMenuProps) {
  const open = useUiStore((s) => s.commandMenuOpen);
  const setOpen = useUiStore((s) => s.setCommandMenuOpen);
  const openInspectorTab = useUiStore((s) => s.openInspectorTab);

  const projects = useWorkspaceStore((s) => s.projects);
  const activeProject = useWorkspaceStore((s) => s.activeProject);
  const activeGraph = useWorkspaceStore((s) => s.activeGraph);
  const openProject = useWorkspaceStore((s) => s.openProject);

  const themePreference = useThemeStore((s) => s.preference);
  const setThemePreference = useThemeStore((s) => s.setPreference);

  const [query, setQuery] = useState("");
  const [activeIndex, setActiveIndex] = useState(0);
  const itemRefs = useRef<Map<string, HTMLButtonElement>>(new Map());

  useEffect(() => {
    if (open) {
      setQuery("");
      setActiveIndex(0);
    }
  }, [open]);

  const entries = useMemo<CommandEntry[]>(() => {
    const tokens = query
      .trim()
      .toLowerCase()
      .split(/\s+/)
      .filter((t) => t.length > 0);

    const runMenuAction = (action: MenuAction) => {
      setOpen(false);
      onAction(action);
    };

    const runGraphAssist = (action: "find_relations" | "improve" | "simplify") => {
      setOpen(false);
      if (onAssist) {
        onAssist(action);
        return;
      }
      const projectId = activeProject?.id ?? activeGraph.projectId;
      openInspectorTab("ai");
      void useAiStore.getState().runAssist({
        projectId,
        action,
        nodeIds: [],
        edgeIds: [],
        instruction: null,
      });
    };

    const staticCommands: CommandEntry[] = [
      // Input & Capture
      {
        id: "cmd-capture-region",
        group: "Input & Capture",
        label: "Capture Screenshot Region",
        shortcut: "⌘⇧2",
        keywords: "screenshot snip screen region capture image",
        Icon: Crop,
        execute: () => runMenuAction("capture_region"),
      },
      {
        id: "cmd-capture-window",
        group: "Input & Capture",
        label: "Capture Window",
        shortcut: "⌘⌥2",
        keywords: "screenshot window app capture image",
        Icon: AppWindow,
        execute: () => runMenuAction("capture_window"),
      },
      {
        id: "cmd-quick-note",
        group: "Input & Capture",
        label: "Quick Note / Video Notes",
        shortcut: "⌘⇧N",
        keywords: "note markdown paste text transcript video composer",
        Icon: FilePenLine,
        execute: () => runMenuAction("quick_note"),
      },
      {
        id: "cmd-import-files",
        group: "Input & Capture",
        label: "Import PDF / Image / Markdown",
        shortcut: "⌘O",
        keywords: "open file picker pdf png jpg webp md txt upload source",
        Icon: FileUp,
        execute: () => runMenuAction("import_files"),
      },

      // Views & Canvas
      {
        id: "cmd-view-mind-map",
        group: "Views & Canvas",
        label: "Switch to Mind Map",
        shortcut: "⌘1",
        keywords: "view mode mind map radial projection",
        Icon: GitFork,
        execute: () => runMenuAction("view_mind_map"),
      },
      {
        id: "cmd-view-tree",
        group: "Views & Canvas",
        label: "Switch to Tree",
        shortcut: "⌘2",
        keywords: "view mode tree hierarchy outline",
        Icon: Waypoints,
        execute: () => runMenuAction("view_tree"),
      },
      {
        id: "cmd-view-knowledge-graph",
        group: "Views & Canvas",
        label: "Switch to Knowledge Graph",
        shortcut: "⌘3",
        keywords: "view mode knowledge graph network edges",
        Icon: Network,
        execute: () => runMenuAction("view_knowledge_graph"),
      },
      {
        id: "cmd-view-concept-cards",
        group: "Views & Canvas",
        label: "Switch to Concept Cards",
        shortcut: "⌘4",
        keywords: "view mode concept cards grid study",
        Icon: LayoutGrid,
        execute: () => runMenuAction("view_concept_cards"),
      },
      {
        id: "cmd-auto-layout",
        group: "Views & Canvas",
        label: "Auto-Layout",
        shortcut: "⌘L",
        keywords: "organize tidy arrange elk layout canvas",
        Icon: WandSparkles,
        execute: () => runMenuAction("auto_layout"),
      },
      {
        id: "cmd-fit-view",
        group: "Views & Canvas",
        label: "Fit to View",
        shortcut: "⌘0",
        keywords: "zoom center reset camera fit canvas",
        Icon: Maximize2,
        execute: () => runMenuAction("fit_view"),
      },
      {
        id: "cmd-export-image",
        group: "Views & Canvas",
        label: "Export Image",
        shortcut: "⌘E",
        keywords: "save png svg snapshot download share",
        Icon: Download,
        execute: () => runMenuAction("export_image"),
      },
      {
        id: "cmd-toggle-sidebar",
        group: "Views & Canvas",
        label: "Toggle Sidebar",
        shortcut: "⌘⌥S",
        keywords: "left panel collapse expand spaces",
        Icon: PanelLeft,
        execute: () => runMenuAction("toggle_sidebar"),
      },
      {
        id: "cmd-toggle-inspector",
        group: "Views & Canvas",
        label: "Toggle Inspector",
        shortcut: "⌘⌥I",
        keywords: "right panel details properties collapse expand",
        Icon: Columns2,
        execute: () => runMenuAction("toggle_inspector"),
      },

      // AI Actions
      {
        id: "cmd-ai-find-relations",
        group: "AI Actions",
        label: "Find Missing Connections",
        keywords: "ai assist relations links edges discover",
        Icon: Sparkles,
        execute: () => runGraphAssist("find_relations"),
      },
      {
        id: "cmd-ai-improve",
        group: "AI Actions",
        label: "Improve Graph Structure",
        keywords: "ai assist reorganize hierarchy refine labels",
        Icon: WandSparkles,
        execute: () => runGraphAssist("improve"),
      },
      {
        id: "cmd-ai-simplify",
        group: "AI Actions",
        label: "Simplify Graph",
        keywords: "ai assist dedupe merge prune clean",
        Icon: Minimize2,
        execute: () => runGraphAssist("simplify"),
      },

      // Switch Space
      ...projects.map<CommandEntry>((project) => ({
        id: `cmd-space-${project.id}`,
        group: "Switch Space",
        label: project.name,
        subtitle: `${project.nodeCount}n · ${project.edgeCount}e`,
        badge: activeProject?.id === project.id ? "Current" : undefined,
        keywords: `switch space project workspace open ${project.name}`,
        Icon: FolderGit2,
        execute: () => {
          setOpen(false);
          void openProject(project.id);
        },
      })),
      {
        id: "cmd-new-project",
        group: "Switch Space",
        label: "New Knowledge Space…",
        keywords: "create new project space workspace",
        Icon: Plus,
        execute: () => runMenuAction("new_project"),
      },

      // App
      {
        id: "cmd-settings",
        group: "App",
        label: "Settings",
        shortcut: "⌘,",
        keywords: "preferences api key keychain nim gemini models privacy",
        Icon: Settings,
        execute: () => runMenuAction("settings"),
      },
      {
        id: "cmd-theme-light",
        group: "App",
        label: "Theme: Light",
        badge: themePreference === "light" ? "Active" : undefined,
        keywords: "appearance color light day mode",
        Icon: Sun,
        execute: () => {
          setThemePreference("light");
          setOpen(false);
        },
      },
      {
        id: "cmd-theme-dark",
        group: "App",
        label: "Theme: Dark",
        badge: themePreference === "dark" ? "Active" : undefined,
        keywords: "appearance color dark night mode",
        Icon: Moon,
        execute: () => {
          setThemePreference("dark");
          setOpen(false);
        },
      },
      {
        id: "cmd-theme-system",
        group: "App",
        label: "Theme: System",
        badge: themePreference === "system" ? "Active" : undefined,
        keywords: "appearance color auto macos system mode",
        Icon: Monitor,
        execute: () => {
          setThemePreference("system");
          setOpen(false);
        },
      },
    ];

    const matchesTokens = (haystack: string): boolean => {
      if (tokens.length === 0) {
        return true;
      }
      const lower = haystack.toLowerCase();
      return tokens.every((token) => lower.includes(token));
    };

    const filteredStatic = staticCommands.filter((entry) =>
      matchesTokens(`${entry.label} ${entry.group} ${entry.keywords}`),
    );

    if (tokens.length === 0) {
      return filteredStatic;
    }

    const matchingNodes = activeGraph.nodes
      .filter((node) =>
        matchesTokens(`${node.label} ${node.kind} ${node.summary ?? ""} node jump`),
      )
      .sort((a, b) => {
        const firstToken = tokens[0] ?? "";
        const aStarts = a.label.toLowerCase().startsWith(firstToken) ? 0 : 1;
        const bStarts = b.label.toLowerCase().startsWith(firstToken) ? 0 : 1;
        if (aStarts !== bStarts) {
          return aStarts - bStarts;
        }
        return a.label.localeCompare(b.label);
      })
      .slice(0, 12)
      .map<CommandEntry>((node) => ({
        id: `cmd-node-${node.id}`,
        group: "Jump to Node",
        label: node.label,
        subtitle: node.summary ? node.summary : undefined,
        badge: node.kind,
        keywords: `node ${node.label} ${node.kind}`,
        Icon: Network,
        execute: () => {
          setOpen(false);
          onFocusNode(node.id);
        },
      }));

    return [...matchingNodes, ...filteredStatic];
  }, [
    query,
    projects,
    activeProject,
    activeGraph,
    themePreference,
    onAction,
    onFocusNode,
    onAssist,
    openProject,
    openInspectorTab,
    setOpen,
    setThemePreference,
  ]);

  const groupedEntries = useMemo(() => {
    const buckets = new Map<CommandGroup, CommandEntry[]>();
    for (const entry of entries) {
      const list = buckets.get(entry.group);
      if (list) {
        list.push(entry);
      } else {
        buckets.set(entry.group, [entry]);
      }
    }

    const orderedGroups: Array<{ group: CommandGroup; items: CommandEntry[] }> = [];
    for (const group of GROUP_ORDER) {
      const items = buckets.get(group);
      if (items && items.length > 0) {
        orderedGroups.push({ group, items });
      }
    }
    return orderedGroups;
  }, [entries]);

  const flatEntries = useMemo(
    () => groupedEntries.flatMap((section) => section.items),
    [groupedEntries],
  );

  const clampedIndex =
    flatEntries.length === 0 ? -1 : Math.min(activeIndex, flatEntries.length - 1);
  const activeEntry = clampedIndex >= 0 ? flatEntries[clampedIndex] : undefined;

  useEffect(() => {
    if (!activeEntry) {
      return;
    }
    const element = itemRefs.current.get(activeEntry.id);
    element?.scrollIntoView?.({ block: "nearest" });
  }, [activeEntry]);

  function handleKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    if (event.key === "ArrowDown") {
      event.preventDefault();
      if (flatEntries.length > 0) {
        setActiveIndex((prev) => {
          const base = Math.min(prev, flatEntries.length - 1);
          return (base + 1) % flatEntries.length;
        });
      }
      return;
    }

    if (event.key === "ArrowUp") {
      event.preventDefault();
      if (flatEntries.length > 0) {
        setActiveIndex((prev) => {
          const base = Math.min(prev, flatEntries.length - 1);
          return (base - 1 + flatEntries.length) % flatEntries.length;
        });
      }
      return;
    }

    if (event.key === "Enter") {
      event.preventDefault();
      if (activeEntry) {
        activeEntry.execute();
      }
      return;
    }

    if (event.key === "Escape") {
      event.preventDefault();
      setOpen(false);
    }
  }

  let runningIndex = -1;

  return (
    <DialogPrimitive.Root open={open} onOpenChange={setOpen}>
      <DialogPrimitive.Portal>
        <DialogPrimitive.Overlay className="fixed inset-0 z-50 bg-overlay" />
        <DialogPrimitive.Content
          aria-label="Command Menu"
          className="glass-floating fixed top-[16%] left-1/2 z-50 flex w-full max-w-xl -translate-x-1/2 flex-col overflow-hidden rounded-xl focus:outline-none"
        >
          <DialogPrimitive.Title className="sr-only">Command Menu</DialogPrimitive.Title>
          <DialogPrimitive.Description className="sr-only">
            Search commands, spaces, views, AI actions, and graph nodes.
          </DialogPrimitive.Description>

          {/* Spotlight Search Bar */}
          <div className="flex items-center gap-2.5 border-b border-border/80 px-4 py-3">
            <Search className="size-4 shrink-0 text-muted-foreground" aria-hidden />
            <input
              type="text"
              role="combobox"
              aria-expanded={true}
              aria-controls="command-menu-listbox"
              aria-activedescendant={activeEntry ? activeEntry.id : undefined}
              aria-autocomplete="list"
              aria-label="Search commands or nodes"
              value={query}
              onChange={(e) => {
                setQuery(e.target.value);
                setActiveIndex(0);
              }}
              onKeyDown={handleKeyDown}
              placeholder="Type a command, space, or node label…"
              autoFocus
              className="w-full bg-transparent text-sm text-foreground placeholder:text-muted-foreground focus:outline-none"
            />
            <kbd className="shrink-0 rounded bg-muted/80 px-1.5 py-0.5 text-[10px] font-medium text-muted-foreground ring-1 ring-border">
              ESC
            </kbd>
          </div>

          {/* Grouped Results */}
          <div
            id="command-menu-listbox"
            role="listbox"
            aria-label="Commands"
            className="max-h-[56vh] overflow-y-auto p-2"
          >
            {groupedEntries.length === 0 ? (
              <div className="px-4 py-8 text-center text-xs text-muted-foreground">
                No matching commands or graph nodes for &ldquo;{query.trim()}&rdquo;.
              </div>
            ) : (
              groupedEntries.map(({ group, items }) => (
                <div key={group} className="mb-2 last:mb-0">
                  <div className="px-2.5 pt-1.5 pb-1 text-[11px] font-medium tracking-wide text-muted-foreground uppercase">
                    {group}
                  </div>
                  <div className="grid gap-0.5">
                    {items.map((item) => {
                      runningIndex += 1;
                      const itemIndex = runningIndex;
                      const isSelected = itemIndex === clampedIndex;
                      const Icon = item.Icon;

                      return (
                        <button
                          key={item.id}
                          id={item.id}
                          ref={(node) => {
                            if (node) {
                              itemRefs.current.set(item.id, node);
                            } else {
                              itemRefs.current.delete(item.id);
                            }
                          }}
                          type="button"
                          role="option"
                          aria-selected={isSelected}
                          onMouseEnter={() => setActiveIndex(itemIndex)}
                          onClick={() => item.execute()}
                          className={cn(
                            "flex w-full items-center justify-between gap-3 rounded-lg px-2.5 py-2 text-left text-xs transition-colors focus:outline-none",
                            isSelected
                              ? "bg-accent text-accent-foreground"
                              : "text-foreground hover:bg-muted/70",
                          )}
                        >
                          <span className="flex min-w-0 flex-1 items-center gap-2.5">
                            <Icon
                              className={cn(
                                "size-4 shrink-0",
                                isSelected ? "text-primary" : "text-muted-foreground",
                              )}
                              aria-hidden
                            />
                            <span className="min-w-0 flex-1">
                              <span className="block truncate font-medium">
                                {item.label}
                              </span>
                              {item.subtitle ? (
                                <span className="block truncate text-[11px] text-muted-foreground">
                                  {item.subtitle}
                                </span>
                              ) : null}
                            </span>
                          </span>

                          <span className="flex shrink-0 items-center gap-1.5">
                            {item.badge ? (
                              <Badge
                                variant="secondary"
                                className="px-1.5 py-0 text-[10px] capitalize"
                              >
                                {item.badge}
                              </Badge>
                            ) : null}
                            {item.shortcut ? (
                              <kbd className="rounded bg-surface/80 px-1.5 py-0.5 text-[10px] font-medium text-muted-foreground ring-1 ring-border/80">
                                {item.shortcut}
                              </kbd>
                            ) : null}
                          </span>
                        </button>
                      );
                    })}
                  </div>
                </div>
              ))
            )}
          </div>

          {/* Footer Shortcut Legend */}
          <div className="flex items-center justify-between border-t border-border/80 bg-surface/40 px-4 py-2 text-[11px] text-muted-foreground">
            <span className="flex items-center gap-3">
              <span className="inline-flex items-center gap-1">
                <kbd className="rounded bg-muted/80 px-1 py-0.5 text-[10px]">↑↓</kbd>
                Navigate
              </span>
              <span className="inline-flex items-center gap-1">
                <CornerDownLeft className="size-3" aria-hidden />
                Select
              </span>
            </span>
            <span>⌘K</span>
          </div>
        </DialogPrimitive.Content>
      </DialogPrimitive.Portal>
    </DialogPrimitive.Root>
  );
}
