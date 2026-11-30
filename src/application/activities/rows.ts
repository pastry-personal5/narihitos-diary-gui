import type { JobKind, SnapshotJob } from "../jobs";
import { exportMessage, exportReasonText } from "../export/controller";
import { agentProgress } from "../jobs";

/** One label per kind; "Illustrated" is the agent-lane text job, "Illustrated photo" a render. */
export const KIND_LABEL: Record<JobKind, string> = {
  chat: "AI Chat",
  paragraph_review: "Paragraph Review",
  generation: "Generation",
  illustrated: "Illustrated",
  illustrated_render: "Illustrated photo",
  icloud_export: "iCloud export",
  notion_export: "Notion export",
  import: "Import",
  harness: "Harness",
};
const PLACE = { icloud_export: "iCloud", notion_export: "Notion" } as const;
const live = (job: SnapshotJob) => ["queued", "running"].includes(job.state);
export const isExport = (job: SnapshotJob) =>
  job.kind === "icloud_export" || job.kind === "notion_export";
/** Kinds whose finished rows open a result through View results. */
export const hasResults = (job: SnapshotJob) =>
  ["chat", "generation", "illustrated"].includes(job.kind);
/** Server-side results the session drops when progress disappears (AI Chat, generation). */
export const resultKind = (kind: JobKind) =>
  kind === "chat" || kind === "generation" || kind === "illustrated";

export function jobDate(job: SnapshotJob): string | null {
  if (job.origin && "date" in job.origin) return job.origin.date;
  const p = job.progress;
  if (!p) return null;
  if ("origin_date" in p) return p.origin_date;
  return p.date;
}
export const paused = (job: SnapshotJob) =>
  job.progress?.kind === "export" && job.progress.paused;
export const uncertain = (job: SnapshotJob) =>
  job.progress?.kind === "export" && job.progress.uncertain;

/** The most useful progress fact for a row. */
export function rowFact(job: SnapshotJob): string {
  const p = job.progress;
  if (job.state === "queued")
    return job.queue_position
      ? `Queued ${ordinal(job.queue_position)}`
      : "Queued";
  if (!live(job))
    return uncertain(job)
      ? "result unknown"
      : {
          succeeded: "succeeded",
          failed: "failed",
          cancelled: "cancelled",
        }[job.state as "succeeded" | "failed" | "cancelled"];
  if (paused(job)) return "waiting for confirmation";
  const agent = agentProgress(job);
  if (agent?.kind === "generation" && agent.candidate_index)
    return `candidate ${agent.candidate_index} of ${agent.requested_count} · ${seconds(agent.elapsed_ms)}`;
  if (agent) return `turn · ${seconds(agent.elapsed_ms)}`;
  switch (p?.kind) {
    case "paragraph_review":
      return "reviewing";
    case "illustrated":
      return p.phase === "photo"
        ? `photo ${p.photo_index} of ${p.photo_count}`
        : p.phase === "text"
          ? "writing text"
          : p.phase === "stopping"
            ? "stopping"
            : "finishing";
    case "illustrated_render":
      return `slot ${String(p.slot + 1).padStart(2, "0")}`;
    case "export":
      return p.content_kind === "illustrated"
        ? `${p.photos_uploaded} photos uploaded`
        : (p.stage ?? "running");
    default:
      return "running";
  }
}
const seconds = (ms: number) => {
  const s = Math.floor(ms / 1000);
  return `${String(Math.floor(s / 60)).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}`;
};
function ordinal(n: number) {
  const tens = n % 100;
  const suffix =
    tens >= 11 && tens <= 13
      ? "th"
      : ({ 1: "st", 2: "nd", 3: "rd" } as Record<number, string>)[n % 10];
  return `${n}${suffix ?? "th"}`;
}

