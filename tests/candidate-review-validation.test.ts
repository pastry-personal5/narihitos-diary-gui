import { describe, expect, it } from "vitest";
import {
  candidateReviewDecisionDto,
  candidateReviewViewDto,
} from "../src/adapters/candidate-review-validation";
import { view } from "./candidate-review-fake";

describe("review response validation", () => {
  it("accepts a sound view and rejects out-of-range or misordered offsets", () => {
    expect(candidateReviewViewDto(view()).hunks).toHaveLength(2);
    const bad = (mutate: (v: ReturnType<typeof view>) => void) => {
      const v = structuredClone(view());
      mutate(v);
      expect(() => candidateReviewViewDto(v)).toThrow();
    };
    bad((v) => (v.hunks[0].to = 99));
    bad((v) => (v.hunks[1].from = 1));
    bad((v) => (v.hunks[0].kind = "merge" as never));
    bad((v) => (v.hunks[1].to = 7));
    bad((v) => (v.set_digest = "short"));
    bad((v) => (v.hunks[0].id = "a/b"));
  });
  it("requires a receipt or a view in a decision", () => {
    expect(() =>
      candidateReviewDecisionDto({ receipt: null, view: null }),
    ).toThrow();
    expect(
      candidateReviewDecisionDto({ receipt: null, view: view() }).view,
    ).not.toBeNull();
  });
});
