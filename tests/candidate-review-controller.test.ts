import { describe, expect, it, vi } from "vitest";
import { AuthenticError } from "../src/application/bridge";
import { CandidateReviewController } from "../src/application/candidate-review/controller";
import { digest, rev, reviewFake, view } from "./candidate-review-fake";

let n = 0;
const ids = () => `00000000-0000-4000-8000-${String(++n).padStart(12, "0")}`;
function setup() {
  const f = reviewFake();
  const c = new CandidateReviewController(f.bridge, f.editor, ids);
  return { ...f, c };
}

describe("Candidate review controller", () => {
  it("flushes Authentic before starting and shows the server body", async () => {
    const { c, calls, editor } = setup();
    expect(await c.start("2026-11-07", "job-1")).toBe(true);
    expect(editor.flush).toHaveBeenCalledWith("2026-11-07");
    expect(calls.startCandidateReview).toHaveBeenCalledTimes(1);
    expect(editor.show).toHaveBeenCalledWith(
      "2026-11-07",
      view(),
      expect.any(Function),
    );
    expect(c.state.announcement).toBe(
      "Candidate review started. 2 changes to review.",
    );
  });

  it("does not start with a pending save problem", async () => {
    const { c, calls, editor } = setup();
    editor.flush.mockResolvedValue(false);
    expect(await c.start("2026-11-07", "job-1")).toBe(false);
    expect(calls.startCandidateReview).not.toHaveBeenCalled();
    expect(c.state.error).toBe("authentic_save");
  });

  it("sends the current revision and set digest, and shows accepted state only after the reply", async () => {
    const { c, calls, editor } = setup();
    await c.start("2026-11-07", "job-1");
    editor.show.mockClear();
    let finish!: () => void;
    calls.decideCandidateReview.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finish = () =>
            resolve({
              receipt: null,
              view: view({
                revision: rev(2),
                set_digest: digest("b"),
                hunks: [],
              }),
            });
        }),
    );
    const work = c.decide("h1", "accept");
    expect(c.state.busy).toBe(true);
    expect(editor.show).not.toHaveBeenCalled();
    // A second decision while one is in flight is ignored.
    expect(await c.decide("h2", "accept")).toBe(false);
    finish();
    await work;
    expect(calls.decideCandidateReview.mock.calls[0][0]).toMatchObject({
      hunk_id: "h1",
      action: "accept",
      expected_revision: rev(1),
      expected_set_digest: digest("a"),
    });
    expect(c.state.view?.revision).toEqual(rev(2));
    expect(c.state.announcement).toContain("All changes decided");
  });

  it("keeps the operation ID when an uncertain accept is retried", async () => {
    const { c, calls } = setup();
    await c.start("2026-11-07", "job-1");
    calls.decideCandidateReview.mockRejectedValueOnce(
      new AuthenticError("outcome_uncertain", true),
    );
    expect(await c.decide("h1", "accept")).toBe(false);
    expect(c.state.uncertain).toBe(true);
    // Ending is refused until reconciled.
    expect(await c.end()).toBe(false);
    expect(calls.endCandidateReview).not.toHaveBeenCalled();
    await c.decide("h1", "accept");
    const [first, second] = calls.decideCandidateReview.mock.calls.map(
      (call) => (call as unknown as [{ operation_id: string }])[0].operation_id,
    );
    expect(second).toBe(first);
    expect(c.state.uncertain).toBe(false);
  });

  it("invalidates without rebasing when the entry changed", async () => {
    const { c, calls, editor } = setup();
    await c.start("2026-11-07", "job-1");
    calls.decideCandidateReview.mockRejectedValueOnce(
      new AuthenticError("review_invalidated", false),
    );
    await c.decide("h1", "accept");
    expect(c.state.view).toBeNull();
    expect(c.state.invalidated).toBe(true);
    expect(c.state.announcement).toBe(
      "Authentic diary changed — regenerate to review.",
    );
    expect(calls.endCandidateReview).toHaveBeenCalled();
    expect(editor.reload).toHaveBeenCalledWith("2026-11-07");
  });

  it("ignores its own saves but reacts to an unrelated revision change", async () => {
    const { c, calls, editor } = setup();
    await c.start("2026-11-07", "job-1");
    await c.onAuthenticChanged(); // same revision: our own write
    expect(c.state.view).not.toBeNull();
    calls.loadAuthentic.mockResolvedValueOnce({
      date: "2026-11-07",
      exists: true,
      revision: rev(5),
      body: "other",
    });
    await c.onAuthenticChanged();
    expect(c.state.invalidated).toBe(true);
    expect(editor.show).toHaveBeenLastCalledWith(
      "2026-11-07",
      null,
      expect.any(Function),
    );
  });

  it("rechecks after an in-flight decision instead of misreading its echo", async () => {
    const { c, calls } = setup();
    await c.start("2026-11-07", "job-1");
    let finish!: () => void;
    calls.decideCandidateReview.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finish = () =>
            resolve({
              receipt: null,
              view: view({ revision: rev(2), set_digest: digest("b") }),
            });
        }),
    );
    const work = c.decide("h1", "accept");
    await c.onAuthenticChanged(); // echo arrives before the reply
    calls.loadAuthentic.mockResolvedValue({
      date: "2026-11-07",
      exists: true,
      revision: rev(2),
      body: "x",
    });
    finish();
    await work;
    await Promise.resolve();
    expect(c.state.invalidated).toBe(false);
    expect(c.state.view?.revision).toEqual(rev(2));
  });

  it("ends the review and resumes editing", async () => {
    const { c, calls, editor } = setup();
    await c.start("2026-11-07", "job-1");
    expect(await c.end()).toBe(true);
    expect(calls.endCandidateReview).toHaveBeenCalledWith(view().review_id);
    expect(editor.show).toHaveBeenLastCalledWith(
      "2026-11-07",
      null,
      expect.any(Function),
    );
    expect(c.state.view).toBeNull();
    expect(c.state.announcement).toBe("Review ended. Editing resumed.");
  });
});

