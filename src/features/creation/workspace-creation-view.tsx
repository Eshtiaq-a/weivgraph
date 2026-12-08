import { FileText, ImageIcon, X } from "lucide-react";
import { toast } from "sonner";
import { ContentContainer } from "@/components/layout/content-container";
import { Header } from "@/components/layout/header";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { FileUpload } from "@/components/ui/file-upload";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group";
import { SectionHeader } from "@/components/ui/section-header";
import { Textarea } from "@/components/ui/textarea";
import {
  DOCUMENT_ACCEPT,
  IMAGE_ACCEPT,
  formatBytes,
  validateDocumentFile,
  validateImageFile,
} from "@/lib/files";
import {
  DETAIL_LEVEL_OPTIONS,
  VISUALIZATION_OPTIONS,
  type DetailLevel,
} from "@/types/workspace";
import { useNavigationStore } from "@/stores/navigation-store";
import {
  stageFileFromBrowser,
  useCreationStore,
} from "@/stores/creation-store";
import { useWorkspaceStore } from "@/stores/workspace-store";
import { cn } from "@/lib/utils";

export function WorkspaceCreationView() {
  const setView = useNavigationStore((s) => s.setView);
  const createWorkspace = useWorkspaceStore((s) => s.createWorkspace);

  const title = useCreationStore((s) => s.title);
  const thoughts = useCreationStore((s) => s.thoughts);
  const images = useCreationStore((s) => s.images);
  const documents = useCreationStore((s) => s.documents);
  const visualizationPreference = useCreationStore((s) => s.visualizationPreference);
  const detailLevel = useCreationStore((s) => s.detailLevel);
  const generationNotice = useCreationStore((s) => s.generationNotice);
  const setTitle = useCreationStore((s) => s.setTitle);
  const setThoughts = useCreationStore((s) => s.setThoughts);
  const setVisualizationPreference = useCreationStore((s) => s.setVisualizationPreference);
  const setDetailLevel = useCreationStore((s) => s.setDetailLevel);
  const addImages = useCreationStore((s) => s.addImages);
  const addDocuments = useCreationStore((s) => s.addDocuments);
  const removeImage = useCreationStore((s) => s.removeImage);
  const removeDocument = useCreationStore((s) => s.removeDocument);
  const prepareGenerationRequest = useCreationStore((s) => s.prepareGenerationRequest);
  const clearNotice = useCreationStore((s) => s.clearNotice);
  const reset = useCreationStore((s) => s.reset);

  function handleImages(fileList: FileList) {
    const staged = Array.from(fileList).map((file) => {
      const result = validateImageFile(file);
      if (!result.ok) {
        toast.error(result.message);
        return stageFileFromBrowser(file, "image", result.message);
      }
      return stageFileFromBrowser(file, "image");
    });
    addImages(staged.filter((f) => f.status === "ready"));
  }

  function handleDocuments(fileList: FileList) {
    const staged = Array.from(fileList).map((file) => {
      const result = validateDocumentFile(file);
      if (!result.ok) {
        toast.error(result.message);
        return stageFileFromBrowser(file, "document", result.message);
      }
      return stageFileFromBrowser(file, "document");
    });
    addDocuments(staged.filter((f) => f.status === "ready"));
  }

  function handleGenerate() {
    clearNotice();
    const prepared = prepareGenerationRequest();
    if (!prepared.ok) {
      toast.error(prepared.message);
      return;
    }

    const request = prepared.request;
    createWorkspace({
      title: request.workspaceTitle,
      description: request.textContent.slice(0, 160),
      visualizationPreference: request.visualizationPreference,
      detailLevel: request.detailLevel,
      sourceCount: request.metadata.sourceCount,
    });

    toast.message("Workspace saved locally", {
      description:
        "Generate Knowledge Map prepared a typed request, but Gemini is not connected yet.",
    });
  }

  return (
    <>
      <Header
        title="New Workspace"
        description="Capture inputs and choose how they should be structured"
        actions={
          <Button variant="outline" onClick={() => setView("home")}>
            Cancel
          </Button>
        }
      />
      <ContentContainer className="space-y-8 pb-16">
        <section className="space-y-3">
          <Label htmlFor="workspace-title">Workspace title</Label>
          <Input
            id="workspace-title"
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            placeholder="Optional — defaults from your first thoughts"
          />
        </section>

        <section className="space-y-4">
          <SectionHeader
            title="Write your thoughts"
            description="Dump rough notes. You do not need to organize them first."
          />
          <Textarea
            value={thoughts}
            onChange={(e) => setThoughts(e.target.value)}
            placeholder="Write anything you remember — meetings, ideas, fragments, questions…"
            className="min-h-40"
            aria-label="Thoughts editor"
          />
          <p className="text-meta">{thoughts.length.toLocaleString()} characters</p>
        </section>

        <div className="grid gap-6 lg:grid-cols-2">
          <section className="space-y-4">
            <SectionHeader
              title="Upload images"
              description="PNG, JPG, JPEG, WEBP. Previews stay local."
            />
            <FileUpload
              accept={IMAGE_ACCEPT}
              multiple
              label="Drop images here or browse"
              hint="Max 15 MB each"
              onFilesSelected={handleImages}
            />
            {images.length > 0 ? (
              <ul className="grid gap-3 sm:grid-cols-2">
                {images.map((file) => (
                  <li
                    key={file.id}
                    className="overflow-hidden rounded-lg border border-border bg-surface"
                  >
                    {file.previewUrl ? (
                      <img
                        src={file.previewUrl}
                        alt={file.name}
                        className="h-28 w-full object-cover"
                      />
                    ) : (
                      <div className="flex h-28 items-center justify-center bg-muted">
                        <ImageIcon className="size-5 text-muted-foreground" />
                      </div>
                    )}
                    <div className="flex items-start justify-between gap-2 p-3">
                      <div className="min-w-0">
                        <p className="truncate text-sm font-medium">{file.name}</p>
                        <p className="text-meta">{formatBytes(file.sizeBytes)}</p>
                      </div>
                      <Button
                        variant="ghost"
                        size="icon"
                        aria-label={`Remove ${file.name}`}
                        onClick={() => removeImage(file.id)}
                      >
                        <X className="size-4" />
                      </Button>
                    </div>
                  </li>
                ))}
              </ul>
            ) : null}
          </section>

          <section className="space-y-4">
            <SectionHeader
              title="Upload documents"
              description="PDF and DOCX selection only — extraction comes later."
            />
            <FileUpload
              accept={DOCUMENT_ACCEPT}
              multiple
              label="Drop documents here or browse"
              hint="Max 25 MB each · not processed yet"
              onFilesSelected={handleDocuments}
            />
            {documents.length > 0 ? (
              <ul className="space-y-2">
                {documents.map((file) => (
                  <li
                    key={file.id}
                    className="flex items-center justify-between gap-3 rounded-lg border border-border bg-surface px-3 py-2"
                  >
                    <div className="flex min-w-0 items-center gap-3">
                      <FileText className="size-4 shrink-0 text-muted-foreground" />
                      <div className="min-w-0">
                        <p className="truncate text-sm font-medium">{file.name}</p>
                        <p className="text-meta">
                          {file.name.toLowerCase().endsWith(".pdf") ? "PDF" : "DOCX"} ·{" "}
                          {formatBytes(file.sizeBytes)} · selected
                        </p>
                      </div>
                    </div>
                    <Button
                      variant="ghost"
                      size="icon"
                      aria-label={`Remove ${file.name}`}
                      onClick={() => removeDocument(file.id)}
                    >
                      <X className="size-4" />
                    </Button>
                  </li>
                ))}
              </ul>
            ) : null}
          </section>
        </div>

        <section className="space-y-4">
          <SectionHeader
            title="Visualization preference"
            description="You can change this later without losing your inputs."
          />
          <div className="grid gap-3 md:grid-cols-2 xl:grid-cols-3">
            {VISUALIZATION_OPTIONS.map((option) => (
              <button
                key={option.value}
                type="button"
                onClick={() => setVisualizationPreference(option.value)}
                className={cn(
                  "rounded-lg border border-border bg-surface p-4 text-left transition-theme hover:border-border-strong focus-visible:ring-2 focus-visible:ring-ring",
                  visualizationPreference === option.value &&
                    "border-primary bg-accent/40 ring-1 ring-primary",
                )}
              >
                <p className="font-medium">{option.label}</p>
                <p className="text-small mt-1">{option.description}</p>
              </button>
            ))}
          </div>
        </section>

        <section className="space-y-4">
          <SectionHeader title="Detail level" description="Balanced is the default." />
          <RadioGroup
            value={detailLevel}
            onValueChange={(value) => setDetailLevel(value as DetailLevel)}
            className="grid gap-3 md:grid-cols-3"
          >
            {DETAIL_LEVEL_OPTIONS.map((option) => (
              <Label
                key={option.value}
                htmlFor={`detail-${option.value}`}
                className={cn(
                  "flex cursor-pointer flex-col gap-2 rounded-lg border border-border bg-surface p-4 font-normal transition-theme hover:border-border-strong",
                  detailLevel === option.value && "border-primary ring-1 ring-primary",
                )}
              >
                <div className="flex items-center gap-2">
                  <RadioGroupItem value={option.value} id={`detail-${option.value}`} />
                  <span className="font-medium">{option.label}</span>
                  {option.value === "balanced" ? (
                    <Badge variant="secondary">Default</Badge>
                  ) : null}
                </div>
                <span className="text-small">{option.description}</span>
              </Label>
            ))}
          </RadioGroup>
        </section>

        {generationNotice ? (
          <Alert>
            <AlertTitle>Generation not connected</AlertTitle>
            <AlertDescription>{generationNotice}</AlertDescription>
          </Alert>
        ) : null}

        <Card>
          <CardHeader>
            <CardTitle>Generate Knowledge Map</CardTitle>
            <CardDescription>
              Validates inputs and prepares a typed generation request. Gemini is not
              called in this phase.
            </CardDescription>
          </CardHeader>
          <CardContent className="flex flex-wrap gap-3">
            <Button onClick={handleGenerate}>Generate Knowledge Map</Button>
            <Button
              variant="outline"
              onClick={() => {
                reset();
                toast.message("Draft cleared");
              }}
            >
              Clear draft
            </Button>
            <p className="text-meta w-full">
              Preference:{" "}
              {
                VISUALIZATION_OPTIONS.find((o) => o.value === visualizationPreference)
                  ?.label
              }{" "}
              · Detail: {detailLevel} · Files: {images.length + documents.length}
            </p>
          </CardContent>
        </Card>
      </ContentContainer>
    </>
  );
}
