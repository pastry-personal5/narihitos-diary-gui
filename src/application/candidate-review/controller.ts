import { AuthenticError, type Bridge } from "../bridge";
import { type Revision } from "../authentic/contracts";
import type { CandidateReviewView } from "./contracts";

export interface CandidateReviewEditor {
  /** Settles the date's Authentic queue; true when nothing is pending or failed. */
  flush(date: string): Promise<boolean>;
  /** Opens the date's Authentic tab and shows the review in it, or clears it with null. */
  show(
    date: string,
    view: CandidateReviewView | null,
    decide: (hunk: string, action: "accept" | "reject") => void,
  ): Promise<boolean>;
  /** Asks the Authentic session to rescan and adopt the saved text. */
  reload(date: string): void;
}
export interface CandidateReviewState {
  /** False while connected to a server without the Candidate review routes. */
  supported: boolean;
  view: CandidateReviewView | null;
  busy: boolean;
  invalidated: boolean;
  uncertain: boolean;
  error: string | null;
  announcement: string;
}
export const EMPTY_CANDIDATE_REVIEW_STATE: CandidateReviewState = {
  supported: true,
  view: null,
  busy: false,
  invalidated: false,
  uncertain: false,
  error: null,
  announcement: "",
};
export const CANDIDATE_REVIEW_MESSAGE: Record<string, string> = {
  stale_baseline: "Authentic diary changed — regenerate to review.",
  review_invalidated: "Authentic diary changed — regenerate to review.",
  review_unsupported:
    "This text cannot be split into reviewable paragraphs. Use the candidate text directly.",
  review_limit: "This Authentic diary is too large for Candidate review.",
  review_active: "Finish the Candidate review for this date first.",
  authentic_save:
    "Resolve the Authentic diary's save problem before Candidate review.",
  busy: "Another change is being saved. Try again in a moment.",
  outcome_uncertain:
    "The result of the last change is unknown. Retry the same change to confirm it.",
  decided: "That change was already decided.",
  unavailable: "Candidate review is unavailable.",
  version_mismatch:
    "Candidate review needs matching versions of the Diary app and server. Update both, then restart them.",
  failed: "The change could not be saved. Your saved text is unchanged.",
};
const INVALIDATING = new Set([
  "review_invalidated",
  "revision_conflict",
  "external_change",
  "stale_baseline",
  "not_found",
]);
const same = (a: Revision | null, b: Revision | null) =>
  a === b || (!!a && !!b && a.sequence === b.sequence && a.sha256 === b.sha256);
const code = (e: unknown) =>
  e instanceof AuthenticError ? e.code : "unavailable";

/** One Candidate review at a time. Accepted text is saved by the server before it is shown as
 * accepted; the editor shows exactly the server's `body` and never computes offsets itself. */
