/** The active editor snapshot sent with one chat message. */
export interface ChatDocumentSnapshot {
  kind: "authentic" | "source";
  date: string;
  unsaved: boolean;
  body: string;
}
export type ChatTurnState =
  "queued" | "running" | "done" | "failed" | "cancelled";
export interface ChatTurn {
  job_id: string;
  state: ChatTurnState;
  /** Closed agent error code; never model text. */
  error_code: string | null;
  stage: string | null;
  revision: number;
  /** Provisional text while running; replaced by the validated reply in the transcript. */
  provisional: string | null;
}
export interface ChatMessage {
  role: "user" | "assistant";
  text: string;
}
export interface ChatSnapshot {
  chat_id: string;
  profile: string;
  type: string;
  locale: string;
  transcript: ChatMessage[];
  turn: ChatTurn | null;
}
