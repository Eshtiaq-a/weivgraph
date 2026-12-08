/**
 * Lightweight handoff buffer for global clipboard text paste (`⌘V`) so
 * `QuickNoteDialog` receives pasted text whether the parent wires `initialText`
 * explicitly or mounts `DropPasteLayer` and `QuickNoteDialog` independently.
 */

let queuedPasteText: string | null = null;
const listeners = new Set<() => void>();

export function setQueuedPasteText(text: string | null): void {
  queuedPasteText = text;
  for (const listener of listeners) {
    listener();
  }
}

export function consumeQueuedPasteText(): string | null {
  const value = queuedPasteText;
  queuedPasteText = null;
  return value;
}

export function peekQueuedPasteText(): string | null {
  return queuedPasteText;
}

export function subscribeQueuedPasteText(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}
