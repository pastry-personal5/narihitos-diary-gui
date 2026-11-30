import type { Revision } from "./authentic/contracts";
/** Job identity, snapshots and progress, shared by every feature that runs or shows jobs. */

/** Body-less discovery page; event_cursor anchors replay after the first page. */
export interface JobPage {
  jobs: import("./jobs").SnapshotJob[];
  next_cursor: string | null;
  event_cursor: number;
}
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
  completion_order?: number;
};
export interface ChatProgress {
  kind: "chat";
  job_id: string;
  request_id: string;
  instance_id: string;
  session_id: string;
  chat_id: string;
  origin_date: string | null;
  profile_id: string;
  locale: string;
  phase: string | null;
  elapsed_ms: number;
  silence_ms?: number;
  last_agent_activity_at: number | null;
  cancellation_requested: boolean;
  error_code: string | null;
}
/** Chat-shaped; its own kind keeps AI Chat from adopting it. */
export type ParagraphReviewJobProgress = Omit<ChatProgress, "kind"> & {
  kind: "paragraph_review";
};
export interface ExportProgress {
  kind: "export";
  job_id: string;
  instance_id: string;
  session_id: string;
  target: "icloud" | "notion";
  content_kind: "authentic" | "illustrated";
  date: string;
  /** Paused reason or failure tag. */
  reason: string | null;
  stage: string | null;
  photos_uploaded: number;
  /** Waiting for the user to confirm. */
  paused: boolean;
  /** The job failed with an unknown remote result. */
  uncertain: boolean;
}
export interface RenderProgress {
  kind: "illustrated_render";
  job_id: string;
  instance_id: string;
  session_id: string;
  date: string;
  set_id: string;
  /** 0-based. */
  slot: number;
}
export type AiProgress =
  | ChatProgress
  | ParagraphReviewJobProgress
  | GenerationProgress
  | IllustratedProgress
  | ExportProgress
  | RenderProgress;
/** AI Chat and generation progress, which carry a profile, phase and elapsed time. */
export function agentProgress(job: {
  kind: string;
  progress?: AiProgress;
}): ChatProgress | GenerationProgress | undefined {
  const p = job.progress;
  return (p?.kind === "chat" || p?.kind === "generation") && p.kind === job.kind
    ? p
    : undefined;
}
export interface GenerationProgress {
  kind: "generation";
  job_id: string;
  request_id: string;
  instance_id: string;
  session_id: string;
  origin_date: string;
  profile_id: string;
  locale: string;
  baseline_revision: Revision | null;
  candidate_index: number | null;
  requested_count: number;
  finished_count: number;
  ready_count: number;
  failed_count: number;
  cancelled_count: number;
  not_started_count: number;
  phase: string | null;
  elapsed_ms: number;
  silence_ms?: number;
  last_agent_activity_at: number | null;
  cancellation_requested: boolean;
  candidate_ids: string[];
  error_code: string | null;
}
export interface IllustratedProgress {
  kind: "illustrated";
  job_id: string;
  instance_id: string;
  session_id: string;
  origin_date: string;
  phase: "text" | "photo" | "stopping" | "finished";
  photo_index: number;
  photo_count: number;
  error_code: string | null;
}
