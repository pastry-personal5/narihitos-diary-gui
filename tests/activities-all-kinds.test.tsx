// @vitest-environment jsdom
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { AIActivitiesStore } from "../src/application/ai-activities/store";
import { AIActivitiesRuntime } from "../src/application/ai-activities/runtime";
import {
  agentProgress,
  aiProgress,
} from "../src/application/ai-activities/progress";
import {
  announce,
  groups,
  rowFact,
} from "../src/application/ai-activities/rows";
import { AIActivityDetails } from "../src/components/ai-activities/AIActivityDetails";
import { SessionBudget } from "../src/application/navigation/budget";
import type { Bridge } from "../src/application/bridge";
import type { SnapshotJob } from "../src/application/events";
import { jobPageDto } from "../src/adapters/activity-validation";
import { generationView } from "./generation-fixtures";

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});
const scope = { instance_id: "i", session_id: "s" };
const exportProgress = (over: Record<string, unknown> = {}) => ({
  kind: "export" as const,
  job_id: "exp",
  ...scope,
  target: "notion" as const,
  content_kind: "illustrated" as const,
  date: "2026-11-15",
  reason: null,
  stage: "send_upload",
  photos_uploaded: 3,
  paused: false,
  uncertain: false,
  ...over,
});
const exportJob = (over: Partial<SnapshotJob> = {}): SnapshotJob => ({
  id: "exp",
  sequence: 2,
  state: "running",
  kind: "notion_export",
  origin: { operation_id: "exp" },
  progress: exportProgress(),
  ...over,
});
const render_ = (
  id: string,
  state: SnapshotJob["state"],
  slot: number,
  position?: number,
): SnapshotJob => ({
  id,
  sequence: 1,
  state,
  kind: "illustrated_render",
  lane: "image",
  origin: { date: "2026-11-16" },
  ...(position ? { queue_position: position } : {}),
  progress: {
    kind: "illustrated_render",
    job_id: id,
    ...scope,
    date: "2026-11-16",
    set_id: "set",
    slot,
  },
});
const view = generationView();
const chatProgress = {
  kind: "chat" as const,
  job_id: "rev",
  request_id: "r",
  ...scope,
  chat_id: "paragraph-1",
  origin_date: "2026-11-14",
  profile_id: "main",
  locale: "en-US",
  phase: "waiting_for_output",
  elapsed_ms: 0,
  last_agent_activity_at: null,
  cancellation_requested: false,
  error_code: null,
};
const review = (state: SnapshotJob["state"] = "running"): SnapshotJob => ({
  id: "rev",
  sequence: state === "running" ? 2 : 3,
  state,
  kind: "paragraph_review",
  lane: "agent",
  origin: { chat_id: "paragraph-1" },
  progress: { ...chatProgress, kind: "paragraph_review" },
});
const importJob = (state: SnapshotJob["state"] = "running"): SnapshotJob => ({
  id: "imp",
  sequence: state === "running" ? 2 : 3,
  state,
  kind: "import",
  origin: { date: "2026-11-14" },
});
const generation: SnapshotJob = {
  ...view.job,
  lane: "agent",
  progress: view.progress,
};
const snapshot = (store: AIActivitiesStore, jobs: SnapshotJob[]) =>
  store.event({
    kind: "job_snapshot",
    ...scope,
    jobs,
    first: true,
    complete: true,
  });

it("parses export, review and render progress and rejects malformed shapes", () => {
  expect(aiProgress(exportProgress(), "exp")).toEqual(exportProgress());
  expect(
    aiProgress({ ...chatProgress, kind: "paragraph_review" }, "rev").kind,
  ).toBe("paragraph_review");
  expect(render_("r", "running", 98).progress).toEqual(
    aiProgress(render_("r", "running", 98).progress, "r"),
  );
  for (const bad of [
    exportProgress({ target: "dropbox" }),
    exportProgress({ photos_uploaded: 100 }),
    exportProgress({ paused: true, uncertain: true }),
    exportProgress({ reason: "Private Text" }),
    exportProgress({ content_kind: "audio" }),
    exportProgress({ job_id: "other" }),
  ])
    expect(() => aiProgress(bad, "exp")).toThrow();
  expect(() =>
    aiProgress({ ...render_("r", "running", 99).progress }, "r"),
  ).toThrow();
  // Queue positions stay within the lane depth and only on queued laned jobs.
  const page = (job: Record<string, unknown>) =>
    jobPageDto({ jobs: [job], next_cursor: null, event_cursor: 0 });
  const queued = { id: "q", sequence: 1, state: "queued", kind: "generation" };
  expect(
    page({ ...queued, lane: "agent", queue_position: 8 }).jobs[0]
      .queue_position,
  ).toBe(8);
  for (const bad of [
    { ...queued, lane: "agent", queue_position: 9 },
    { ...queued, queue_position: 1 },
    { ...queued, lane: "agent", state: "running", queue_position: 1 },
    { ...queued, lane: "image", queue_position: 0 },
  ])
    expect(() => page(bad)).toThrow();
});

