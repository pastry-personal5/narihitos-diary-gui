import type { SnapshotJob } from "../events";

export interface OpenTargets {
  exportOperation(operationId: string): Promise<boolean>;
  illustrated(date: string): Promise<boolean>;
  date(date: string): Promise<boolean>;
}
/** Open for an operation or date origin (B04, Q6); `false` when nothing opened. Chat origins focus AI Chat in App. */
export function openOrigin(
  origin: Exclude<NonNullable<SnapshotJob["origin"]>, { chat_id: string }>,
  kind: SnapshotJob["kind"],
  to: OpenTargets,
): Promise<boolean> {
  if ("operation_id" in origin) return to.exportOperation(origin.operation_id);
  return kind === "illustrated" || kind === "illustrated_render"
    ? to.illustrated(origin.date)
    : to.date(origin.date);
}