it.each(["decided", "set_mismatch"])(
  "removes stale decision controls after %s",
  async (error) => {
    const { c, calls, editor } = setup();
    await c.start("2026-11-07", "job-1");
    calls.decideCandidateReview.mockRejectedValueOnce(
      new AuthenticError(error, false),
    );
    expect(await c.decide("h1", "reject")).toBe(false);
    expect(c.state.view).toBeNull();
    expect(editor.show).toHaveBeenLastCalledWith(
      "2026-11-07",
      null,
      expect.any(Function),
    );
    expect(editor.reload).toHaveBeenCalledWith("2026-11-07");
  },
);

it("rechecks a watcher read that predates a completed accept", async () => {
  const { c, calls } = setup();
  await c.start("2026-11-07", "job-1");
  let finish!: (file: Awaited<ReturnType<typeof calls.loadAuthentic>>) => void;
  calls.loadAuthentic.mockImplementationOnce(
    () =>
      new Promise((resolve) => {
        finish = resolve;
      }),
  );
  const read = c.onAuthenticChanged();
  await c.decide("h1", "accept");
  calls.loadAuthentic.mockResolvedValue({
    date: "2026-11-07",
    exists: true,
    revision: rev(2),
    body: "saved",
  });
  finish({ date: "2026-11-07", exists: true, revision: rev(1), body: "old" });
  await read;
  await Promise.resolve();
  expect(c.state.invalidated).toBe(false);
  expect(c.state.view?.revision).toEqual(rev(2));
});

it("preserves an acknowledged decision when the editor refuses the updated view", async () => {
  const { c, calls, editor } = setup();
  await c.start("2026-11-07", "job-1");
  editor.show.mockResolvedValueOnce(false);
  expect(await c.decide("h1", "accept")).toBe(true);
  expect(calls.decideCandidateReview).toHaveBeenCalledTimes(1);
  expect(calls.endCandidateReview).toHaveBeenCalled();
  expect(editor.show).toHaveBeenLastCalledWith(
    "2026-11-07",
    null,
    expect.any(Function),
  );
  expect(editor.reload).toHaveBeenCalledWith("2026-11-07");
  expect(c.state.view).toBeNull();
  expect(c.state.uncertain).toBe(false);
  expect(c.state.error).toBeNull();
  expect(await c.decide("h1", "accept")).toBe(false);
  expect(calls.decideCandidateReview).toHaveBeenCalledTimes(1);
});

