import { useSyncExternalStore } from "react";
import type { AIActivitiesStore } from "../../application/ai-activities/store";

export function AIActivityStatus({
  store,
  preparing,
}: {
  store: AIActivitiesStore;
  preparing?: string;
}) {
  const state = useSyncExternalStore(store.subscribe, () => store.state);
  const active = [...state.jobs.values()].filter(({ job }) =>
    ["queued", "running"].includes(job.state),
  );
  const waiting = active.filter(({ job }) => job.state === "queued").length;
  const counts = waiting
    ? ` · ${active.length - waiting} running · ${waiting} waiting`
    : active.length > 1
      ? ` · ${active.length} active`
      : "";
  const unread = [...state.jobs.values()].filter(
    (record) => record.unread,
  ).length;
  const job = active[0]?.job;
  const progress = job?.progress;
  const message = state.stale
    ? "AI status unavailable · reconnect to refresh"
    : preparing ||
      (job && progress
        ? `${job.state === "queued" ? "Queued" : (progress.kind === "illustrated" ? progress.phase === "stopping" : progress.cancellation_requested) ? "Stopping" : progress.kind !== "illustrated" && (progress.silence_ms ?? 0) >= 30_000 ? "Waiting for" : "Running"} ${progress.kind === "chat" ? "AI Chat" : progress.kind === "illustrated" ? `Illustrated diary for ${progress.origin_date}${progress.phase === "photo" ? ` · photo ${progress.photo_index} of ${progress.photo_count}` : ""}` : `generation for ${progress.origin_date}`}${counts}`
        : unread
          ? `AI idle · ${unread} unread results`
          : "AI idle");
  const tone = state.stale
    ? "unavailable"
    : preparing || active.length
      ? "active"
      : unread
        ? "unread"
        : "idle";
  return (
    <span
      className={`status-line-activity status-line-activity-${tone}`}
      aria-label="Activities status"
      aria-live="off"
    >
      {message}
    </span>
  );
}
