import { useEffect, type ReactNode } from "react";
import { AppShell } from "@/components/layout/app-shell";
import { ModalLayer } from "@/components/layout/modal-layer";
import { NotificationLayer } from "@/components/layout/notification-layer";
import { ThemeProvider } from "@/components/theme/theme-provider";
import { Button } from "@/components/ui/button";
import { TooltipProvider } from "@/components/ui/tooltip";
import { DesignSystemShowcase } from "@/features/design-system/design-system-showcase";
import { AppSidebar } from "@/features/app/app-sidebar";
import { DashboardView } from "@/features/dashboard/dashboard-view";
import { WorkspaceCreationView } from "@/features/creation/workspace-creation-view";
import { SettingsView } from "@/features/settings/settings-view";
import { GraphWorkspace } from "@/features/views/graph";
import { useNavigationStore } from "@/stores/navigation-store";
import { useSettingsStore } from "@/stores/settings-store";
import { useWorkspaceStore } from "@/stores/workspace-store";

function GraphEditorScreen() {
  const setView = useNavigationStore((s) => s.setView);

  return (
    <div className="flex h-full min-h-0 flex-col">
      <div className="border-border flex shrink-0 items-center gap-2 border-b px-3 py-2">
        <Button variant="outline" size="sm" onClick={() => setView("home")}>
          Dashboard
        </Button>
      </div>
      <div className="min-h-0 flex-1">
        <GraphWorkspace />
      </div>
    </div>
  );
}

function AppContent() {
  const view = useNavigationStore((s) => s.view);

  switch (view) {
    case "create":
      return <WorkspaceCreationView />;
    case "settings":
      return <SettingsView />;
    case "graph":
      return <GraphEditorScreen />;
    case "design-system":
      return <DesignSystemShowcase />;
    case "all":
    case "favorites":
    case "recent":
    case "home":
    default:
      return (
        <DashboardView
          mode={
            view === "all" || view === "favorites" || view === "recent" || view === "home"
              ? view
              : "home"
          }
        />
      );
  }
}

function StoreHydration({ children }: { children: ReactNode }) {
  const hydrateWorkspaces = useWorkspaceStore((s) => s.hydrate);
  const hydrateSettings = useSettingsStore((s) => s.hydrate);

  useEffect(() => {
    hydrateWorkspaces();
    hydrateSettings();
  }, [hydrateSettings, hydrateWorkspaces]);

  return children;
}

export function WeivGraphApp() {
  const view = useNavigationStore((s) => s.view);
  const showChrome = view !== "design-system" && view !== "graph";

  return (
    <ThemeProvider>
      <TooltipProvider delayDuration={200}>
        <StoreHydration>
          <div className="flex h-full min-h-0 flex-col">
            <ModalLayer>
              {showChrome ? (
                <AppShell sidebar={<AppSidebar />}>
                  <AppContent />
                </AppShell>
              ) : (
                <AppContent />
              )}
            </ModalLayer>
          </div>
          <NotificationLayer />
        </StoreHydration>
      </TooltipProvider>
    </ThemeProvider>
  );
}
