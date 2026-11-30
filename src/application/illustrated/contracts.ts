import type { IllustratedEntry } from "../illustrated-entry";
import type { SnapshotJob } from "../jobs";
export interface IllustratedInput {
  request_id: string;
  profile: string;
  locale: string;
  engine: null;
}
export interface ImageEngine {
  id: string;
  label: string;
  status: "unchecked" | "ready" | "unavailable" | "busy";
  reason: "prerequisites_unavailable" | null;
}
export interface ImageEngines {
  image_engines: ImageEngine[];
  illustrated_engine: string | null;
  illustrated_available: boolean;
}
/** Optional in older/fake bridges; absence leaves the feature unavailable. */
export interface IllustratedBridge {
  getIllustratedCandidates?(date: string): Promise<CandidateSet>;
  updateIllustratedCandidates?(
    date: string,
    input: CandidateUpdate,
  ): Promise<void>;
  readIllustratedCandidatePhoto?(
    date: string,
    setId: string,
    slot: number,
    candidate: string,
  ): Promise<Uint8Array>;
  listIllustrated?(): Promise<string[]>;
  readIllustrated?(date: string): Promise<IllustratedEntry>;
  createIllustrated?(
    date: string,
    input: IllustratedInput,
  ): Promise<{ job_id: string }>;
  deleteIllustrated?(date: string, version: string): Promise<void>;
  readIllustratedPhoto?(
    date: string,
    version: string,
    n: number,
  ): Promise<Uint8Array>;
  listImageEngines?(): Promise<ImageEngines>;
  checkImageEngine?(id: string): Promise<ImageEngine>;
}
export const illustratedRunning = (job: SnapshotJob) =>
  job.kind === "illustrated" && ["queued", "running"].includes(job.state);

export interface CandidateSet {
  renders?: { id: string; slot: number; state: "queued" | "running" }[];
  date: string;
  set_id: string;
  created_at: string;
  markdown: string;
  stale: boolean;
  bytes: number;
  slots: {
    index: number;
    alt: string;
    pick: string | null;
    queued: number;
    candidates: { id: string; seed: number }[];
  }[];
}
export interface CandidateUpdate {
  setId: string;
  action: "reroll" | "pick" | "publish" | "discard";
  slot?: number;
  candidateId?: string;
  requestId?: string;
}
