import { describe, expect, it } from "vitest";
import { exportResultDto } from "../src/adapters/export-validation";
import { imageEnginesDto } from "../src/adapters/illustrated-validation";
import { aiProgress } from "../src/adapters/job-validation";
import { calendarDto } from "../src/adapters/navigation-validation";
import { candidateReviewViewDto } from "../src/adapters/candidate-review-validation";
import { trashPageDto } from "../src/adapters/trash-validation";
import { metadataDto, profileListDto } from "../src/adapters/validation";

/** Each parser's first check is for an object, and each keeps its own message. */
const parsers: [string, (value: unknown) => unknown, string][] = [
  ["server", metadataDto, "Invalid server response"],
  ["export", exportResultDto, "Invalid export response"],
  ["Trash", trashPageDto, "Invalid Trash response"],
  ["navigation", calendarDto, "Invalid navigation response"],
  ["Candidate review", candidateReviewViewDto, "Invalid review response"],
  ["Illustrated", imageEnginesDto, "Invalid Illustrated response"],
  ["job progress", (v) => aiProgress(v, "job"), "Invalid AI progress"],
];
const notObjects = [
  null,
  undefined,
  false,
  true,
  0,
  1,
  NaN,
  "",
  "{}",
  Symbol("s"),
  () => ({}),
  [],
  [{}],
];
const profile = {
  alias: "main",
  type: "codex",
  status: "unchecked",
  reason: null,
  capabilities: {
    chat: { available: true, reason: null },
    generate: { available: true, reason: null },
  },
};

describe("shared response checks", () => {
  it.each(parsers)(
    "the %s parser rejects anything but an object with its own message",
    (_name, parse, message) => {
      for (const value of notObjects)
        expect(() => parse(value), String(value)).toThrow(new Error(message));
    },
  );

  it("accepts objects without a prototype, as before", () => {
    const value = Object.assign(Object.create(null), { version: "1.0.0" });
    expect(metadataDto(value)).toEqual({ version: "1.0.0" });
  });

  it("keeps list limits inclusive and their messages", () => {
    expect(profileListDto({ profiles: [] })).toEqual([]);
    expect(profileListDto({ profiles: Array(64).fill(profile) })).toHaveLength(
      64,
    );
    expect(() => profileListDto({ profiles: Array(65).fill(profile) })).toThrow(
      new Error("Invalid server response"),
    );
    expect(trashPageDto({ operations: [], next_cursor: null })).toEqual({
      operations: [],
      next_cursor: null,
    });
    expect(() =>
      trashPageDto({ operations: Array(101).fill({}), next_cursor: null }),
    ).toThrow(new Error("Invalid Trash response"));
  });

  it("rejects array-like values where a list is required", () => {
    for (const value of [
      null,
      undefined,
      "",
      {},
      { length: 0 },
      new Set(),
      new Uint8Array(0),
    ]) {
      expect(() => profileListDto({ profiles: value })).toThrow(
        new Error("Invalid server response"),
      );
      expect(() =>
        trashPageDto({ operations: value, next_cursor: null }),
      ).toThrow(new Error("Invalid Trash response"));
      expect(() =>
        calendarDto({
          anchor: "2026-11-01",
          today: "2026-11-30",
          year: 2026,
          month: 11,
          days: value,
          previous_month: null,
          next_month: null,
        }),
      ).toThrow(new Error("Invalid navigation response"));
    }
  });
});