it("never treats export, render or review progress as agent progress", () => {
  for (const job of [exportJob(), render_("r", "running", 0), review()])
    expect(agentProgress(job)).toBeUndefined();
  expect(agentProgress(generation)).toBe(generation.progress);
  for (const job of [exportJob(), render_("r", "running", 0), review()])
    expect(announce({ ...job, state: "failed" })?.text ?? "").not.toMatch(
      /Generation|AI Chat/,
    );
});

it("keeps every kind except harness and finished renders, and imports without progress", () => {
  const store = new AIActivitiesStore();
  snapshot(store, [
    generation,
    exportJob(),
    review(),
    importJob(),
    render_("r1", "running", 0),
    render_("r0", "succeeded", 1),
    { id: "h", sequence: 1, state: "running", kind: "harness" },
  ]);
  expect([...store.state.jobs.keys()].sort()).toEqual(
    ["exp", "imp", "j", "r1", "rev"].sort(),
  );
  // An import read without progress is kept; a finished render is dropped.
  expect(store.observe(importJob("succeeded"))).toBe(true);
  expect(store.state.jobs.get("imp")?.job.state).toBe("succeeded");
  store.observe({ ...render_("r1", "succeeded", 0), sequence: 2 });
  expect(store.state.jobs.has("r1")).toBe(false);
  // Export rows keep their last progress when the read has none.
  store.observe({ ...exportJob(), sequence: 3, progress: undefined });
  expect(store.state.jobs.get("exp")?.job.progress?.kind).toBe("export");
  // A position-only change at an equal sequence is accepted.
  const queued = { ...generation, state: "queued" as const };
  store.observe({ ...queued, queue_position: 2 });
  store.observe({ ...queued, queue_position: 1 });
  expect(store.state.jobs.get("j")?.job.queue_position).toBe(1);
});

it("announces each outcome once with its severity, even two in one snapshot", () => {
  const store = new AIActivitiesStore();
  snapshot(store, [exportJob(), importJob(), review()]);
  expect(store.state.announcements).toEqual([]);
  snapshot(store, [
    exportJob({ state: "failed", sequence: 3 }),
    importJob("succeeded"),
    review("succeeded"),
  ]);
  const said = store.state.announcements.map((a) => [a.text, a.severity]);
  expect(said).toEqual([
    [
      expect.stringMatching(
        /^Notion export of Illustrated diary 2026-11-15 failed\. /,
      ),
      "error",
    ],
    ["2026-11-14: Import ready.", "info"],
  ]);
  expect(store.state.announcements[0].operation).toBe("exp");
  snapshot(store, [
    exportJob({ state: "failed", sequence: 3 }),
    importJob("succeeded"),
  ]);
  expect(store.state.announcements).toHaveLength(2);
  // Review: failure and cancel only (Q8).
  expect(announce(review("cancelled"))?.text).toMatch(/cancelled/);
  expect(announce(review("failed"))?.severity).toBe("error");
  expect(announce(review("succeeded"))).toBeNull();
  // Unknown results are errors; a pause asks for the user once.
  expect(
    announce(
      exportJob({
        state: "failed",
        progress: exportProgress({ uncertain: true }),
      }),
    ),
  ).toMatchObject({
    severity: "error",
    text: expect.stringMatching(/unknown outcome/),
  });
  const s2 = new AIActivitiesStore();
  snapshot(s2, [exportJob()]);
  const pause = exportJob({
    sequence: 3,
    progress: exportProgress({ paused: true, reason: "changed" }),
  });
  s2.observe(pause);
  s2.observe({ ...pause, sequence: 4 });
  expect(s2.state.announcements.map((a) => a.text)).toEqual([
    expect.stringMatching(
      /waiting for confirmation\. The Notion day page was changed outside this app\./,
    ),
  ]);
  expect(s2.state.jobs.get("exp")?.unread).toBe(true);
});

it("words authentic Notion exports and input-changed reviews by content, and clears a pause once it succeeds", () => {
  const authentic = (over: Partial<SnapshotJob> = {}) =>
    exportJob({
      progress: exportProgress({
        content_kind: "authentic",
        stage: null,
        photos_uploaded: 0,
      }),
      ...over,
    });
  expect(rowFact(authentic())).not.toMatch(/photos/);
  expect(announce(authentic({ state: "cancelled" }))?.text).toMatch(
    /The Notion section was not changed\.$/,
  );
  // The review controller says "Entry changed while queued" itself (Q8).
  expect(
    announce({
      ...review("failed"),
      progress: {
        ...chatProgress,
        kind: "paragraph_review",
        error_code: "input_changed",
      },
    }),
  ).toBeNull();
  const store = new AIActivitiesStore();
  snapshot(store, [exportJob()]);
  store.observe(
    exportJob({ sequence: 3, progress: exportProgress({ paused: true }) }),
  );
  expect(store.state.jobs.get("exp")?.unread).toBe(true);
  store.observe(exportJob({ sequence: 4, state: "succeeded" }));
  expect(store.state.jobs.get("exp")?.unread).toBe(false);
});

