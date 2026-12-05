import { useAppInfo } from "@/hooks/use-app-info";

/** Smoke surface proving typed IPC + Zustand wiring (no product UI yet). */
export function FoundationStatus() {
  const { info, status, error } = useAppInfo();

  return (
    <section className="mx-auto flex w-full max-w-xl flex-1 flex-col justify-center gap-6 px-6 py-12">
      <div className="space-y-2">
        <h1 className="text-3xl font-semibold tracking-tight">Desktop host ready</h1>
        <p className="text-muted-foreground leading-relaxed">
          WeivGraph is bootstrapped with Tauri 2, React, TypeScript, Vite, and Tailwind.
          Graph editing, SQLite, and Gemini arrive in later phases.
        </p>
      </div>

      <div className="rounded-lg border border-border bg-card p-5 text-card-foreground shadow-sm">
        <h2 className="mb-3 text-sm font-medium uppercase tracking-wide text-muted-foreground">
          Host status
        </h2>
        {status === "loading" || status === "idle" ? (
          <p className="text-sm">Connecting to the native host…</p>
        ) : null}
        {status === "error" ? (
          <p className="text-sm text-destructive" role="alert">
            {error}
            <span className="mt-2 block text-muted-foreground">
              If you opened the Vite URL in a browser, Tauri IPC is unavailable — use{" "}
              <code className="rounded bg-muted px-1 py-0.5 text-xs">pnpm tauri:dev</code>
              .
            </span>
          </p>
        ) : null}
        {status === "ready" && info ? (
          <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 text-sm">
            <dt className="text-muted-foreground">Name</dt>
            <dd>{info.name}</dd>
            <dt className="text-muted-foreground">Version</dt>
            <dd>{info.version}</dd>
            <dt className="text-muted-foreground">Platform</dt>
            <dd>{info.platform}</dd>
          </dl>
        ) : null}
      </div>
    </section>
  );
}
