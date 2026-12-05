import type { ReactNode } from "react";
import { cn } from "@/lib/utils";

type AppShellProps = {
  sidebar?: ReactNode;
  header?: ReactNode;
  children: ReactNode;
  className?: string;
};

/** Primary application chrome: optional sidebar + header + content. */
export function AppShell({ sidebar, header, children, className }: AppShellProps) {
  return (
    <div className={cn("flex h-full min-h-0 bg-background text-foreground", className)}>
      {sidebar}
      <div className="flex min-w-0 flex-1 flex-col">
        {header}
        <div className="min-h-0 flex-1 overflow-auto">{children}</div>
      </div>
    </div>
  );
}
