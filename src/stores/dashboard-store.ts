import { create } from "zustand";
import type { WorkspaceSort } from "@/lib/workspaces";

type DashboardStore = {
  searchQuery: string;
  sort: WorkspaceSort;
  setSearchQuery: (query: string) => void;
  setSort: (sort: WorkspaceSort) => void;
};

export const useDashboardStore = create<DashboardStore>((set) => ({
  searchQuery: "",
  sort: "modified",
  setSearchQuery: (searchQuery) => set({ searchQuery }),
  setSort: (sort) => set({ sort }),
}));
