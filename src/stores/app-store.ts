import { create } from "zustand";
import type { AppInfo } from "@/types/ipc";

type AppStore = {
  info: AppInfo | null;
  status: "idle" | "loading" | "ready" | "error";
  error: string | null;
  setLoading: () => void;
  setReady: (info: AppInfo) => void;
  setError: (message: string) => void;
};

/** Ephemeral UI/host status — not a persistence layer. */
export const useAppStore = create<AppStore>((set) => ({
  info: null,
  status: "idle",
  error: null,
  setLoading: () => set({ status: "loading", error: null }),
  setReady: (info) => set({ info, status: "ready", error: null }),
  setError: (message) => set({ status: "error", error: message, info: null }),
}));
