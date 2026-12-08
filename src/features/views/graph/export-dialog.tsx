import { useEffect, useState, type FormEvent } from "react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group";
import { api, errorMessage, isTauri } from "@/services/api";
import { downloadImageFile } from "./download-image";
import {
  graphImageExportService,
  type GraphImageExportService,
  type ImageExportBackground,
  type ImageExportFile,
  type ImageExportFormat,
  type ImageExportScope,
  type ScreenGraph,
} from "./image-export";

const MAX_PADDING = 240;

type GraphExportDialogProps = {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  capture: () => ScreenGraph | null;
  service?: GraphImageExportService;
  save?: (file: ImageExportFile) => void;
};

export function GraphExportDialog({
  open,
  onOpenChange,
  capture,
  service = graphImageExportService,
  save,
}: GraphExportDialogProps) {
  const [format, setFormat] = useState<ImageExportFormat>("svg");
  const [scope, setScope] = useState<ImageExportScope>("full");
  const [background, setBackground] = useState<ImageExportBackground>("light");
  const [paddingText, setPaddingText] = useState("32");
  const [error, setError] = useState<string | null>(null);
  const [saved, setSaved] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (open) {
      setError(null);
      setSaved(null);
    }
  }, [open]);

  async function onExport(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setError(null);
    setSaved(null);
    const graph = capture();
    if (!graph) {
      setError("The graph is not on screen yet.");
      return;
    }
    const padding = Number(paddingText);
    if (!Number.isInteger(padding) || padding < 0 || padding > MAX_PADDING) {
      setError(`Padding must be a whole number from 0 to ${MAX_PADDING}.`);
      return;
    }
    setBusy(true);
    try {
      const file = await service.exportImage(graph, {
        format,
        scope,
        background,
        padding,
      });
      if (file.bytes.byteLength === 0) {
        setError("Export did not produce a file.");
        return;
      }
      if (!save && isTauri()) {
        const res = await api.saveImage(file.filename, format, bytesToBase64(file.bytes));
        if (!res.saved) {
          setSaved("Export cancelled.");
          return;
        }
        setSaved(
          `Saved ${res.path ?? file.filename} (${file.width}×${file.height}).`,
        );
      } else {
        (save ?? downloadImageFile)(file);
        setSaved(`Downloaded ${file.filename} (${file.width}×${file.height}).`);
      }
    } catch (caught) {
      setError(errorMessage(caught));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Export graph</DialogTitle>
          <DialogDescription>
            Save the graph that is on screen as SVG or PNG.
          </DialogDescription>
        </DialogHeader>
        <form className="grid gap-4" onSubmit={(event) => void onExport(event)}>
          <Choice
            legend="Format"
            name="export-format"
            value={format}
            onChange={setFormat}
            options={[
              ["svg", "SVG"],
              ["png", "PNG"],
            ]}
          />
          <Choice
            legend="Scope"
            name="export-scope"
            value={scope}
            onChange={setScope}
            options={[
              ["full", "Full graph"],
              ["selection", "Selected nodes"],
            ]}
          />
          <Choice
            legend="Background"
            name="export-background"
            value={background}
            onChange={setBackground}
            options={[
              ["light", "Light"],
              ["dark", "Dark"],
              ["transparent", "Transparent"],
            ]}
          />
          <div className="grid gap-2">
            <Label htmlFor="export-padding">Padding</Label>
            <Input
              id="export-padding"
              type="number"
              min={0}
              max={MAX_PADDING}
              step={1}
              value={paddingText}
              onChange={(event) => setPaddingText(event.target.value)}
            />
          </div>
          {error ? (
            <p role="alert" className="text-small text-destructive">
              {error}
            </p>
          ) : null}
          {saved ? (
            <p role="status" className="text-small text-foreground-secondary">
              {saved}
            </p>
          ) : null}
          <DialogFooter>
            <Button type="submit" disabled={busy}>
              {busy ? "Exporting…" : "Export"}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}

function Choice<T extends string>({
  legend,
  name,
  value,
  onChange,
  options,
}: {
  legend: string;
  name: string;
  value: T;
  onChange: (value: T) => void;
  options: readonly (readonly [T, string])[];
}) {
  return (
    <fieldset className="grid gap-2">
      <legend className="text-foreground text-sm font-medium">{legend}</legend>
      <RadioGroup
        value={value}
        onValueChange={(next) => {
          const match = options.find(([option]) => option === next);
          if (match) {
            onChange(match[0]);
          }
        }}
        className="grid gap-2 sm:grid-cols-3"
      >
        {options.map(([option, label]) => {
          const id = `${name}-${option}`;
          return (
            <div key={option} className="flex items-center gap-2">
              <RadioGroupItem value={option} id={id} />
              <Label htmlFor={id}>{label}</Label>
            </div>
          );
        })}
      </RadioGroup>
    </fieldset>
  );
}

function bytesToBase64(bytes: Uint8Array): string {
  let binary = "";
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunk));
  }
  return btoa(binary);
}
