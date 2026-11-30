import { responseChecks } from "./response-checks";
import {
  JOB_KINDS,
  JOB_LANES,
  type AiProgress,
  type ExportProgress,
  type IllustratedProgress,
  type JobKind,
  type JobOrigin,
} from "../application/jobs";

const { bad, record } = responseChecks("Invalid AI progress");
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
export function jobReadMetadata(job: Record<string, unknown>): {
  completion_order?: number;
} {
  const order = job.completion_order;
  if (order === undefined) return {};
  if (
    typeof order !== "number" ||
    !Number.isSafeInteger(order) ||
    order < 1 ||
    !["succeeded", "failed", "cancelled"].includes(String(job.state))
  )
    throw new Error("Invalid completion order");
  return { completion_order: order };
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
/** Photos per Illustrated version (server `MAX_PHOTOS`). */
const MAX_PHOTOS = 99;
const phases = [
  "preparing_context",
  "starting_agent",
  "waiting_for_output",
  "receiving_output",
  "validating_output",
  "between_candidates",
  "stopping",
  "finished",
];
export function id(v: unknown): string {
  return typeof v === "string" && /^[a-zA-Z0-9_-]{1,64}$/u.test(v) ? v : bad();
}
function tag(v: unknown): string {
  return typeof v === "string" && /^[a-z_]{1,40}$/u.test(v) ? v : bad();
}
function integer(v: unknown): number {
  return Number.isSafeInteger(v) && (v as number) >= 0 ? (v as number) : bad();
}
export function day(v: unknown): string {
  if (typeof v !== "string" || !/^\d{4}-\d{2}-\d{2}$/u.test(v)) return bad();
  const d = new Date(`${v}T00:00:00Z`);
  return Number.isFinite(d.getTime()) && d.toISOString().slice(0, 10) === v
    ? v
    : bad();
}
function locale(v: unknown): string {
  return typeof v === "string" &&
    /^[a-zA-Z]{1,8}(?:-[a-zA-Z0-9]{1,8})*$/u.test(v) &&
    v.length >= 2 &&
    v.length <= 35
    ? v
    : bad();
}
/** Project allowlisted metadata only; never retain arbitrary response fields. */
export function aiProgress(value: unknown, jobId: string): AiProgress {
  const p = record(value);
  if (p.kind === "illustrated") {
    if (
      p.job_id !== jobId ||
      !["text", "photo", "stopping", "finished"].includes(p.phase as string)
    )
      return bad();
    const index = integer(p.photo_index),
      count = integer(p.photo_count);
    if (
      count > 99 ||
      index > count ||
      (p.phase === "photo" && index < 1) ||
      (p.phase === "text" && (index !== 0 || count !== 0))
    )
      return bad();
    if (
      p.error_code !== null &&
      ![
        "cancelled",
        "agent_failed",
        "render_failed",
        "no_authentic",
        "invalid_illustrated",
        "unavailable",
        "profile_unavailable",
        "engine_unavailable",
        "source_busy",
        "input_changed",
        "review_active",
        "engine_busy",
      ].includes(p.error_code as string)
    )
      return bad();
    return {
      kind: "illustrated",
      job_id: id(p.job_id),
      instance_id: id(p.instance_id),
      session_id: id(p.session_id),
      origin_date: day(p.origin_date),
      phase: p.phase as IllustratedProgress["phase"],
      photo_index: index,
      photo_count: count,
      error_code: p.error_code as string | null,
    };
  }
  if (p.kind === "export") {
    if (
      p.job_id !== jobId ||
      !["icloud", "notion"].includes(p.target as string) ||
      !["authentic", "illustrated"].includes(p.content_kind as string) ||
      typeof p.paused !== "boolean" ||
      typeof p.uncertain !== "boolean" ||
      (p.paused && p.uncertain)
    )
      return bad();
    const photos = integer(p.photos_uploaded);
    if (photos > MAX_PHOTOS) return bad();
    return {
      kind: "export",
      job_id: id(p.job_id),
      instance_id: id(p.instance_id),
      session_id: id(p.session_id),
      target: p.target as ExportProgress["target"],
      content_kind: p.content_kind as ExportProgress["content_kind"],
      date: day(p.date),
      reason: p.reason === null ? null : tag(p.reason),
      stage: p.stage === null ? null : tag(p.stage),
      photos_uploaded: photos,
      paused: p.paused,
      uncertain: p.uncertain,
    };
  }
  if (p.kind === "illustrated_render") {
    const slot = integer(p.slot);
    if (p.job_id !== jobId || slot >= MAX_PHOTOS) return bad();
    return {
      kind: "illustrated_render",
      job_id: id(p.job_id),
      instance_id: id(p.instance_id),
      session_id: id(p.session_id),
      date: day(p.date),
      set_id: id(p.set_id),
      slot,
    };
  }
  if (
    p.kind !== "chat" &&
    p.kind !== "paragraph_review" &&
    p.kind !== "generation"
  )
    return bad();
  if (p.job_id !== jobId || typeof p.cancellation_requested !== "boolean")
    return bad();
  if (p.phase !== null && !phases.includes(p.phase as string)) return bad();
  if (
    p.error_code !== null &&
    (typeof p.error_code !== "string" || !codes.includes(p.error_code))
  )
    return bad();
  const common = {
    job_id: id(p.job_id),
    request_id: id(p.request_id),
    instance_id: id(p.instance_id),
    session_id: id(p.session_id),
    profile_id: id(p.profile_id),
    locale: locale(p.locale),
    phase: p.phase as string | null,
    elapsed_ms: integer(p.elapsed_ms),
    ...(p.silence_ms === undefined
      ? {}
      : { silence_ms: integer(p.silence_ms) }),
    last_agent_activity_at:
      p.last_agent_activity_at === null
        ? null
        : integer(p.last_agent_activity_at),
    cancellation_requested: p.cancellation_requested,
    error_code: p.error_code as string | null,
  };
  if (p.kind === "chat" || p.kind === "paragraph_review")
    return {
      ...common,
      kind: p.kind,
      chat_id: id(p.chat_id),
      origin_date: p.origin_date === null ? null : day(p.origin_date),
    };
  const requested = integer(p.requested_count),
    finished = integer(p.finished_count),
    ready = integer(p.ready_count),
    failed = integer(p.failed_count),
    cancelled = integer(p.cancelled_count),
    notStarted = integer(p.not_started_count);
  if (
    requested < 1 ||
    requested > 5 ||
    finished !== ready + failed + cancelled ||
    finished + notStarted > requested
  )
    return bad();
  const index = p.candidate_index === null ? null : integer(p.candidate_index);
  if (index !== null && (index < 1 || index > requested)) return bad();
  if (!Array.isArray(p.candidate_ids) || p.candidate_ids.length !== ready)
    return bad();
  const ids = p.candidate_ids.map(id);
  if (
    new Set(ids).size !== ids.length ||
    ids.some(
      (v) =>
        !Array.from(
          { length: requested },
          (_, i) => `${jobId}-${i + 1}`,
        ).includes(v),
    )
  )
    return bad();
  let baseline = null;
  if (p.baseline_revision !== null) {
    const r = record(p.baseline_revision),
      sequence = integer(r.sequence);
    if (
      sequence < 1 ||
      typeof r.sha256 !== "string" ||
      !/^[a-fA-F0-9]{64}$/u.test(r.sha256)
    )
      return bad();
    baseline = { sequence, sha256: r.sha256 };
  }
  return {
    ...common,
    kind: "generation",
    origin_date: day(p.origin_date),
    baseline_revision: baseline,
    candidate_index: index,
    requested_count: requested,
    finished_count: finished,
    ready_count: ready,
    failed_count: failed,
    cancelled_count: cancelled,
    not_started_count: notStarted,
    candidate_ids: ids,
  };
}
const codes = [
  "input_changed",
  "review_active",
  "engine_busy",
  "profile_unavailable",
  "busy",
  "cancelled",
  "timeout",
  "context",
  "invalid_output",
  "unavailable",
  "assets_unavailable",
  "unsupported_language",
  "refusal",
  "rate_limited",
  "failed",
];
