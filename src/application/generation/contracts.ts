import type { GenerationProgress } from "../jobs";
import type { SnapshotJob } from "../jobs";
export interface GenerationInput {
  request_id: string;
  date: string;
  selections: { import_id: string; source_id: string }[];
  profile: string;
  locale: string;
  count: number;
}
export interface CandidateSlot {
  index: number;
  id: string | null;
  status: "not_started" | "running" | "ready" | "failed" | "cancelled";
  error_code: string | null;
}
export interface GenerationView {
  job: SnapshotJob;
  date: string;
  profile: string;
  locale: string;
  count: number;
  stale_baseline: boolean;
  candidates: CandidateSlot[];
  progress: GenerationProgress;
  provisional: string | null;
}
export interface CandidateView {
  id: string;
  job_id: string;
  index: number;
  date: string;
  draft_markdown: string;
  claim_support: { claim: string; snippet_ids: string[] }[];
  warnings: string[];
}
export interface GenerationBridge {
  startGeneration?(input: GenerationInput): Promise<{ job: SnapshotJob }>;
  getGeneration?(jobId: string): Promise<GenerationView>;
  readCandidate?(candidateId: string): Promise<CandidateView>;
  discardGeneration?(jobId: string): Promise<void>;
}

export const candidateKey = (job: string, index: number) =>
  `candidate:${job}:${index}`;
