import * as React from "react";
import { Button, type ButtonProps } from "@/components/ui/button";
import { cn } from "@/lib/utils";

export type IconButtonProps = Omit<ButtonProps, "size" | "children"> & {
  label: string;
  children: React.ReactNode;
};

/** Accessible icon-only button requiring a visible label for screen readers. */
function IconButton({ label, className, children, ...props }: IconButtonProps) {
  return (
    <Button
      size="icon"
      aria-label={label}
      className={cn(className)}
      {...props}
    >
      {children}
      <span className="sr-only">{label}</span>
    </Button>
  );
}

export { IconButton };
