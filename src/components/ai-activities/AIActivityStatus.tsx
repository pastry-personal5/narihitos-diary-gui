import { useSyncExternalStore } from "react";
import type { AIActivitiesStore } from "../../application/ai-activities/store";
import { agentProgress } from "../../application/ai-activities/progress";
import {
  KIND_LABEL,
  jobDate,
  paused,
} from "../../application/ai-activities/rows";
import type { SnapshotJob } from "../../application/events";

/** One line for the first active job of any kind. */
function line(job: SnapshotJob) {
  const p = job.progress;
  const agent = agentProgress(job);
  const verb =
    job.state === "queued"
      ? "Queued"
      : agent?.cancellation_requested ||
          (p?.kind === "illustrated" && p.phase === "stopping")
        ? "Stopping"
        : paused(job)
          ? "Waiting for confirmation for"
          : (agent?.silence_ms ?? 0) >= 30_000
            ? "Waiting for"
            : "Running";
  if (agent?.kind === "chat") return `${verb} AI Chat`;
  const date = jobDate(job);
  const what =
    job.kind === "illustrated"
      ? "Illustrated diary"
      : KIND_LABEL[job.kind].replace(/^Generation$/u, "generation");
  const photo =
    p?.kind === "illustrated" && p.phase === "photo"
      ? ` · photo ${p.photo_index} of ${p.photo_count}`
      : "";
  return `${verb} ${what}${date ? ` for ${date}` : ""}${photo}`;
}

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
  const message = state.stale
    ? "Activities status unavailable · reconnect to refresh"
    : preparing ||
      (job
        ? `${line(job)}${counts}`
        : unread
          ? `Idle · ${unread} unread results`
          : "Idle");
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