export interface Announcement {
  text: string;
  severity: "info" | "error";
  /** The export operation, so the open Export dialog can speak it instead. */
  operation?: string;
  /** A pause or unknown outcome, which the Export dialog shows when it is working on that operation. */
  handoff?: true;
}
/** Whether a finished (or paused) job stays unread until seen. */
export function needsAttention(job: SnapshotJob): boolean {
  if (resultKind(job.kind)) return !live(job);
  if (isExport(job)) return job.state === "failed" || paused(job);
  if (job.kind === "import" || job.kind === "paragraph_review")
    return job.state === "failed";
  return false;
}
/** What Activities says when a job finishes or an export pauses (Q2, Q8); `null` for silence. */
export function announce(job: SnapshotJob): Announcement | null {
  const date = jobDate(job);
  const on = date ? ` for ${date}` : "";
  const error = job.state === "failed" ? "error" : "info";
  switch (job.kind) {
    case "chat":
    case "generation":
    case "illustrated":
      return {
        text: `${job.kind === "illustrated" ? "Illustrated diary" : KIND_LABEL[job.kind]}${on} ${job.state}. View results in Activities.`,
        severity: error,
      };
    case "paragraph_review":
      // Success is the inline suggestion; the review controller reports editor results,
      // including the message for an `input_changed` failure.
      if (
        job.state === "failed" &&
        !(
          job.progress?.kind === "paragraph_review" &&
          job.progress.error_code === "input_changed"
        )
      )
        return {
          text:
            job.progress?.kind === "paragraph_review" &&
            job.progress.error_code === "timeout"
              ? "Paragraph Review timed out. Your Authentic diary is unchanged; try again."
              : "Paragraph Review could not finish. Your Authentic diary is unchanged; try again.",
          severity: "error",
        };
      if (job.state === "cancelled")
        return {
          text: "Paragraph Review cancelled. Your Authentic diary is unchanged.",
          severity: "info",
        };
      return null;
    case "import":
      return {
        text: `${date ?? "Import"}: Import ${
          job.state === "succeeded"
            ? "ready"
            : job.state === "failed"
              ? "failed. Retry or refresh to continue"
              : "cancelled"
        }.`,
        severity: error,
      };
    case "icloud_export":
    case "notion_export":
      return exportAnnouncement(job, job.kind);
    default:
      return null;
  }
}
function exportAnnouncement(
  job: SnapshotJob,
  kind: "icloud_export" | "notion_export",
): Announcement {
  const p = job.progress?.kind === "export" ? job.progress : null;
  const place = PLACE[kind];
  const target = kind === "notion_export" ? "notion" : "icloud";
  const content = p?.content_kind ?? "authentic";
  const date = jobDate(job);
  const what = `${content === "illustrated" ? "Illustrated diary " : ""}${date ?? ""}`;
  const operation =
    job.origin && "operation_id" in job.origin
      ? job.origin.operation_id
      : undefined;
  const say = (
    text: string,
    severity: Announcement["severity"] = "info",
    handoff = false,
  ): Announcement => ({
    text,
    severity,
    ...(operation ? { operation } : {}),
    ...(handoff ? { handoff: true } : {}),
  });
  if (p?.paused)
    return say(
      `${place} export of ${what} is waiting for confirmation. ${p.reason ? `${exportReasonText(p.reason, target, content)} ` : ""}Open it from Activities to review.`,
      "info",
      true,
    );
  if (p?.uncertain)
    return say(
      `The ${place} export of ${what} has an unknown outcome. Open it from Activities to check and resolve it.`,
      "error",
      true,
    );
  if (job.state === "succeeded") return say(`Exported ${what} to ${place}.`);
  if (job.state === "cancelled")
    return say(
      content === "illustrated"
        ? `${place} export of ${what} stopped. Any created pages, uploaded files or partial content remain in Notion; cancellation does not roll them back.`
        : `${place} export of ${what} cancelled. The ${kind === "notion_export" ? "Notion section" : "iCloud file"} was not changed.`,
    );
  return say(
    `${place} export of ${what} failed. ${exportMessage(p?.reason ?? "unavailable", target, content)}`,
    "error",
  );
}

export type ActivityRow<R extends { job: SnapshotJob }> =
  | { kind: "job"; record: R }
  /** Queued renders of one date collapse into one row. */
  | { kind: "renders"; date: string; count: number };
export type ActivityGroupTitle = "Happening now" | "Queued" | "Finished";
export interface ActivityGroup<R extends { job: SnapshotJob }> {
  title: ActivityGroupTitle;
  rows: ActivityRow<R>[];
}
export type Lane = "AI" | "Image" | "Export" | "Import";
/** The lane tag a row shows inside its group card. */
export const laneOf = (job: SnapshotJob): Lane =>
  job.lane === "agent"
    ? "AI"
    : job.lane === "image"
      ? "Image"
      : isExport(job)
        ? "Export"
        : "Import";
const LANES: Lane[] = ["AI", "Image", "Export", "Import"];
function byCompletion(a: SnapshotJob, b: SnapshotJob) {
  return (
    (a.completion_order ?? 0) - (b.completion_order ?? 0) ||
    (a.id < b.id ? -1 : Number(a.id > b.id))
  );
}

/** Running, then queued (by lane, then queue place), then finished jobs. */
export function groups<R extends { job: SnapshotJob }>(
  records: readonly R[],
): ActivityGroup<R>[] {
  const order = (a: R, b: R) =>
    LANES.indexOf(laneOf(a.job)) - LANES.indexOf(laneOf(b.job)) ||
    (a.job.queue_position ?? 999) - (b.job.queue_position ?? 999);
  const rows = (list: R[]): ActivityRow<R>[] =>
    list.map((record) => ({ kind: "job", record }));
  const of = (state: SnapshotJob["state"]) =>
    records.filter((r) => r.job.state === state).sort(order);
  const queued = of("queued");
  // Queued photos of one date collapse into one row, in the Image lane's place.
  const renders = new Map<string, number>();
  for (const { job } of queued)
    if (job.lane === "image") {
      const date = jobDate(job) ?? "";
      renders.set(date, (renders.get(date) ?? 0) + 1);
    }
  const all: ActivityGroup<R>[] = [
    { title: "Happening now", rows: rows(of("running")) },
    {
      title: "Queued",
      rows: [
        ...rows(queued.filter((r) => r.job.lane === "agent")),
        ...[...renders].map(([date, count]) => ({
          kind: "renders" as const,
          date,
          count,
        })),
        ...rows(queued.filter((r) => !r.job.lane)),
      ],
    },
    {
      title: "Finished",
      rows: rows(
        records
          .filter((r) => !live(r.job))
          .sort((a, b) => byCompletion(a.job, b.job)),
      ),
    },
  ];
  return all.filter((g) => g.rows.length);
}
