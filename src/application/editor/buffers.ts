import type { IllustratedEntry } from "../illustrated-entry";
import type { BufferPort } from "../authentic/session";
import type { CandidateReviewView } from "../candidate-review/contracts";
import type { ParagraphReviewEditor } from "../paragraph-review/contracts";

export type CandidateReviewDecide = (
  hunk: string,
  action: "accept" | "reject",
) => void;

/** Application needs only retained text and editing policy, never a DOM or CodeMirror state. */
export interface ResourceBufferPort extends BufferPort {
  readonly composing: boolean;
  readonly reviewing: boolean;
  readonly paragraphReview?: ParagraphReviewEditor;
  setEditable(editable: boolean): void;
  setIllustrated?(entry: IllustratedEntry, online: boolean): void;
  setCandidateReview(
    view: CandidateReviewView | null,
    decide: CandidateReviewDecide,
  ): void;
  focus(): void;
  dispose(): void;
}
export interface ResourceEditorHandlers {
  edit(): void;
  composition(start: boolean): void;
  save(): void;
  limit(): void;
}
export interface ResourceBuffers {
  create(
    key: string,
    label: string,
    handlers: ResourceEditorHandlers,
  ): ResourceBufferPort;
  /** Select the retained surface; attaching it to a host is adapter-owned. */
  activate(buffer: ResourceBufferPort | null): void;
}
