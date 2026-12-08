import { Component, type ErrorInfo, type ReactNode } from "react";
import { WeivGraphError } from "@/contracts/errors";

type AppErrorBoundaryProps = {
  children: ReactNode;
};

type AppErrorBoundaryState = {
  error: Error | null;
};

/** Last-resort shell boundary. Product screens own their own empty and error states. */
export class AppErrorBoundary extends Component<
  AppErrorBoundaryProps,
  AppErrorBoundaryState
> {
  state: AppErrorBoundaryState = { error: null };

  static getDerivedStateFromError(error: Error): AppErrorBoundaryState {
    return { error };
  }

  componentDidCatch(error: Error, info: ErrorInfo): void {
    console.error("WeivGraph shell error", error, info.componentStack);
  }

  render() {
    const { error } = this.state;
    if (!error) {
      return this.props.children;
    }

    const code = error instanceof WeivGraphError ? error.code : "internal";
    return (
      <div className="bg-background text-foreground flex min-h-screen items-center justify-center p-8">
        <div className="max-w-md space-y-2">
          <h1 className="text-section">Something went wrong</h1>
          <p className="text-body text-muted-foreground">{error.message}</p>
          <p className="text-meta">Error code: {code}</p>
        </div>
      </div>
    );
  }
}
