import type { ReactNode } from "react";

type AppShellProps = {
  children: ReactNode;
};

/** Minimal window chrome wrapper for the foundation shell. */
export function AppShell({ children }: AppShellProps) {
  return (
    <div className="flex min-h-full flex-col bg-background text-foreground">
      <header className="flex items-center justify-between border-b border-border px-6 py-4">
        <div className="flex items-baseline gap-3">
          <span className="text-lg font-semibold tracking-tight">WeivGraph</span>
          <span className="text-sm text-muted-foreground">Foundation</span>
        </div>
      </header>
      <main className="flex flex-1 flex-col">{children}</main>
    </div>
  );
}
