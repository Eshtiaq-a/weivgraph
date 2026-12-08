import type { ReactNode } from "react";
import { render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { WeivGraphError } from "@/contracts/errors";
import { AppErrorBoundary } from "./error-boundary";

function Boom(): ReactNode {
  throw new WeivGraphError({
    code: "invariant",
    message: "Shell fixture failed",
    details: null,
  });
}

describe("AppErrorBoundary", () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("renders children", () => {
    render(
      <AppErrorBoundary>
        <span>ok</span>
      </AppErrorBoundary>,
    );
    expect(screen.getByText("ok")).toBeInTheDocument();
  });

  it("shows the shared error code when a child throws", () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    render(
      <AppErrorBoundary>
        <Boom />
      </AppErrorBoundary>,
    );
    expect(screen.getByText("Shell fixture failed")).toBeInTheDocument();
    expect(screen.getByText("Error code: invariant")).toBeInTheDocument();
  });
});
