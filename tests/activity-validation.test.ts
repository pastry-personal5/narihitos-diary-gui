import { expect, it } from "vitest";
import { jobPageDto, jobReadDto } from "../src/adapters/activity-validation";
import { JOB_KINDS } from "../src/application/jobs";
import { streamEvent as parseEvent } from "../src/adapters/event-validation";
import { importJobDto } from "../src/adapters/navigation-validation";

const job = { id: "job-1", sequence: 1, state: "running", kind: "chat" };
const page = { jobs: [job], next_cursor: null, event_cursor: 0 };

it("preserves bounded discovery and its replay watermark", () => {
  expect(jobPageDto(page)).toEqual(page);
  expect(
    jobPageDto({ ...page, jobs: [], next_cursor: "job-2" }).next_cursor,
  ).toBe("job-2");
});

it.each([
  { ...page, jobs: [job, job] },
  { ...page, jobs: Array.from({ length: 201 }, () => job) },
  { ...page, event_cursor: -1 },
  { ...page, event_cursor: Number.MAX_SAFE_INTEGER + 1 },
  { ...page, next_cursor: "../private" },
  { ...page, jobs: [{ ...job, sequence: 0 }] },
  { ...page, jobs: [{ ...job, state: "invented" }] },
])("rejects malformed discovery before retention", (value) => {
  expect(() => jobPageDto(value)).toThrow();
});

import { streamEvent } from "../src/adapters/event-validation";
const progress = {
  kind: "chat",
  job_id: "job-1",
  request_id: "r",
  instance_id: "i",
  session_id: "s",
  chat_id: "c",
  origin_date: null,
  profile_id: "main",
  locale: "en-US",
  phase: "waiting_for_output",
  elapsed_ms: 0,
  last_agent_activity_at: null,
  cancellation_requested: false,
  error_code: null,
};
it("preserves chat discovery and refuses cross-session snapshot metadata", () => {
  const enriched = { ...job, progress };
  expect(jobPageDto({ ...page, jobs: [enriched] }).jobs[0]).toEqual(enriched);
  const event = {
    kind: "job_snapshot",
    instance_id: "i",
    session_id: "s",
    first: true,
    complete: true,
    jobs: [enriched],
  };
  expect(streamEvent(event)).toMatchObject({ jobs: [enriched] });
  expect(() => streamEvent({ ...event, session_id: "other" })).toThrow();
});
it.each([
  { phase: "invented" },
  { job_id: "other" },
  { elapsed_ms: -1 },
  { locale: "" },
  { error_code: "secret" },
  { origin_date: "2026-02-30" },
  { cancellation_requested: "false" },
])("rejects malformed progress at discovery", (patch) => {
  expect(() =>
    jobPageDto({
      ...page,
      jobs: [{ ...job, progress: { ...progress, ...patch } }],
    }),
  ).toThrow();
});

import { generationView } from "./generation-fixtures";
it("retains generation metadata and rejects inconsistent counts and candidate identities", () => {
  const v = generationView();
  const wire = { ...v.job, progress: v.progress };
  expect(jobPageDto({ ...page, jobs: [wire] }).jobs[0]).toEqual(wire);
  for (const patch of [
    { ready_count: 5 },
    { candidate_ids: ["other-1"] },
    { candidate_index: 6 },
    { baseline_revision: { sequence: 0, sha256: "x" } },
  ]) {
    expect(() =>
      jobPageDto({
        ...page,
        jobs: [{ ...wire, progress: { ...v.progress, ...patch } }],
      }),
    ).toThrow();
  }
});
it("drops unsolicited bodies from projected metadata", () => {
  const parsed = jobPageDto({
    ...page,
    jobs: [{ ...job, progress: { ...progress, provisional: "private text" } }],
  });
  expect(JSON.stringify(parsed)).not.toContain("private text");
});

const event = (payload: object) => ({
  kind: "job_changed",
  instance_id: "i",
  session_id: "s",
  event_id: 1,
  job_id: "job-1",
  job_sequence: 1,
  payload,
});
const parsers = [
  (j: object) => jobPageDto({ ...page, jobs: [j] }).jobs[0],
  (j: object) => importJobDto(j),
  (j: object) => {
    const e = parseEvent(event(j));
    return e.kind === "job_changed" ? e.payload : undefined;
  },
];
it.each(parsers)("keeps every job kind and a bounded origin", (parse) => {
  for (const kind of JOB_KINDS)
    expect(parse({ ...job, kind })).toMatchObject({ kind });
  for (const origin of [
    { date: "2026-11-16" },
    { chat_id: `paragraph-${"a".repeat(36)}` },
    { operation_id: "x".repeat(64) },
  ])
    expect(parse({ ...job, origin })).toMatchObject({ origin });
  expect(parse(job)).not.toHaveProperty("origin");
});
it.each(parsers)("rejects unknown kinds and malformed origins", (parse) => {
  const missing: Record<string, unknown> = { ...job };
  delete missing.kind;
  for (const value of [
    missing,
    { ...job, kind: "invented" },
    { ...job, kind: null },
    { ...job, origin: {} },
    { ...job, origin: null },
    { ...job, origin: "2026-11-16" },
    { ...job, origin: [{ date: "2026-11-16" }] },
    { ...job, origin: { date: "2026-11-16", chat_id: "c" } },
    { ...job, origin: { session: "s" } },
    { ...job, origin: { date: "2026-02-30" } },
    { ...job, origin: { chat_id: "../private" } },
    { ...job, origin: { operation_id: "x".repeat(65) } },
  ])
    expect(() => parse(value), JSON.stringify(value)).toThrow();
});

it("accepts optional safe completion order only on authoritative terminal reads", () => {
  const terminal = { ...job, state: "cancelled" };
  const snapshot = (entry: object) => ({
    kind: "job_snapshot",
    instance_id: "i",
    session_id: "s",
    first: true,
    complete: true,
    jobs: [entry],
  });
  const read = (entry: object) => parseEvent(snapshot(entry));
  const ordered = { ...terminal, completion_order: Number.MAX_SAFE_INTEGER };
  expect(jobReadDto(ordered)).toMatchObject(ordered);
  expect(jobPageDto({ ...page, jobs: [ordered] }).jobs[0]).toMatchObject(
    ordered,
  );
  expect(read(ordered)).toMatchObject({ jobs: [ordered] });
  expect(jobReadDto(terminal)).not.toHaveProperty("completion_order");
  expect(importJobDto(ordered)).not.toHaveProperty("completion_order");
  expect(parseEvent(event(ordered))).not.toHaveProperty(
    "payload.completion_order",
  );
  for (const entry of [
    { ...job, completion_order: 1 },
    ...[null, 0, -1, 1.5, "1", Number.MAX_SAFE_INTEGER + 1].map(
      (completion_order) => ({ ...terminal, completion_order }),
    ),
  ]) {
    expect(() => jobReadDto(entry)).toThrow();
    expect(() => read(entry)).toThrow();
  }
});
