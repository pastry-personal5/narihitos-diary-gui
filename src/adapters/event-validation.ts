import type { StreamEvent } from "../application/events";
import type { SnapshotJob } from "../application/jobs";
import { aiProgress, jobIdentity, jobReadMetadata } from "./job-validation";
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
        ...jobReadMetadata(job),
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