it("marks only attention-needing outcomes of non-AI kinds unread (Q13)", () => {
  const store = new AIActivitiesStore();
  snapshot(store, [exportJob(), importJob(), review(), generation]);
  snapshot(store, [
    exportJob({ state: "succeeded", sequence: 3 }),
    importJob("failed"),
    review("cancelled"),
    { ...generation, state: "succeeded", sequence: 4 },
  ]);
  const unread = (id: string) => store.state.jobs.get(id)?.unread;
  expect([unread("exp"), unread("imp"), unread("rev"), unread("j")]).toEqual([
    false,
    true,
    false,
    true,
  ]);
});

it("budgets a full image lane and skips queued renders when polling", async () => {
  vi.useFakeTimers();
  const renders = [
    render_("run", "running", 0),
    ...Array.from({ length: 64 }, (_, i) =>
      render_(`q${i}`, "queued", i + 1, i + 1),
    ),
  ];
  const all = [generation, exportJob(), review(), importJob(), ...renders];
  const getJob = vi.fn(async (id: string) => all.find((j) => j.id === id)!);
  const runtime = new AIActivitiesRuntime(
    { getJob } as unknown as Bridge,
    undefined,
    undefined,
    new SessionBudget(),
  );
  runtime.event({
    kind: "job_snapshot",
    ...scope,
    jobs: all,
    first: true,
    complete: true,
  });
  expect(runtime.store.state.capacity).toBe(false);
  expect(runtime.store.state.jobs.size).toBe(all.length);
  await vi.advanceTimersByTimeAsync(1000);
  const read = new Set(getJob.mock.calls.map(([id]) => id));
  expect(read.has("run") && read.has("exp") && read.has("imp")).toBe(true);
  expect([...read].some((id) => id.startsWith("q"))).toBe(false);
  runtime.dispose();
});

it("groups rows into Happening now, Queued and Finished cards with lane tags", () => {
  const store = new AIActivitiesStore();
  const queuedChat: SnapshotJob = {
    ...generation,
    id: "c2",
    state: "queued",
    sequence: 1,
    kind: "generation",
    queue_position: 1,
    progress: { ...view.progress, job_id: "c2", candidate_ids: [] },
  };
  snapshot(store, [
    generation,
    queuedChat,
    render_("run", "running", 1),
    render_("q1", "queued", 2, 1),
    render_("q2", "queued", 3, 2),
    exportJob({ progress: exportProgress({ paused: true }) }),
    importJob(),
    review("failed"),
  ]);
  const g = groups([...store.state.jobs.values()]);
  expect(g.map((x) => x.title)).toEqual([
    "Happening now",
    "Queued",
    "Finished",
  ]);
  // Running rows by lane: AI, Image, Export, Import; queued AI before collapsed photos.
  expect(
    g[0].rows.map((r) => (r.kind === "job" ? r.record.job.id : r.kind)),
  ).toEqual(["j", "run", "exp", "imp"]);
  expect(
    g[1].rows.map((r) => (r.kind === "job" ? r.record.job.id : r.kind)),
  ).toEqual(["c2", "renders"]);
  expect(rowFact(queuedChat)).toBe("Queued 1st");
  expect(rowFact(render_("run", "running", 1))).toBe("slot 02");
  expect(rowFact(exportJob())).toBe("3 photos uploaded");
  expect(
    rowFact(exportJob({ progress: exportProgress({ paused: true }) })),
  ).toBe("waiting for confirmation");
  expect(rowFact(importJob())).toBe("running");
  const open = vi.fn().mockResolvedValue(true);
  const openRenders = vi.fn().mockResolvedValue(true);
  const cancel = vi.fn().mockResolvedValue(undefined);
  const dismiss = vi.fn((job: SnapshotJob) => store.remove(job.id));
  render(
    <AIActivityDetails
      store={store}
      view={vi.fn()}
      cancel={cancel}
      discard={vi.fn()}
      open={open}
      openRenders={openRenders}
      dismiss={dismiss}
    />,
  );
  const image = screen.getByRole("list", { name: "Queued" });
  expect(
    [...image.querySelectorAll(".activity-lane")].map((t) => t.textContent),
  ).toEqual(["AI", "Image"]);
  expect(image.textContent).toContain("2 photos queued for 2026-11-16");
  expect(
    within(image).queryByRole("button", {
      name: /Cancel queued Illustrated photos/,
    }),
  ).toBeNull();
  fireEvent.click(
    screen.getByRole("button", {
      name: "Open queued Illustrated photos 2026-11-16",
    }),
  );
  expect(openRenders).toHaveBeenCalledWith("2026-11-16");
  for (const name of [
    "Cancel Generation 2026-11-06",
    "Cancel Illustrated photo 2026-11-16",
    "Cancel Notion export 2026-11-15",
    "Cancel Import 2026-11-14",
  ])
    fireEvent.click(screen.getAllByRole("button", { name })[0]);
  // The queued agent job is cancellable too.
  fireEvent.click(
    within(screen.getByRole("list", { name: "Queued" })).getByRole("button", {
      name: "Cancel Generation 2026-11-06",
    }),
  );
  expect(cancel.mock.calls.map(([j]) => j.id).sort()).toEqual(
    ["c2", "exp", "imp", "j", "run"].sort(),
  );
  fireEvent.click(
    screen.getByRole("button", { name: "Open Notion export 2026-11-15" }),
  );
  expect(open).toHaveBeenCalledWith(expect.objectContaining({ id: "exp" }));
  // Review rows: no Open and no View results (Q5, Q9).
  const finished = screen.getByRole("list", { name: "Finished" });
  expect(
    within(finished).queryByRole("button", { name: /Open Paragraph review/ }),
  ).toBeNull();
  expect(
    within(finished).queryByRole("button", { name: /View results/ }),
  ).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Dismiss all finished" }));
  expect(dismiss).toHaveBeenCalledTimes(1);
  expect(store.state.jobs.has("rev")).toBe(false);
});

