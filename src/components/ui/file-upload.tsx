import { Upload } from "lucide-react";
import * as React from "react";
import { cn } from "@/lib/utils";

type FileUploadProps = {
  accept?: string;
  multiple?: boolean;
  disabled?: boolean;
  label?: string;
  hint?: string;
  onFilesSelected?: (files: FileList) => void;
  className?: string;
};

function FileUpload({
  accept,
  multiple,
  disabled,
  label = "Drop files here or browse",
  hint,
  onFilesSelected,
  className,
}: FileUploadProps) {
  const inputRef = React.useRef<HTMLInputElement>(null);
  const [dragging, setDragging] = React.useState(false);

  function handleFiles(files: FileList | null) {
    if (!files || files.length === 0 || disabled) {
      return;
    }
    onFilesSelected?.(files);
  }

  return (
    <div
      role="button"
      tabIndex={disabled ? -1 : 0}
      aria-disabled={disabled}
      className={cn(
        "flex cursor-pointer flex-col items-center justify-center gap-2 rounded-lg border border-dashed border-border bg-surface-secondary/50 px-6 py-10 text-center transition-theme focus-visible:ring-2 focus-visible:ring-ring",
        dragging && "border-primary bg-accent/40",
        disabled && "cursor-not-allowed opacity-50",
        className,
      )}
      onClick={() => !disabled && inputRef.current?.click()}
      onKeyDown={(event) => {
        if (disabled) return;
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          inputRef.current?.click();
        }
      }}
      onDragEnter={(event) => {
        event.preventDefault();
        if (!disabled) setDragging(true);
      }}
      onDragOver={(event) => event.preventDefault()}
      onDragLeave={() => setDragging(false)}
      onDrop={(event) => {
        event.preventDefault();
        setDragging(false);
        handleFiles(event.dataTransfer.files);
      }}
    >
      <Upload className="size-5 text-muted-foreground" aria-hidden />
      <div className="space-y-1">
        <p className="text-sm font-medium text-foreground">{label}</p>
        {hint ? <p className="text-meta">{hint}</p> : null}
      </div>
      <input
        ref={inputRef}
        type="file"
        className="sr-only"
        accept={accept}
        multiple={multiple}
        disabled={disabled}
        onChange={(event) => handleFiles(event.target.files)}
      />
    </div>
  );
}

export { FileUpload };
