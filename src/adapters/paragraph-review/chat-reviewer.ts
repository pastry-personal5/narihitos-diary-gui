import type { Bridge } from "../../application/bridge";
import type {
  ParagraphReviewer,
  ParagraphReviewRequest,
} from "../../application/paragraph-review/contracts";
import { paragraphReviewPrompt } from "./prompt";

type Transport = Pick<
  Bridge,
  "openChat" | "sendChat" | "getChat" | "closeChat"
>;
/** Current AI implementation. Conversation IDs, chat DTOs and polling never cross this adapter. */
export class ChatParagraphReviewer implements ParagraphReviewer {
  constructor(
    private transport: Transport,
    /** Bounds a stalled transport; the server's agent wall limit (600 s) times out a running turn first. */
    private timeoutMs = 600_000,
    private pollMs = 750,
  ) {}
  get available() {
    return !!(
      this.transport.openChat &&
      this.transport.sendChat &&
      this.transport.getChat &&
      this.transport.closeChat
    );
  }
  async review(
    request: ParagraphReviewRequest,
    signal: AbortSignal,
  ): Promise<string> {
    if (!this.available) throw new Error("unavailable");
    const requestId = crypto.randomUUID();
    let jobId: string | null = null;
    const progress = (stage: string | null) => {
      if (local.signal.aborted) return;
      request.onProgress?.({ requestId, jobId, stage });
    };
    let id: string | null = null;
    let closed = false;
    const local = new AbortController();
    const abort = () => local.abort();
    signal.addEventListener("abort", abort, { once: true });
    if (signal.aborted) local.abort();
    const close = async () => {
      if (!id || closed) return;
      closed = true;
      await this.transport.closeChat!(id).catch(() => {});
    };
    const cancelled = new Promise<never>((_resolve, reject) => {
      const stop = () => {
        void close();
        reject(new Error("cancelled"));
      };
      local.signal.addEventListener("abort", stop, { once: true });
      if (local.signal.aborted) stop();
    });
    const run = async () => {
      // Observe context rejection immediately, including after cancellation,
      // and avoid acquiring a conversation for context that cannot be used.
      progress("preparing_context");
      const context = await request.context;
      if (local.signal.aborted) throw new Error("cancelled");
      progress("starting_agent");
      id = (
        await this.transport.openChat!(
          request.profile.alias,
          request.locale,
          "paragraph_review",
        )
      ).chat_id;
      if (local.signal.aborted) {
        await close();
        throw new Error("cancelled");
      }
      const message = paragraphReviewPrompt(
        request.profile.type,
        request.text,
        context,
        request.locale,
      );
      progress("starting_agent");
      jobId = (
        await this.transport.sendChat!(
          id,
          requestId,
          message,
          null,
          request.baselineDate,
        )
      ).job_id;
      progress("waiting_for_output");
      let running = false;
      while (!local.signal.aborted) {
        const result = await this.transport.getChat!(id);
        if (local.signal.aborted) throw new Error("cancelled");
        if (result.turn?.state === "queued") {
          progress("queued");
          arm(this.timeoutMs); // waiting in the lane is not the turn's time
        }
        if (result.turn?.state === "running") {
          progress(result.turn.stage);
          // Outlast the server wall so a slow turn fails as `timeout`, not as a client cancel.
          if (!running) arm(this.timeoutMs + 60_000);
          running = true;
        }
        if (result.turn && !["queued", "running"].includes(result.turn.state)) {
          if (result.turn.state !== "done")
            throw new Error(result.turn.error_code ?? "review_failed");
          return (
            result.transcript.filter((item) => item.role === "assistant").at(-1)
              ?.text ?? ""
          );
        }
        await new Promise<void>((resolve) => {
          const done = () => {
            clearTimeout(timer);
            local.signal.removeEventListener("abort", done);
            resolve();
          };
          const timer = setTimeout(done, this.pollMs);
          local.signal.addEventListener("abort", done, { once: true });
        });
      }
      throw new Error("cancelled");
    };
    let deadline: ReturnType<typeof setTimeout> | undefined;
    const arm = (ms: number) => {
      clearTimeout(deadline);
      deadline = setTimeout(abort, ms);
    };
    arm(this.timeoutMs);
    try {
      return await Promise.race([run(), cancelled]);
    } finally {
      request.onProgress?.({ requestId, jobId, stage: "finished" });
      clearTimeout(deadline);
      signal.removeEventListener("abort", abort);
      local.abort();
      await close();
    }
  }
}
