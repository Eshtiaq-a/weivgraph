import { Toaster as Sonner, type ToasterProps } from "sonner";
import { useThemeStore } from "@/stores/theme-store";

function Toaster(props: ToasterProps) {
  const resolved = useThemeStore((s) => s.resolved);

  return (
    <Sonner
      theme={resolved}
      className="toaster group"
      toastOptions={{
        classNames: {
          toast:
            "group toast border-border bg-surface-elevated text-foreground shadow-elevated",
          description: "text-foreground-secondary",
          actionButton: "bg-primary text-primary-foreground",
          cancelButton: "bg-muted text-muted-foreground",
        },
      }}
      {...props}
    />
  );
}

export { Toaster };
