import {
  AlertCircle,
  Files,
  FolderOpen,
  Info,
  MoreHorizontal,
  Plus,
  Settings,
} from "lucide-react";
import { toast } from "sonner";
import { ThemeToggle } from "@/components/theme/theme-toggle";
import { AppShell } from "@/components/layout/app-shell";
import { ContentContainer } from "@/components/layout/content-container";
import { Header } from "@/components/layout/header";
import { SettingsLayout } from "@/components/layout/settings-layout";
import {
  Sidebar,
  SidebarItem,
  SidebarSection,
} from "@/components/layout/sidebar";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@/components/ui/alert-dialog";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import {
  Breadcrumb,
  BreadcrumbItem,
  BreadcrumbLink,
  BreadcrumbList,
  BreadcrumbPage,
  BreadcrumbSeparator,
} from "@/components/ui/breadcrumb";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Checkbox } from "@/components/ui/checkbox";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuTrigger,
} from "@/components/ui/context-menu";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { EmptyState } from "@/components/ui/empty-state";
import { FileUpload } from "@/components/ui/file-upload";
import { IconButton } from "@/components/ui/icon-button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Progress } from "@/components/ui/progress";
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group";
import {
  ResizableHandle,
  ResizablePanel,
  ResizablePanelGroup,
} from "@/components/ui/resizable";
import { SearchInput } from "@/components/ui/search-input";
import { SectionHeader } from "@/components/ui/section-header";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Separator } from "@/components/ui/separator";
import { Skeleton } from "@/components/ui/skeleton";
import { Spinner } from "@/components/ui/spinner";
import { Switch } from "@/components/ui/switch";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Textarea } from "@/components/ui/textarea";
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { useThemeStore } from "@/stores/theme-store";