it("opens AI Chat only for chat rows and never for review conversations", async () => {
  const store = new AIActivitiesStore();
  const chat: SnapshotJob = {
    id: "chat",
    sequence: 2,
    state: "running",
    kind: "chat",
    lane: "agent",
    origin: { chat_id: "c" },
    progress: { ...chatProgress, job_id: "chat", chat_id: "c" },
  };
  snapshot(store, [chat, review()]);
  const open = vi.fn().mockResolvedValue(undefined);
  render(
    <AIActivityDetails
      store={store}
      view={vi.fn()}
      cancel={vi.fn()}
      discard={vi.fn()}
      open={open}
    />,
  );
  expect(
    screen.queryByRole("button", { name: /Open Paragraph review/ }),
  ).toBeNull();
  fireEvent.click(
    screen.getByRole("button", { name: "Open AI Chat 2026-11-14" }),
  );
  await waitFor(() => expect(open).toHaveBeenCalledOnce());
});

it("posts every queued announcement once with its severity, except what the Export dialog shows", async () => {
  const { AIActivityFeedback } =
    await import("../src/components/ai-activities/AIActivityFeedback");
  const { GlobalMessagesStore } =
    await import("../src/application/global-messages/store");
  const { act: act_ } = await import("@testing-library/react");
  const activity = new AIActivitiesStore(),
    messages = new GlobalMessagesStore();
  const subscribe = () => () => {};
  const idle = { subscribe, state: { submitting: false } };
  let shown: string | null = "exp";
  snapshot(activity, [exportJob(), importJob(), review()]);
  render(
    <AIActivityFeedback
      activity={activity}
      messages={messages}
      generator={idle as never}
      chat={idle as never}
      exportSpeaks={(a) => a.operation === shown}
    />,
  );
  // Two outcomes in one snapshot; the export's is spoken by the open dialog.
  act_(() =>
    snapshot(activity, [
      exportJob({ state: "failed", sequence: 3 }),
      importJob("failed"),
      review("failed"),
    ]),
  );
  expect(messages.items.map((m) => [m.text, m.severity])).toEqual([
    ["2026-11-14: Import failed. Retry or refresh to continue.", "error"],
    [
      "Paragraph review could not finish. Your Draft is unchanged; try again.",
      "error",
    ],
  ]);
  shown = null;
  act_(() =>
    activity.observe(
      exportJob({
        id: "exp2",
        sequence: 3,
        state: "succeeded",
        origin: { operation_id: "exp2" },
        progress: exportProgress({ job_id: "exp2" }),
      }),
    ),
  );
  expect(messages.items.at(-1)).toMatchObject({
    text: "Exported Illustrated diary 2026-11-15 to Notion.",
    severity: "info",
  });
  expect(messages.items).toHaveLength(3);
});

it("says a review that hit the server's time limit timed out, as an error", () => {
  const job = review("failed");
  expect(
    announce({
      ...job,
      progress: { ...job.progress!, error_code: "timeout" } as never,
    }),
  ).toEqual({
    text: "Paragraph review timed out. Your Draft is unchanged; try again.",
    severity: "error",
  });
});
