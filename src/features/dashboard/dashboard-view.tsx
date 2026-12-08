import { Plus, SearchX } from "lucide-react";
import { ContentContainer } from "@/components/layout/content-container";
import { Header } from "@/components/layout/header";
import { Button } from "@/components/ui/button";
import { EmptyState } from "@/components/ui/empty-state";
import { SearchInput } from "@/components/ui/search-input";
import { SectionHeader } from "@/components/ui/section-header";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { ThemeToggle } from "@/components/theme/theme-toggle";
import { filterWorkspaces, sortWorkspaces } from "@/lib/workspaces";
import { useDashboardStore } from "@/stores/dashboard-store";
import { useNavigationStore, type AppView } from "@/stores/navigation-store";
import { useSettingsStore } from "@/stores/settings-store";
import { useWorkspaceStore } from "@/stores/workspace-store";
import { WorkspaceCard } from "@/features/dashboard/workspace-card";
import { toast } from "sonner";

type DashboardViewProps = {
  mode: Extract<AppView, "home" | "all" | "favorites" | "recent">;
};

function titleFor(mode: DashboardViewProps["mode"]): string {
  switch (mode) {
    case "home":
      return "Home";
    case "all":
      return "All Workspaces";
    case "favorites":
      return "Favorites";
    case "recent":
      return "Recent Workspaces";
  }
}

export function DashboardView({ mode }: DashboardViewProps) {
  const setView = useNavigationStore((s) => s.setView);
  const workspaces = useWorkspaceStore((s) => s.workspaces);
  const touchWorkspace = useWorkspaceStore((s) => s.touchWorkspace);
  const searchQuery = useDashboardStore((s) => s.searchQuery);
  const setSearchQuery = useDashboardStore((s) => s.setSearchQuery);
  const sort = useDashboardStore((s) => s.sort);
  const setSort = useDashboardStore((s) => s.setSort);
  const showWelcomeBanner = useSettingsStore((s) => s.showWelcomeBanner);
  const setShowWelcomeBanner = useSettingsStore((s) => s.setShowWelcomeBanner);

  const filtered = sortWorkspaces(
    filterWorkspaces(workspaces, {
      query: searchQuery,
      favoritesOnly: mode === "favorites",
      recentOnly: mode === "recent" || mode === "home",
      recentLimit: mode === "home" ? 6 : 12,
    }),
    sort,
  );

  const listEmpty = filtered.length === 0;
  const noWorkspaces = workspaces.length === 0;
  const noSearchHits = !noWorkspaces && searchQuery.trim().length > 0 && listEmpty;

  return (
    <>
      <Header
        title={titleFor(mode)}
        description="Local workspaces on this Mac"
        actions={
          <>
            <ThemeToggle />
            <Button onClick={() => setView("create")}>
              <Plus className="size-4" />
              New Workspace
            </Button>
          </>
        }
      />
      <ContentContainer className="space-y-8">
        {mode === "home" && showWelcomeBanner ? (
          <section className="rounded-xl border border-border bg-surface p-6 shadow-sm sm:p-8">
            <div className="flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between">
              <div className="max-w-2xl space-y-2">
                <h1 className="text-display">Welcome to WeivGraph</h1>
                <p className="text-base text-foreground-secondary">
                  Capture rough thoughts, screenshots, and documents — then turn them into
                  editable visual knowledge. AI generation connects in a later phase; you
                  can already organize workspaces locally.
                </p>
              </div>
              <div className="flex flex-wrap gap-2">
                <Button onClick={() => setView("create")}>
                  <Plus className="size-4" />
                  New Workspace
                </Button>
                <Button variant="ghost" onClick={() => setShowWelcomeBanner(false)}>
                  Dismiss
                </Button>
              </div>
            </div>
          </section>
        ) : null}

        <section className="space-y-4">
          <SectionHeader
            title={mode === "home" ? "Recent workspaces" : titleFor(mode)}
            description={
              mode === "favorites"
                ? "Starred workspaces for quick access."
                : "Search and sort your local projects."
            }
          />

          <div className="flex flex-col gap-3 sm:flex-row sm:items-center">
            <SearchInput
              containerClassName="flex-1"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder="Search workspaces…"
              aria-label="Search workspaces"
            />
            <Select value={sort} onValueChange={(value) => setSort(value as typeof sort)}>
              <SelectTrigger className="w-full sm:w-52" aria-label="Sort workspaces">
                <SelectValue placeholder="Sort" />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="modified">Recently modified</SelectItem>
                <SelectItem value="created">Recently created</SelectItem>
                <SelectItem value="alphabetical">Alphabetical</SelectItem>
              </SelectContent>
            </Select>
          </div>

          {noWorkspaces ? (
            <EmptyState
              icon={Plus}
              title="No workspaces yet"
              description="Create a workspace from thoughts, images, or documents."
              action={
                <Button onClick={() => setView("create")}>
                  <Plus className="size-4" />
                  New Workspace
                </Button>
              }
            />
          ) : null}

          {noSearchHits ? (
            <EmptyState
              icon={SearchX}
              title="No matching workspaces"
              description={`Nothing matched “${searchQuery.trim()}”. Try another title or clear the search.`}
              action={
                <Button variant="outline" onClick={() => setSearchQuery("")}>
                  Clear search
                </Button>
              }
            />
          ) : null}

          {!noWorkspaces && mode === "favorites" && listEmpty && !searchQuery ? (
            <EmptyState
              title="No favorites yet"
              description="Open a workspace card menu and choose Add to favorites."
            />
          ) : null}

          {!listEmpty ? (
            <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
              {filtered.map((workspace) => (
                <WorkspaceCard
                  key={workspace.id}
                  workspace={workspace}
                  onOpen={(item) => {
                    touchWorkspace(item.id);
                    toast.message("Workspace opened", {
                      description:
                        "Editor and graph views are not available yet. Your local entry was marked as recently used.",
                    });
                  }}
                />
              ))}
            </div>
          ) : null}
        </section>
      </ContentContainer>
    </>
  );
}
