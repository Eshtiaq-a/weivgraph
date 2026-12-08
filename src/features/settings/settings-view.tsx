import { Header } from "@/components/layout/header";
import { SettingsLayout } from "@/components/layout/settings-layout";
import { ThemeToggle } from "@/components/theme/theme-toggle";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { SectionHeader } from "@/components/ui/section-header";
import { SidebarItem } from "@/components/layout/sidebar";
import { Switch } from "@/components/ui/switch";
import {
  useNavigationStore,
  type SettingsSection,
} from "@/stores/navigation-store";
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
  const geminiKeyConfigured = useSettingsStore((s) => s.geminiKeyConfigured);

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
                <CardDescription>Choose what opens when WeivGraph launches.</CardDescription>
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

        {section === "ai" ? (
          <div className="space-y-6">
            <SectionHeader
              title="AI Provider"
              description="Google Gemini will power knowledge map generation."
            />
            <Alert>
              <AlertTitle>Credentials not stored yet</AlertTitle>
              <AlertDescription>
                Keychain-backed Gemini configuration arrives in a later phase. This
                screen is a UI placeholder only.
              </AlertDescription>
            </Alert>
            <Card>
              <CardHeader>
                <CardTitle>Google Gemini</CardTitle>
                <CardDescription>
                  Status:{" "}
                  <Badge variant={geminiKeyConfigured ? "success" : "secondary"}>
                    {geminiKeyConfigured ? "Configured" : "Not configured"}
                  </Badge>
                </CardDescription>
              </CardHeader>
              <CardContent className="space-y-3">
                <div className="space-y-1.5">
                  <Label htmlFor="gemini-key">API key</Label>
                  <Input
                    id="gemini-key"
                    type="password"
                    placeholder="Paste key later — not saved in this phase"
                    disabled
                  />
                </div>
                <div className="flex flex-wrap gap-2">
                  <Button disabled>Save to Keychain</Button>
                  <Button variant="outline" disabled>
                    Test connection
                  </Button>
                </div>
              </CardContent>
            </Card>
          </div>
        ) : null}

        {section === "storage" ? (
          <div className="space-y-6">
            <SectionHeader
              title="Data & Storage"
              description="WeivGraph is local-first."
            />
            <Card>
              <CardContent className="space-y-3 pt-6 text-sm text-foreground-secondary">
                <p>
                  Workspace metadata for this phase is stored in browser/local app
                  storage on this device. SQLite project files will live in the Tauri
                  app data directory in a later phase.
                </p>
                <p>
                  Backup and export controls will appear here once persistence is
                  implemented. No cloud sync is planned for the MVP.
                </p>
                <Button variant="outline" disabled>
                  Choose backup folder
                </Button>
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
              <CardContent className="space-y-3 text-sm text-foreground-secondary">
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
