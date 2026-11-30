import type { Revision } from "../authentic/contracts";

export type HunkKind = "replace" | "insert" | "delete";
export interface CandidateReviewHunk {
  id: string;
  kind: HunkKind;
  /** Structural label such as "heading"; plain paragraphs have none. */
  label: string | null;
  /** UTF-16 offsets into `body` of the text this change would remove or replace. */
  from: number;
  to: number;
  /** Text this change would add. */
  text: string;
}
export interface CandidateReviewView {
  review_id: string;
  date: string;
  candidate_id: string;
  revision: Revision | null;
  set_digest: string;
  /** The saved text: baseline plus accepted changes. */
  body: string;
  hunks: CandidateReviewHunk[];
}
export interface CandidateReviewReceipt {
  hunk: string;
  revision: Revision;
  before: string;
  after: string;
}
export interface CandidateReviewDecision {
  receipt: CandidateReviewReceipt | null;
  /** Null when the review no longer exists on the server (a replay after restart). */
  view: CandidateReviewView | null;
}
export interface CandidateReviewBridge {
  startCandidateReview?(input: {
    review_id: string;
    date: string;
    candidate_id: string;
  }): Promise<CandidateReviewView>;
  decideCandidateReview?(input: {
    review_id: string;
    operation_id: string;
    hunk_id: string;
    action: "accept" | "reject";
    expected_revision: Revision | null;
    expected_set_digest: string;
  }): Promise<CandidateReviewDecision>;
  endCandidateReview?(reviewId: string): Promise<void>;
}
