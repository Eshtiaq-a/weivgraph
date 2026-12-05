import type { ReactNode } from "react";
import { cn } from "@/lib/utils";

type ContentContainerProps = {
  children: ReactNode;
  className?: string;
  size?: "md" | "lg" | "full";
};

export function ContentContainer({
  children,
  className,
  size = "lg",
}: ContentContainerProps) {
  return (
    <div
      className={cn(
        "mx-auto w-full px-4 py-6 sm:px-6",
        size === "md" && "max-w-3xl",
        size === "lg" && "max-w-5xl",
        size === "full" && "max-w-none",
        className,
      )}
    >
      {children}
    </div>
  );
}
