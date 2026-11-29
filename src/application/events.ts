import { aiProgress, day, id, type AiProgress } from "./ai-activities/progress";
/** Closed kind list; must equal the strings in the server's `JobDto::from` (architecture test). */
export const JOB_KINDS = [
  "chat",
  "paragraph_review",
  "generation",
  "illustrated",
  "illustrated_render",
  "icloud_export",
  "notion_export",
  "import",
  "harness",
] as const;
export const JOB_LANES = ["agent", "image"] as const;
export type JobKind = (typeof JOB_KINDS)[number];
export type JobOrigin =
  { date: string } | { chat_id: string } | { operation_id: string };
/** Shared kind and origin check for every job parser; throws on unknown or malformed values. */
export function jobIdentity(job: Record<string, unknown>): {
  kind: JobKind;
  lane?: "agent" | "image";
  origin?: JobOrigin;
  queue_position?: number;
} {
  if (!JOB_KINDS.includes(job.kind as JobKind)) throw new Error("Invalid job");
  const kind = job.kind as JobKind;
  if (
    job.lane !== undefined &&
    !JOB_LANES.includes(job.lane as "agent" | "image")
  )
    throw new Error("Invalid job lane");
  const lane = job.lane as "agent" | "image" | undefined;
  const position = job.queue_position;
  if (
    position !== undefined &&
    (lane === undefined ||
      job.state !== "queued" ||
      !Number.isSafeInteger(position) ||
      (position as number) < 1 ||
      (position as number) > (lane === "image" ? 64 : 8))
  )
    throw new Error("Invalid queue position");
  return {
    kind,
    lane,
    ...jobOrigin(job),
    ...(position === undefined ? {} : { queue_position: position as number }),
  };
}
function jobOrigin(job: Record<string, unknown>): { origin?: JobOrigin } {
  if (job.origin === undefined) return {};
  const o = job.origin;
  if (typeof o !== "object" || o === null || Array.isArray(o))
    throw new Error("Invalid job");
  const keys = Object.keys(o);
  const value = (o as Record<string, unknown>)[keys[0]];
  if (keys.length !== 1) throw new Error("Invalid job");
  if (keys[0] === "date") return { origin: { date: day(value) } };
  if (keys[0] === "chat_id") return { origin: { chat_id: id(value) } };
  if (keys[0] === "operation_id")
    return { origin: { operation_id: id(value) } };
  throw new Error("Invalid job");
}
export type SnapshotJob = {
  progress?: AiProgress;
  id: string;
  sequence: number;
  state: "queued" | "running" | "succeeded" | "failed" | "cancelled";
  kind: JobKind;
  lane?: "agent" | "image";
  origin?: JobOrigin;
  /** 1-based promotion order while queued; list and get reads only. */
  queue_position?: number;
};
export type StreamEvent =
  | {
      kind: "job_snapshot";
      instance_id: string;
      session_id: string;
      jobs: SnapshotJob[];
      first: boolean;
      complete: boolean;
    }
  | {
      kind: "job_changed" | "candidate_ready";
      instance_id: string;
      session_id: string;
      event_id: number;
      job_id: string;
      job_sequence: number;
      payload: {
        id: string;
        sequence: number;
        state: "queued" | "running" | "succeeded" | "failed" | "cancelled";
        kind: JobKind;
        lane?: "agent" | "image";
        origin?: JobOrigin;
      };
    }
  | { kind: "resync_required"; instance_id: string; session_id: string }
  | { kind: "authentic_changed"; instance_id: string; session_id: string }
  | { kind: "disconnected" };
export function streamEvent(value: unknown): StreamEvent {
  if (typeof value !== "object" || value === null)
    throw new Error("Invalid event");
  const e = value as Record<string, unknown>;
  if (e.kind === "disconnected") return { kind: "disconnected" };
  if (
    typeof e.instance_id !== "string" ||
    e.instance_id.length > 64 ||
    typeof e.session_id !== "string" ||
    e.session_id.length > 64
  )
    throw new Error("Invalid event");
  if (e.kind === "job_snapshot") {
    if (
      !Array.isArray(e.jobs) ||
      e.jobs.length > 200 ||
      typeof e.first !== "boolean" ||
      typeof e.complete !== "boolean"
    )
      throw new Error("Invalid snapshot");
    const jobs = e.jobs.map((value: unknown): SnapshotJob => {
      if (typeof value !== "object" || value === null)
        throw new Error("Invalid snapshot");
      const job = value as Record<string, unknown>;
      if (
        typeof job.id !== "string" ||
        job.id.length === 0 ||
        job.id.length > 64 ||
        !Number.isSafeInteger(job.sequence) ||
        (job.sequence as number) < 1 ||
        !["queued", "running", "succeeded", "failed", "cancelled"].includes(
          job.state as string,
        )
      )
        throw new Error("Invalid snapshot");
      return {
        id: job.id,
        sequence: job.sequence as number,
        state: job.state as SnapshotJob["state"],
        ...jobIdentity(job),
        ...(job.progress === undefined
          ? {}
          : { progress: aiProgress(job.progress, job.id) }),
      };
    });
    for (const job of jobs) {
      if (
        job.progress &&
        (job.progress.instance_id !== e.instance_id ||
          job.progress.session_id !== e.session_id)
      )
        throw new Error("Invalid snapshot ownership");
    }
    return {
      kind: "job_snapshot",
      instance_id: e.instance_id,
      session_id: e.session_id,
      jobs,
      first: e.first,
      complete: e.complete,
    };
  }
  if (e.kind === "resync_required" || e.kind === "authentic_changed")
    return {
      kind: e.kind,
      instance_id: e.instance_id,
      session_id: e.session_id,
    };
  const p = e.payload as Record<string, unknown> | null;
  if (
    (e.kind !== "job_changed" && e.kind !== "candidate_ready") ||
    !Number.isSafeInteger(e.event_id) ||
    (e.event_id as number) < 1 ||
    !Number.isSafeInteger(e.job_sequence) ||
    (e.job_sequence as number) < 1 ||
    typeof e.job_id !== "string" ||
    e.job_id.length > 64 ||
    !p ||
    p.id !== e.job_id ||
    p.sequence !== e.job_sequence ||
    !["queued", "running", "succeeded", "failed", "cancelled"].includes(
      p.state as string,
    )
  )
    throw new Error("Invalid event");
  return {
    kind: e.kind as "job_changed" | "candidate_ready",
    instance_id: e.instance_id,
    session_id: e.session_id,
    event_id: e.event_id as number,
    job_id: e.job_id,
    job_sequence: e.job_sequence as number,
    payload: {
      id: e.job_id,
      sequence: e.job_sequence as number,
      state: p.state as
        "queued" | "running" | "succeeded" | "failed" | "cancelled",
      ...jobIdentity(p),
    },
  };
}