export function DesignSystemShowcase() {
  const preference = useThemeStore((s) => s.preference);
  const resolved = useThemeStore((s) => s.resolved);

  return (
    <TooltipProvider delayDuration={200}>
      <AppShell
        sidebar={
          <Sidebar
            footer={
              <SidebarItem>
                <Settings className="size-4" />
                Settings
              </SidebarItem>
            }
          >
            <div className="mb-4 px-2">
              <p className="text-base font-semibold tracking-tight">WeivGraph</p>
              <p className="text-meta">Design system</p>
            </div>
            <SidebarSection title="Navigate">
              <SidebarItem active>
                <FolderOpen className="size-4" />
                Showcase
              </SidebarItem>
              <SidebarItem>
                <Files className="size-4" />
                Components
              </SidebarItem>
            </SidebarSection>
          </Sidebar>
        }
        header={
          <Header
            title="Design system"
            description={`Theme preference: ${preference} · resolved: ${resolved}`}
            actions={<ThemeToggle />}
          />
        }
      >
        <ContentContainer className="space-y-10 pb-16">
          <div className="space-y-3">
            <Breadcrumb>
              <BreadcrumbList>
                <BreadcrumbItem>
                  <BreadcrumbLink href="#">WeivGraph</BreadcrumbLink>
                </BreadcrumbItem>
                <BreadcrumbSeparator />
                <BreadcrumbItem>
                  <BreadcrumbPage>Design system</BreadcrumbPage>
                </BreadcrumbItem>
              </BreadcrumbList>
            </Breadcrumb>
            <h1 className="text-display">Visual foundation</h1>
            <p className="max-w-2xl text-base text-foreground-secondary">
              Tokens, themes, and reusable primitives for a calm macOS knowledge workspace.
              Dashboard and graph surfaces come later — this page is for reviewing the system.
            </p>
          </div>

          <section className="space-y-4">
            <SectionHeader
              title="Actions & forms"
              description="Primary controls using semantic tokens."
              action={
                <Button
                  size="sm"
                  onClick={() => toast.success("Toast ready", { description: "Notification layer works." })}
                >
                  Show toast
                </Button>
              }
            />
            <Card>
              <CardContent className="flex flex-wrap items-center gap-3 pt-5">
                <Button>
                  <Plus className="size-4" />
                  Primary
                </Button>
                <Button variant="secondary">Secondary</Button>
                <Button variant="outline">Outline</Button>
                <Button variant="ghost">Ghost</Button>
                <Button variant="destructive">Destructive</Button>
                <Button disabled>Disabled</Button>
                <IconButton label="More options">
                  <MoreHorizontal />
                </IconButton>
                <Tooltip>
                  <TooltipTrigger asChild>
                    <Button variant="outline" size="sm">
                      Hover tip
                    </Button>
                  </TooltipTrigger>
                  <TooltipContent>Keyboard-friendly tooltip</TooltipContent>
                </Tooltip>
              </CardContent>
            </Card>

            <div className="grid gap-4 md:grid-cols-2">
              <Card>
                <CardHeader>
                  <CardTitle>Inputs</CardTitle>
                  <CardDescription>Text fields and search.</CardDescription>
                </CardHeader>
                <CardContent className="space-y-3">
                  <div className="space-y-1.5">
                    <Label htmlFor="name">Workspace name</Label>
                    <Input id="name" placeholder="Research notes" />
                  </div>
                  <SearchInput placeholder="Search components…" aria-label="Search components" />
                  <Textarea placeholder="Write a thought…" />
                </CardContent>
              </Card>

              <Card>
                <CardHeader>
                  <CardTitle>Choices</CardTitle>
                  <CardDescription>Selection controls.</CardDescription>
                </CardHeader>
                <CardContent className="space-y-4">
                  <div className="flex items-center gap-2">
                    <Checkbox id="remember" defaultChecked />
                    <Label htmlFor="remember">Remember preference</Label>
                  </div>
                  <div className="flex items-center justify-between gap-4">
                    <Label htmlFor="autosave">Autosave</Label>
                    <Switch id="autosave" defaultChecked />
                  </div>
                  <RadioGroup defaultValue="balanced" className="gap-2">
                    <div className="flex items-center gap-2">
                      <RadioGroupItem value="simple" id="simple" />
                      <Label htmlFor="simple">Simple</Label>
                    </div>
                    <div className="flex items-center gap-2">
                      <RadioGroupItem value="balanced" id="balanced" />
                      <Label htmlFor="balanced">Balanced</Label>
                    </div>
                  </RadioGroup>
                  <Select defaultValue="mind-map">
                    <SelectTrigger aria-label="Visualization">
                      <SelectValue placeholder="Visualization" />
                    </SelectTrigger>
                    <SelectContent>
                      <SelectItem value="mind-map">Mind Map</SelectItem>
                      <SelectItem value="tree">Hierarchical Tree</SelectItem>
                      <SelectItem value="graph">Knowledge Graph</SelectItem>
                      <SelectItem value="cards">Concept Cards</SelectItem>
                    </SelectContent>
                  </Select>
                </CardContent>
              </Card>
            </div>
          </section>

          <section className="space-y-4">
            <SectionHeader title="Feedback" description="Alerts, progress, empty and loading states." />
            <div className="grid gap-4 md:grid-cols-2">
              <Alert>
                <Info className="size-4" />
                <AlertTitle>Local-first</AlertTitle>
                <AlertDescription>Projects stay on your Mac by default.</AlertDescription>
              </Alert>
              <Alert variant="destructive">
                <AlertCircle className="size-4" />
                <AlertTitle>Missing API key</AlertTitle>
                <AlertDescription>Configure Gemini in Settings later.</AlertDescription>
              </Alert>
              <div className="space-y-3 rounded-lg border border-border bg-surface p-4">
                <div className="flex items-center justify-between">
                  <span className="text-sm">Import progress</span>
                  <Spinner />
                </div>
                <Progress value={64} />
                <div className="flex gap-2">
                  <Badge>Default</Badge>
                  <Badge variant="secondary">Secondary</Badge>
                  <Badge variant="outline">Outline</Badge>
                  <Badge variant="success">Success</Badge>
                </div>
                <Skeleton className="h-4 w-2/3" />
                <Skeleton className="h-4 w-1/2" />
              </div>
              <EmptyState
                icon={FolderOpen}
                title="No workspaces yet"
                description="Creation flows arrive in the next product phase."
                action={<Button size="sm">New workspace</Button>}
              />
            </div>
          </section>

          <section className="space-y-4">
            <SectionHeader title="Overlays & menus" />
            <Card>
              <CardContent className="flex flex-wrap gap-3 pt-5">
                <Dialog>
                  <DialogTrigger asChild>
                    <Button variant="outline">Open dialog</Button>
                  </DialogTrigger>
                  <DialogContent>
                    <DialogHeader>
                      <DialogTitle>Confirm layout</DialogTitle>
                      <DialogDescription>
                        Dialogs inherit the active theme and trap focus.
                      </DialogDescription>
                    </DialogHeader>
                    <DialogFooter>
                      <Button variant="outline">Cancel</Button>
                      <Button>Continue</Button>
                    </DialogFooter>
                  </DialogContent>
                </Dialog>

                <AlertDialog>
                  <AlertDialogTrigger asChild>
                    <Button variant="destructive">Confirm delete</Button>
                  </AlertDialogTrigger>
                  <AlertDialogContent>
                    <AlertDialogHeader>
                      <AlertDialogTitle>Delete sample?</AlertDialogTitle>
                      <AlertDialogDescription>
                        Confirmation dialogs require an explicit action.
                      </AlertDialogDescription>
                    </AlertDialogHeader>
                    <AlertDialogFooter>
                      <AlertDialogCancel>Cancel</AlertDialogCancel>
                      <AlertDialogAction>Delete</AlertDialogAction>
                    </AlertDialogFooter>
                  </AlertDialogContent>
                </AlertDialog>

                <DropdownMenu>
                  <DropdownMenuTrigger asChild>
                    <Button variant="outline">Dropdown</Button>
                  </DropdownMenuTrigger>
                  <DropdownMenuContent>
                    <DropdownMenuItem>Open</DropdownMenuItem>
                    <DropdownMenuItem>Duplicate</DropdownMenuItem>
                    <DropdownMenuItem>Archive</DropdownMenuItem>
                  </DropdownMenuContent>
                </DropdownMenu>

                <ContextMenu>
                  <ContextMenuTrigger className="rounded-md border border-dashed border-border px-4 py-2 text-sm">
                    Right-click me
                  </ContextMenuTrigger>
                  <ContextMenuContent>
                    <ContextMenuItem>Inspect</ContextMenuItem>
                    <ContextMenuItem>Copy</ContextMenuItem>
                  </ContextMenuContent>
                </ContextMenu>
              </CardContent>
            </Card>
          </section>

          <section className="space-y-4">
            <SectionHeader title="Tabs, upload & panels" />
            <Tabs defaultValue="tokens">
              <TabsList>
                <TabsTrigger value="tokens">Tokens</TabsTrigger>
                <TabsTrigger value="upload">Upload</TabsTrigger>
                <TabsTrigger value="panels">Panels</TabsTrigger>
                <TabsTrigger value="settings">Settings layout</TabsTrigger>
              </TabsList>
              <TabsContent value="tokens" className="space-y-3">
                <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
                  {[
                    ["background", "bg-background"],
                    ["sidebar", "bg-sidebar"],
                    ["surface", "bg-surface"],
                    ["primary", "bg-primary"],
                  ].map(([name, cls]) => (
                    <div key={name} className="space-y-2">
                      <div className={`h-16 rounded-md border border-border ${cls}`} />
                      <p className="text-meta">{name}</p>
                    </div>
                  ))}
                </div>
              </TabsContent>
              <TabsContent value="upload">
                <FileUpload
                  accept=".png,.jpg,.jpeg,.webp,.pdf,.docx"
                  multiple
                  hint="PNG, JPG, WEBP, PDF, DOCX"
                  onFilesSelected={() => toast.message("Files selected (UI only)")}
                />
              </TabsContent>
              <TabsContent value="panels" className="h-48 overflow-hidden rounded-lg border border-border">
                <ResizablePanelGroup orientation="horizontal">
                  <ResizablePanel defaultSize={40} minSize={20} className="bg-sidebar p-3 text-sm">
                    Sidebar pane
                  </ResizablePanel>
                  <ResizableHandle withHandle />
                  <ResizablePanel defaultSize={60} minSize={30} className="bg-surface p-3 text-sm">
                    Content pane
                  </ResizablePanel>
                </ResizablePanelGroup>
              </TabsContent>
              <TabsContent value="settings" className="overflow-hidden rounded-lg border border-border">
                <SettingsLayout
                  className="min-h-48"
                  nav={
                    <div className="space-y-1">
                      <SidebarItem active>Appearance</SidebarItem>
                      <SidebarItem>AI provider</SidebarItem>
                      <SidebarItem>Storage</SidebarItem>
                    </div>
                  }
                >
                  <SectionHeader
                    title="Appearance"
                    description="Light, Dark, or System — persisted locally."
                    action={<ThemeToggle />}
                  />
                </SettingsLayout>
              </TabsContent>
            </Tabs>
          </section>

          <Separator />
          <p className="text-meta">
            WeivGraph design system · no Gemini, SQLite, or graph editor in this phase.
          </p>
        </ContentContainer>
      </AppShell>
    </TooltipProvider>
  );
}
