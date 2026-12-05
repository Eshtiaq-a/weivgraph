import type { ReactNode } from "react";
import { cn } from "@/lib/utils";

type HeaderProps = {
  title?: ReactNode;
  description?: ReactNode;
  actions?: ReactNode;
  className?: string;
};

export function Header({ title, description, actions, className }: HeaderProps) {
  return (
    <header
      className={cn(
        "flex min-h-14 items-center justify-between gap-4 border-b border-border bg-surface px-4 py-3 transition-theme sm:px-6",
        className,
      )}
    >
      <div className="min-w-0 space-y-0.5">
        {title ? <div className="truncate text-base font-semibold">{title}</div> : null}
        {description ? <div className="text-meta truncate">{description}</div> : null}
      </div>
      {actions ? <div className="flex shrink-0 items-center gap-2">{actions}</div> : null}
    </header>
  );
}
