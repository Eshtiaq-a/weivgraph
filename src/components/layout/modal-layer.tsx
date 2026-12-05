import type { ReactNode } from "react";

/** Portal host for dialogs/modals. Radix portals to document.body by default;
 * this wrapper documents the modal stacking context for future app shells. */
export function ModalLayer({ children }: { children?: ReactNode }) {
  return <div id="weivgraph-modal-layer" className="contents">{children}</div>;
}
