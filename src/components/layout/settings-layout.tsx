import type { ReactNode } from "react";
import { cn } from "@/lib/utils";

type SettingsLayoutProps = {
  nav: ReactNode;
  children: ReactNode;
  className?: string;
};

export function SettingsLayout({ nav, children, className }: SettingsLayoutProps) {
  return (
    <div
      className={cn(
        "grid h-full min-h-0 gap-0 md:grid-cols-[14rem_minmax(0,1fr)]",
        className,
      )}
    >
      <aside className="border-b border-border bg-sidebar p-4 md:border-r md:border-b-0">
        {nav}
      </aside>
      <div className="min-h-0 overflow-auto p-4 sm:p-6">{children}</div>
    </div>
  );
}
