import { Handle, Position, type NodeProps } from "@xyflow/react";
import { Badge } from "@/components/ui/badge";
import type { NodeKind } from "@/domain";
import { cn } from "@/lib/utils";
import type { GraphFlowNode } from "@/lib/xyflow-adapter";

const KIND_VARIANT: Record<NodeKind, "secondary" | "info" | "outline" | "warning"> = {
  concept: "secondary",
  fact: "info",
  person: "outline",
  event: "warning",
};

const SIDES = [
  ["top", Position.Top],
  ["right", Position.Right],
  ["bottom", Position.Bottom],
  ["left", Position.Left],
] as const;

export function ConceptFlowNode({ data, selected }: NodeProps<GraphFlowNode>) {
  const horizontal = data.flow === "horizontal";
  const targetPosition = horizontal ? Position.Left : Position.Top;
  const sourcePosition = horizontal ? Position.Right : Position.Bottom;
  return (
    <div
      className={cn(
        "bg-surface text-foreground flex h-full w-full flex-col justify-center gap-0.5 rounded-lg border px-3 shadow-sm",
        selected ? "border-primary ring-ring ring-2" : "border-border",
      )}
    >
      {data.flow === "around" ? (
        SIDES.map(([side, position]) => (
          <span key={side}>
            <Handle
              type="target"
              id={`target-${side}`}
              position={position}
              className="!bg-primary !size-2 !border-0"
            />
            <Handle
              type="source"
              id={`source-${side}`}
              position={position}
              className="!size-2 !border-0 !opacity-0"
            />
          </span>
        ))
      ) : (
        <>
          <Handle
            type="target"
            position={targetPosition}
            className="!bg-primary !size-2 !border-0"
          />
          <Handle
            type="source"
            position={sourcePosition}
            className="!bg-primary !size-2 !border-0"
          />
        </>
      )}
      <div className="truncate text-sm font-medium">{data.label}</div>
      <div className="text-meta capitalize">{data.kind}</div>
      {data.summary ? <div className="text-meta line-clamp-2">{data.summary}</div> : null}
    </div>
  );
}

export function CardFlowNode({ data, selected }: NodeProps<GraphFlowNode>) {
  return (
    <div
      className={cn(
        "bg-surface text-foreground flex h-full w-full flex-col gap-2 rounded-xl border p-3 shadow-sm",
        selected ? "border-primary ring-ring ring-2" : "border-border",
      )}
    >
      <Handle
        type="target"
        position={Position.Top}
        className="!bg-primary !size-2 !border-0"
      />
      <Handle
        type="source"
        position={Position.Bottom}
        className="!bg-primary !size-2 !border-0"
      />
      <div className="flex items-start justify-between gap-2">
        <div className="truncate text-sm font-semibold">{data.label}</div>
        <Badge variant={KIND_VARIANT[data.kind]} className="shrink-0 capitalize">
          {data.kind}
        </Badge>
      </div>
      <div className="text-small line-clamp-2">{data.summary ?? "No summary"}</div>
      <div className="min-h-0 flex-1 overflow-hidden">
        {data.links.length > 0 ? (
          <ul className="text-meta space-y-0.5">
            {data.links.slice(0, 4).map((link) => (
              <li key={link.id} className="truncate">
                {link.text}
              </li>
            ))}
          </ul>
        ) : (
          <div className="text-meta">No links</div>
        )}
      </div>
    </div>
  );
}