export class CandidateReviewController {
  state: CandidateReviewState = { ...EMPTY_CANDIDATE_REVIEW_STATE };
  private listeners = new Set<() => void>();
  private op: { hunk: string; action: string; id: string } | null = null;
  private recheck = false;
  private leaving: Promise<void> | null = null;
  private disposed = false;
  constructor(
    private bridge: Bridge,
    private editor: CandidateReviewEditor,
    private newId = () => crypto.randomUUID(),
  ) {}
  subscribe = (fn: () => void) => {
    this.listeners.add(fn);
    return () => {
      this.listeners.delete(fn);
    };
  };
  getSnapshot = () => this.state;
  private set(patch: Partial<CandidateReviewState>) {
    this.state = { ...this.state, ...patch };
    if (!this.disposed) for (const l of this.listeners) l();
  }
  get active() {
    return this.state.view !== null;
  }
  get date() {
    return this.state.view?.date ?? null;
  }
  private ready() {
    return !!(
      this.bridge.startCandidateReview &&
      this.bridge.decideCandidateReview &&
      this.bridge.endCandidateReview
    );
  }
  /** Call on every connection, before anything can use the new server. */
  setServerCapabilities(capabilities: readonly string[]) {
    const supported = capabilities.includes("candidate_review");
    if (supported === this.state.supported) return;
    this.set({ supported });
    if (!supported) void this.leaveUnsupported();
    else if (this.state.error === "version_mismatch")
      this.set({ error: null, announcement: "" });
  }
  /** This server cannot hold the open review, so leave it without calling missing routes. */
  private async leaveUnsupported() {
    const view = this.state.view;
    // A decision still being sent settles first; `settleChanges` then returns here.
    if (!this.leaving && view && !this.state.busy)
      this.leaving = this.leave(view).finally(() => {
        this.leaving = null;
      });
    await this.leaving;
  }
  private async leave(view: CandidateReviewView) {
    this.set({ busy: true });
    try {
      await this.editor.show(view.date, null, this.pick);
      this.editor.reload(view.date);
      this.op = null;
      this.set({ view: null, invalidated: false, uncertain: false });
      this.fail("version_mismatch");
    } finally {
      this.set({ busy: false });
    }
  }
  async start(date: string, candidateId: string): Promise<boolean> {
    if (this.state.busy || this.state.view || !this.ready()) return false;
    if (!this.state.supported) return this.fail("version_mismatch");
    this.set({ busy: true, invalidated: false, error: null, announcement: "" });
    try {
      if (!(await this.editor.flush(date))) return this.fail("authentic_save");
      // The app may have reconnected to another server while saving.
      if (!this.state.supported) return this.fail("version_mismatch");
      const view = await this.bridge.startCandidateReview!({
        review_id: this.newId(),
        date,
        candidate_id: candidateId,
      });
      if (!(await this.editor.show(date, view, this.pick))) {
        if (this.state.supported)
          await this.bridge.endCandidateReview!(view.review_id).catch(() => {});
        return this.fail("unavailable");
      }
      this.op = null;
      this.set({
        view,
        announcement: view.hunks.length
          ? `Candidate review started. ${view.hunks.length} changes to review.`
          : "Candidate review started. The candidate matches the saved Authentic diary.",
      });
      return true;
    } catch (e) {
      return this.fail(code(e));
    } finally {
      this.set({ busy: false });
      this.settleChanges();
    }
  }
  private fail(error: string) {
    this.set({ error, announcement: CANDIDATE_REVIEW_MESSAGE[error] ?? "" });
    return false;
  }
  private pick = (hunk: string, action: "accept" | "reject") => {
    void this.decide(hunk, action);
  };
  async decide(hunk: string, action: "accept" | "reject"): Promise<boolean> {
    const view = this.state.view;
    if (!view || this.state.busy || this.state.invalidated) return false;
    if (!this.state.supported) {
      await this.leaveUnsupported();
      return false;
    }
    // A retry of an uncertain accept keeps its operation ID.
    const op =
      this.op && this.op.hunk === hunk && this.op.action === action
        ? this.op
        : { hunk, action, id: this.newId() };
    this.op = op;
    this.set({ busy: true, error: null });
    try {
      const d = await this.bridge.decideCandidateReview!({
        review_id: view.review_id,
        operation_id: op.id,
        hunk_id: hunk,
        action,
        expected_revision: view.revision,
        expected_set_digest: view.set_digest,
      });
      this.op = null;
      if (!d.view) {
        // Saved, but the server no longer holds the review: leave review mode.
        await this.editor.show(view.date, null, this.pick);
        this.editor.reload(view.date);
        this.set({
          view: null,
          uncertain: false,
          announcement: "Change saved. The review has ended.",
        });
        return true;
      }
      if (!(await this.editor.show(view.date, d.view, this.pick))) {
        // The decision is already acknowledged. Do not leave old controls visible
        // or invite another mutation when the editor cannot display its new body.
        await this.invalidate(d.view);
        this.set({
          invalidated: false,
          announcement:
            "Change recorded. The review ended because the editor could not display its updated state.",
        });
        return true;
      }
      const left = d.view.hunks.length;
      this.set({
        view: d.view,
        uncertain: false,
        announcement:
          `Change ${action === "accept" ? "accepted" : "rejected"}. ` +
          (left
            ? `${left} left.`
            : "All changes decided. End the review to resume editing."),
      });
      return true;
    } catch (e) {
      const c = code(e);
      if (c === "outcome_uncertain") {
        this.set({ uncertain: true });
        return this.fail(c);
      }
      // A retryable failure may have lost the reply of a committed accept: keep its ID.
      if (!(e instanceof AuthenticError && e.retryable)) this.op = null;
      if (c === "decided" || c === "set_mismatch") {
        // Lost transient replies cannot leave buttons for obsolete decisions.
        await this.invalidate(view);
        this.set({
          announcement:
            "Review state changed. Review ended; saved changes are preserved.",
        });
        return false;
      }
      if (INVALIDATING.has(c)) {
        await this.invalidate(view);
        return false;
      }
      return this.fail(c === "unavailable" ? "failed" : c);
    } finally {
      this.set({ busy: false });
      this.settleChanges();
    }
  }
  /** Remaining suggestions are dropped; accepted text stays saved. */
  private async invalidate(view: CandidateReviewView) {
    if (this.state.supported)
      await this.bridge.endCandidateReview!(view.review_id).catch(() => {});
    await this.editor.show(view.date, null, this.pick);
    this.editor.reload(view.date);
    this.set({
      view: null,
      invalidated: true,
      uncertain: false,
      error: null,
      announcement: CANDIDATE_REVIEW_MESSAGE.review_invalidated,
    });
  }
  async end(): Promise<boolean> {
    const view = this.state.view;
    if (!view) return true;
    if (this.leaving || (!this.state.supported && !this.state.busy)) {
      await this.leaveUnsupported();
      return !this.state.view;
    }
    if (this.state.busy || this.state.uncertain) {
      this.fail(this.state.busy ? "busy" : "outcome_uncertain");
      return false;
    }
    this.set({ busy: true });
    try {
      await this.bridge.endCandidateReview!(view.review_id);
      await this.editor.show(view.date, null, this.pick);
      this.editor.reload(view.date);
      this.op = null;
      this.set({
        view: null,
        error: null,
        announcement: "Review ended. Editing resumed.",
      });
      return true;
    } catch (e) {
      return this.fail(code(e));
    } finally {
      this.set({ busy: false });
      if (!this.state.supported) this.settleChanges();
    }
  }
  dismissInvalidated() {
    this.set({ invalidated: false, announcement: "" });
  }
  /** The saved Authentic changed somewhere; our own accepts keep the revision in step. */
  async onAuthenticChanged(): Promise<void> {
    const view = this.state.view;
    if (!view) return;
    if (this.state.busy) {
      this.recheck = true;
      return;
    }
    try {
      const file = await this.bridge.loadAuthentic(view.date);
      const now = this.state.view;
      if (this.state.busy) {
        this.recheck = true;
      } else if (
        now &&
        (now.review_id !== view.review_id || !same(now.revision, view.revision))
      ) {
        // This read predates a completed decision or a replacement review.
        this.recheck = true;
        this.settleChanges();
      } else if (now && !same(file.revision, view.revision)) {
        await this.invalidate(now);
      }
    } catch {
      /* The next decision is checked by the server anyway. */
    }
  }
  private settleChanges() {
    if (!this.state.supported && this.state.view) {
      void this.leaveUnsupported();
      return;
    }
    if (this.recheck && !this.state.busy) {
      this.recheck = false;
      void this.onAuthenticChanged();
    }
  }
  dispose() {
    this.disposed = true;
    this.listeners.clear();
  }
}
