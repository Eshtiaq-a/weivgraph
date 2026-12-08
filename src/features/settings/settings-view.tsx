import { Header } from "@/components/layout/header";
import { SettingsLayout } from "@/components/layout/settings-layout";
import { SidebarItem } from "@/components/layout/sidebar";
import { ThemeToggle } from "@/components/theme/theme-toggle";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { SectionHeader } from "@/components/ui/section-header";
import { Switch } from "@/components/ui/switch";
import { AiKeysPanel } from "@/features/settings/ai-keys-panel";
import { useNavigationStore, type SettingsSection } from "@/stores/navigation-store";
import { useSettingsStore } from "@/stores/settings-store";
import { useThemeStore } from "@/stores/theme-store";

const SECTIONS: Array<{ id: SettingsSection; label: string }> = [
  { id: "general", label: "General" },
  { id: "appearance", label: "Appearance" },
  { id: "ai", label: "AI Provider" },
  { id: "storage", label: "Data & Storage" },
  { id: "about", label: "About" },
];

export function SettingsView() {
  const section = useNavigationStore((s) => s.settingsSection);
  const setSettingsSection = useNavigationStore((s) => s.setSettingsSection);
  const setView = useNavigationStore((s) => s.setView);
  const preference = useThemeStore((s) => s.preference);
  const setPreference = useThemeStore((s) => s.setPreference);
  const startupView = useSettingsStore((s) => s.startupView);
  const setStartupView = useSettingsStore((s) => s.setStartupView);
  const showWelcomeBanner = useSettingsStore((s) => s.showWelcomeBanner);
  const setShowWelcomeBanner = useSettingsStore((s) => s.setShowWelcomeBanner);

  return (
    <>
      <Header
        title="Settings"
        description="Local preferences for WeivGraph"
        actions={
          <Button variant="outline" onClick={() => setView("home")}>
            Back to Home
          </Button>
        }
      />
      <SettingsLayout
        className="min-h-[calc(100%-3.5rem)]"
        nav={
          <div className="space-y-1">
            {SECTIONS.map((item) => (
              <SidebarItem
                key={item.id}
                active={section === item.id}
                onClick={() => setSettingsSection(item.id)}
              >
                {item.label}
              </SidebarItem>
            ))}
          </div>
        }
      >
        {section === "general" ? (
          <div className="space-y-6">
            <SectionHeader
              title="General"
              description="Application preferences for this device."
            />
            <Card>
              <CardHeader>
                <CardTitle>Startup</CardTitle>
                <CardDescription>
                  Choose what opens when WeivGraph launches.
                </CardDescription>
              </CardHeader>
              <CardContent className="space-y-4">
                <div className="flex flex-wrap gap-2">
                  <Button
                    variant={startupView === "home" ? "default" : "outline"}
                    onClick={() => setStartupView("home")}
                  >
                    Open Home
                  </Button>
                  <Button
                    variant={startupView === "last" ? "default" : "outline"}
                    onClick={() => setStartupView("last")}
                  >
                    Remember last view
                  </Button>
                </div>
                <div className="flex items-center justify-between gap-4">
                  <div>
                    <p className="text-sm font-medium">Show welcome banner</p>
                    <p className="text-meta">Appears on the Home dashboard.</p>
                  </div>
                  <Switch
                    checked={showWelcomeBanner}
                    onCheckedChange={setShowWelcomeBanner}
                    aria-label="Show welcome banner"
                  />
                </div>
              </CardContent>
            </Card>
          </div>
        ) : null}

        {section === "appearance" ? (
          <div className="space-y-6">
            <SectionHeader
              title="Appearance"
              description="Light, Dark, or follow macOS system appearance."
              action={<ThemeToggle />}
            />
            <Card>
              <CardContent className="flex flex-wrap gap-2 pt-6">
                {(["light", "dark", "system"] as const).map((value) => (
                  <Button
                    key={value}
                    variant={preference === value ? "default" : "outline"}
                    onClick={() => setPreference(value)}
                  >
                    {value[0]!.toUpperCase() + value.slice(1)}
                  </Button>
                ))}
              </CardContent>
            </Card>
          </div>
        ) : null}

        {section === "ai" ? <AiKeysPanel /> : null}

        {section === "storage" ? (
          <div className="space-y-6">
            <SectionHeader
              title="Data & Storage"
              description="WeivGraph is local-first."
            />
            <Card>
              <CardContent className="text-foreground-secondary space-y-3 pt-6 text-sm">
                <p>
                  Dashboard workspace cards stay on this device. Projects, graphs, and
                  sources are stored in the local SQLite database. API keys are saved only
                  through the Keychain commands and are not written here.
                </p>
                <p>No cloud sync is planned for the MVP.</p>
              </CardContent>
            </Card>
          </div>
        ) : null}

        {section === "about" ? (
          <div className="space-y-6">
            <SectionHeader title="About" />
            <Card>
              <CardHeader>
                <CardTitle>WeivGraph</CardTitle>
                <CardDescription>Version 0.1.0</CardDescription>
              </CardHeader>
              <CardContent className="text-foreground-secondary space-y-3 text-sm">
                <p>
                  AI-powered visual knowledge workspace for macOS. Transform thoughts,
                  screenshots, and documents into editable mind maps, trees, knowledge
                  graphs, and concept cards.
                </p>
                <Button variant="outline" onClick={() => setView("design-system")}>
                  Open design system showcase
                </Button>
              </CardContent>
            </Card>
          </div>
        ) : null}
      </SettingsLayout>
    </>
  );
}
