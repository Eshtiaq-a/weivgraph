import { useEffect } from "react";
import { fetchAppInfo } from "@/services/tauri";
import { useAppStore } from "@/stores/app-store";

/** Load host identity once via the typed IPC service. */
export function useAppInfo() {
  const info = useAppStore((s) => s.info);
  const status = useAppStore((s) => s.status);
  const error = useAppStore((s) => s.error);
  const setLoading = useAppStore((s) => s.setLoading);
  const setReady = useAppStore((s) => s.setReady);
  const setError = useAppStore((s) => s.setError);

  useEffect(() => {
    let cancelled = false;

    async function load() {
      setLoading();
      try {
        const next = await fetchAppInfo();
        if (!cancelled) {
          setReady(next);
        }
      } catch (err) {
        if (!cancelled) {
          const message =
            err instanceof Error ? err.message : "Failed to reach the WeivGraph host.";
          setError(message);
        }
      }
    }

    void load();
    return () => {
      cancelled = true;
    };
  }, [setError, setLoading, setReady]);

  return { info, status, error };
}
