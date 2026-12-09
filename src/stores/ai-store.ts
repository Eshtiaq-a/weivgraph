import { create } from "zustand";
import type { z } from "zod";
import type { AiProviderId } from "@/contracts/ai";
import type {
  AiAssistRequest,
  AiGenerateRequest,
  AiProposalOutcome,
  AssistAction,
  ResultProviderId,
} from "@/contracts/assist";
import type { aiSettingsSchema, credentialsStatusSchema } from "@/contracts/commands";
import { api, errorMessage, isTauri } from "@/services/api";

export type AiSettings = z.infer<typeof aiSettingsSchema>;
export type CredentialsStatus = z.infer<typeof credentialsStatusSchema>;

export type AssistExplanation = {
  action: AssistAction;
  title: string;
  text: string;
  targetNodeId: string | null;
  provider: ResultProviderId;
  model: string;
};

type AiStore = {
  credentials: CredentialsStatus | null;
  settings: AiSettings | null;
  loadingConfig: boolean;
  testingProvider: AiProviderId | null;
  lastConnectionResult: { provider: AiProviderId; ok: boolean; detail: string } | null;
  busyLabel: string | null;
  pendingProposal: AiProposalOutcome | null;
  explanation: AssistExplanation | null;
  error: string | null;

  refreshConfig: () => Promise<void>;
  saveKey: (provider: AiProviderId, apiKey: string) => Promise<void>;
  clearKey: (provider: AiProviderId) => Promise<void>;
  testProvider: (provider: AiProviderId) => Promise<boolean>;
  updateSettings: (patch: Partial<AiSettings>) => Promise<void>;
  generateGraph: (request: AiGenerateRequest) => Promise<AiProposalOutcome | null>;
  runAssist: (request: AiAssistRequest, targetTitle?: string) => Promise<void>;
  setPendingProposal: (proposal: AiProposalOutcome | null) => void;
  clearExplanation: () => void;
  clearError: () => void;
};

export const useAiStore = create<AiStore>((set, get) => ({
  credentials: null,
  settings: null,
  loadingConfig: false,
  testingProvider: null,
  lastConnectionResult: null,
  busyLabel: null,
  pendingProposal: null,
  explanation: null,
  error: null,

  refreshConfig: async () => {
    if (!isTauri()) return;
    set({ loadingConfig: true });
    try {
      const [credentials, settings] = await Promise.all([
        api.credentialsStatus(),
        api.getAiSettings(),
      ]);
      set({ credentials, settings, loadingConfig: false });
    } catch (caught) {
      set({ loadingConfig: false, error: errorMessage(caught) });
    }
  },

  saveKey: async (provider, apiKey) => {
    set({ error: null });
    await api.setCredential(provider, apiKey);
    await get().refreshConfig();
  },

  clearKey: async (provider) => {
    set({ error: null });
    await api.clearCredential(provider);
    await get().refreshConfig();
  },

  testProvider: async (provider) => {
    set({ testingProvider: provider, lastConnectionResult: null, error: null });
    try {
      const res = await api.testConnection(provider);
      set({
        testingProvider: null,
        lastConnectionResult: {
          provider,
          ok: true,
          detail: `Connected (${res.model})`,
        },
      });
      return true;
    } catch (caught) {
      const detail = errorMessage(caught);
      set({
        testingProvider: null,
        lastConnectionResult: { provider, ok: false, detail },
      });
      return false;
    }
  },

  updateSettings: async (patch) => {
    set({ error: null });
    const settings = await api.setAiSettings(patch);
    const credentials = await api.credentialsStatus();
    set({ settings, credentials });
  },

  generateGraph: async (request) => {
    set({ busyLabel: "Analyzing with AI…", error: null });
    try {
      const outcome = await api.generate(request);
      set({ busyLabel: null, pendingProposal: outcome });
      return outcome;
    } catch (caught) {
      set({ busyLabel: null, error: errorMessage(caught) });
      return null;
    }
  },

  runAssist: async (request, targetTitle) => {
    const labelMap: Record<AssistAction, string> = {
      expand_node: "Expanding concept…",
      explain_node: "Explaining concept…",
      summarize_node: "Summarizing concept…",
      explain_relation: "Explaining connection…",
      find_relations: "Finding missing connections…",
      simplify: "Simplifying graph…",
      improve: "Improving graph structure…",
    };
    set({ busyLabel: labelMap[request.action], error: null });
    try {
      const result = await api.assist(request);
      if (result.proposal) {
        set({ busyLabel: null, pendingProposal: result.proposal });
      } else if (result.text) {
        set({
          busyLabel: null,
          explanation: {
            action: result.action,
            title: targetTitle ?? "AI Insight",
            text: result.text,
            targetNodeId: request.nodeIds?.[0] ?? null,
            provider: result.provider,
            model: result.model,
          },
        });
      } else {
        set({ busyLabel: null });
      }
    } catch (caught) {
      set({ busyLabel: null, error: errorMessage(caught) });
    }
  },

  setPendingProposal: (pendingProposal) => set({ pendingProposal }),
  clearExplanation: () => set({ explanation: null }),
  clearError: () => set({ error: null }),
}));
