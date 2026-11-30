import type { JobKind, JobOrigin, SnapshotJob } from "./jobs";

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
