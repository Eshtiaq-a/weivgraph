import type { ReactNode } from "react";
import { ScrollArea } from "@/components/ui/scroll-area";
import { cn } from "@/lib/utils";

type SidebarProps = {
  children: ReactNode;
  footer?: ReactNode;
  className?: string;
  widthClassName?: string;
};

export function Sidebar({
  children,
  footer,
  className,
  widthClassName = "w-60",
}: SidebarProps) {
  return (
    <aside
      className={cn(
        "flex h-full shrink-0 flex-col border-r border-border bg-sidebar transition-theme",
        widthClassName,
        className,
      )}
    >
      <ScrollArea className="flex-1 px-3 py-4">{children}</ScrollArea>
      {footer ? (
        <div className="border-t border-border px-3 py-3">{footer}</div>
      ) : null}
    </aside>
  );
}

type SidebarSectionProps = {
  title?: string;
  children: ReactNode;
  className?: string;
};

export function SidebarSection({ title, children, className }: SidebarSectionProps) {
  return (
    <div className={cn("mb-4 space-y-1", className)}>
      {title ? <p className="text-label px-2 pb-1">{title}</p> : null}
      {children}
    </div>
  );
}

type SidebarItemProps = React.ComponentProps<"button"> & {
  active?: boolean;
};

export function SidebarItem({ className, active, ...props }: SidebarItemProps) {
  return (
    <button
      type="button"
      className={cn(
        "flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-sm transition-theme hover:bg-muted focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring",
        active ? "bg-accent text-accent-foreground" : "text-foreground-secondary",
        className,
      )}
      {...props}
    />
  );
}
