import {
  Clock3,
  FolderKanban,
  Home,
  Network,
  PanelLeftClose,
  PanelLeftOpen,
  Plus,
  Settings,
  Star,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import { Separator } from "@/components/ui/separator";
import { Sidebar, SidebarItem, SidebarSection } from "@/components/layout/sidebar";
import { cn } from "@/lib/utils";
import { useNavigationStore, type AppView } from "@/stores/navigation-store";
import { useWorkspaceStore } from "@/stores/workspace-store";

const NAV: Array<{ view: AppView; label: string; icon: typeof Home }> = [
  { view: "home", label: "Home", icon: Home },
  { view: "all", label: "All Workspaces", icon: FolderKanban },
  { view: "favorites", label: "Favorites", icon: Star },
  { view: "recent", label: "Recent", icon: Clock3 },
  { view: "graph", label: "Graph", icon: Network },
];

export function AppSidebar() {
  const view = useNavigationStore((s) => s.view);
  const setView = useNavigationStore((s) => s.setView);
  const collapsed = useNavigationStore((s) => s.sidebarCollapsed);
  const toggleSidebar = useNavigationStore((s) => s.toggleSidebar);
  const workspaces = useWorkspaceStore((s) => s.workspaces);
  const favorites = workspaces.filter((w) => w.favorite).slice(0, 5);
  const recent = [...workspaces]
    .sort((a, b) => b.updatedAt.localeCompare(a.updatedAt))
    .slice(0, 5);

  return (
    <Sidebar
      widthClassName={collapsed ? "w-[4.25rem]" : "w-60"}
      className="transition-[width]"
      footer={
        <div className="space-y-1">
          <SidebarItem
            active={view === "settings"}
            onClick={() => setView("settings")}
            aria-label="Settings"
          >
            <Settings className="size-4 shrink-0" />
            {!collapsed ? "Settings" : null}
          </SidebarItem>
          <SidebarItem onClick={toggleSidebar} aria-label="Toggle sidebar">
            {collapsed ? (
              <PanelLeftOpen className="size-4 shrink-0" />
            ) : (
              <PanelLeftClose className="size-4 shrink-0" />
            )}
            {!collapsed ? "Collapse" : null}
          </SidebarItem>
        </div>
      }
    >
      <div className={cn("mb-4 px-2", collapsed && "px-1 text-center")}>
        <p
          className={cn(
            "font-semibold tracking-tight",
            collapsed ? "text-sm" : "text-base",
          )}
        >
          {collapsed ? "WG" : "WeivGraph"}
        </p>
        {!collapsed ? <p className="text-meta">Visual knowledge workspace</p> : null}
      </div>

      <div className="mb-3 px-1">
        <Button
          className={cn("w-full", collapsed && "px-0")}
          onClick={() => setView("create")}
          aria-label="New Workspace"
        >
          <Plus className="size-4" />
          {!collapsed ? "New Workspace" : null}
        </Button>
      </div>

      <SidebarSection title={collapsed ? undefined : "Library"}>
        {NAV.map(({ view: itemView, label, icon: Icon }) => (
          <SidebarItem
            key={itemView}
            active={view === itemView}
            onClick={() => setView(itemView)}
            aria-label={label}
            title={label}
          >
            <Icon className="size-4 shrink-0" />
            {!collapsed ? label : null}
          </SidebarItem>
        ))}
      </SidebarSection>

      {!collapsed && favorites.length > 0 ? (
        <SidebarSection title="Favorites">
          {favorites.map((workspace) => (
            <SidebarItem
              key={workspace.id}
              className="truncate"
              title={workspace.title}
              onClick={() => setView("favorites")}
            >
              <Star className="size-3.5 shrink-0 fill-current" />
              <span className="truncate">{workspace.title}</span>
            </SidebarItem>
          ))}
        </SidebarSection>
      ) : null}

      {!collapsed && recent.length > 0 ? (
        <>
          <Separator className="my-2" />
          <SidebarSection title="Recent">
            {recent.map((workspace) => (
              <SidebarItem
                key={workspace.id}
                className="truncate"
                title={workspace.title}
                onClick={() => setView("recent")}
              >
                <span className="truncate">{workspace.title}</span>
              </SidebarItem>
            ))}
          </SidebarSection>
        </>
      ) : null}
    </Sidebar>
  );
}
