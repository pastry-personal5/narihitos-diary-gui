// @vitest-environment jsdom
import { afterEach, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import { AIActivitiesStore } from "../src/application/ai-activities/store";
import { AgentProgressMessages } from "../src/application/ai-activities/progress-messages";
import { GlobalMessagesStore } from "../src/application/global-messages/store";
import { AIActivityStatus } from "../src/components/ai-activities/AIActivityStatus";
import { generationView } from "./generation-fixtures";
import { jobIdentity } from "../src/application/events";
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});
it("shows queued work as waiting and emits no running progress timer", () => {
  vi.useFakeTimers();
  const activity = new AIActivitiesStore(),
    messages = new GlobalMessagesStore();
  const v = generationView();
  activity.event({
    kind: "job_snapshot",
    instance_id: "i",
    session_id: "s",
    first: true,
    complete: true,
    jobs: [
      {
        ...v.job,
        state: "queued",
        lane: "agent",
        progress: { ...v.progress, elapsed_ms: 0, silence_ms: 120000 },
      },
    ],
  });
  render(<AIActivityStatus store={activity} />);
  expect(screen.getByLabelText("Activities status").textContent).toContain(
    "Queued",
  );
  expect(screen.getByLabelText("Activities status").textContent).toContain(
    "0 running · 1 waiting",
  );
  const progress = new AgentProgressMessages(activity, messages);
  vi.advanceTimersByTime(6000);
  expect(messages.items).toHaveLength(0);
  progress.dispose();
});
it("rejects unknown lanes while retaining known lane metadata", () => {
  expect(jobIdentity({ kind: "chat", lane: "agent" })).toEqual({
    kind: "chat",
    lane: "agent",
  });
  expect(() => jobIdentity({ kind: "chat", lane: "unknown" })).toThrow();
});

it("keeps queued paragraph review quiet until promotion", () => {
  vi.useFakeTimers();
  const activity = new AIActivitiesStore(),
    messages = new GlobalMessagesStore();
  const review = {
    state: {
      phase: "reviewing",
      progress: {
        stage: "queued",
        profile: "main",
        jobId: "review",
        requestId: "request",
      },
    },
    subscribe: () => () => {},
  } as unknown as Pick<
    import("../src/application/paragraph-review/controller").ParagraphReviewController,
    "state" | "subscribe"
  >;
  const progress = new AgentProgressMessages(activity, messages, {}, review);
  vi.advanceTimersByTime(6000);
  expect(messages.items).toHaveLength(0);
  progress.dispose();
});