describe("Candidate review on a server without its routes", () => {
  const OLD = ["status", "sessions", "jobs", "events", "generation"];
  const NEW = [...OLD, "candidate_review"];
  const MESSAGE =
    "Candidate review needs matching versions of the Diary app and server. Update both, then restart them.";
  const noRoutes = (calls: ReturnType<typeof setup>["calls"]) => {
    expect(calls.startCandidateReview).not.toHaveBeenCalled();
    expect(calls.decideCandidateReview).not.toHaveBeenCalled();
    expect(calls.endCandidateReview).not.toHaveBeenCalled();
  };

  it("explains the mismatch without saving edits or calling the server", async () => {
    const { c, calls, editor } = setup();
    c.setServerCapabilities(OLD);
    expect(await c.start("2026-11-07", "job-1")).toBe(false);
    expect(editor.flush).not.toHaveBeenCalled();
    noRoutes(calls);
    expect(c.state.announcement).toBe(MESSAGE);
    // A matching server clears the message and works normally.
    c.setServerCapabilities(NEW);
    expect(c.state).toMatchObject({ error: null, announcement: "" });
    expect(await c.start("2026-11-07", "job-1")).toBe(true);
  });

  it("checks again after saving, before it calls the server", async () => {
    const { c, calls, editor } = setup();
    c.setServerCapabilities(NEW);
    editor.flush.mockImplementationOnce(async () => {
      c.setServerCapabilities(OLD);
      return true;
    });
    expect(await c.start("2026-11-07", "job-1")).toBe(false);
    noRoutes(calls);
    expect(c.state).toMatchObject({ busy: false, announcement: MESSAGE });
  });

  it("leaves an open review after reconnecting to an older server", async () => {
    const { c, calls, editor } = setup();
    await c.start("2026-11-07", "job-1");
    c.setServerCapabilities(OLD);
    await Promise.resolve();
    expect(c.state).toMatchObject({
      view: null,
      busy: false,
      uncertain: false,
      announcement: MESSAGE,
    });
    expect(editor.show).toHaveBeenLastCalledWith(
      "2026-11-07",
      null,
      expect.any(Function),
    );
    expect(editor.reload).toHaveBeenCalledWith("2026-11-07");
    // Ending and deciding afterwards cannot reach the missing routes or block navigation.
    expect(await c.end()).toBe(true);
    expect(await c.decide("h1", "accept")).toBe(false);
    expect(calls.decideCandidateReview).not.toHaveBeenCalled();
    expect(calls.endCandidateReview).not.toHaveBeenCalled();
  });

  it("leaves a review whose last accept is uncertain", async () => {
    const { c, calls } = setup();
    await c.start("2026-11-07", "job-1");
    calls.decideCandidateReview.mockRejectedValueOnce(
      new AuthenticError("outcome_uncertain", true),
    );
    await c.decide("h1", "accept");
    expect(c.state.uncertain).toBe(true);
    c.setServerCapabilities(OLD);
    expect(await c.end()).toBe(true);
    expect(c.state).toMatchObject({ view: null, uncertain: false });
    expect(calls.endCandidateReview).not.toHaveBeenCalled();
  });

  it.each([
    ["succeeds", null],
    ["fails", new AuthenticError("not_found", false)],
  ])(
    "waits for a decision that %s, then leaves without another call",
    async (_name, failure) => {
      const { c, calls } = setup();
      await c.start("2026-11-07", "job-1");
      let settle!: () => void;
      calls.decideCandidateReview.mockImplementationOnce(
        () =>
          new Promise((resolve, reject) => {
            settle = () =>
              failure
                ? reject(failure)
                : resolve({ receipt: null, view: view({ hunks: [] }) });
          }),
      );
      const deciding = c.decide("h1", "accept");
      c.setServerCapabilities(OLD);
      expect(c.state.view).not.toBeNull();
      settle();
      await deciding;
      await vi.waitFor(() => expect(c.state.busy).toBe(false));
      expect(c.state.view).toBeNull();
      expect(calls.decideCandidateReview).toHaveBeenCalledTimes(1);
      expect(calls.endCandidateReview).not.toHaveBeenCalled();
    },
  );

  it("leaves a review that opens after the server changed", async () => {
    const { c, calls, editor } = setup();
    calls.startCandidateReview.mockImplementationOnce(async () => {
      c.setServerCapabilities(OLD);
      return view();
    });
    await c.start("2026-11-07", "job-1");
    await vi.waitFor(() => expect(c.state.view).toBeNull());
    expect(calls.endCandidateReview).not.toHaveBeenCalled();

    const other = setup();
    other.calls.startCandidateReview.mockImplementationOnce(async () => {
      other.c.setServerCapabilities(OLD);
      return view();
    });
    other.editor.show.mockResolvedValueOnce(false);
    expect(await other.c.start("2026-11-07", "job-1")).toBe(false);
    expect(other.calls.endCandidateReview).not.toHaveBeenCalled();
    expect(editor.show).toHaveBeenCalled();
  });
});
