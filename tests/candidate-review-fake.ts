import { vi } from "vitest";
import type { Bridge } from "../src/application/bridge";
import type { Revision } from "../src/application/authentic/contracts";
import type { CandidateReviewEditor } from "../src/application/candidate-review/controller";
import type {
  CandidateReviewDecision,
  CandidateReviewView,
} from "../src/application/candidate-review/contracts";

export const rev = (n: number): Revision => ({
  sequence: n,
  sha256: String(n).padStart(64, "0"),
});
export const digest = (c: string) => c.repeat(64);
export function view(
  over: Partial<CandidateReviewView> = {},
): CandidateReviewView {
  return {
    review_id: "11111111-1111-4111-8111-111111111111",
    date: "2026-11-07",
    candidate_id: "job-1",
    revision: rev(1),
    set_digest: digest("a"),
    body: "A\n\nB\n\n",
    hunks: [
      {
        id: "h1",
        kind: "replace",
        label: null,
        from: 3,
        to: 6,
        text: "B2\n\n",
      },
      {
        id: "h2",
        kind: "insert",
        label: "heading",
        from: 6,
        to: 6,
        text: "# X\n",
      },
    ],
    ...over,
  };
}
export function reviewFake() {
  const bridge = {
    startCandidateReview: vi.fn(async () => view()),
    decideCandidateReview: vi.fn(
      async (): Promise<CandidateReviewDecision> => ({
        receipt: null,
        view: view({ revision: rev(2), set_digest: digest("b"), hunks: [] }),
      }),
    ),
    endCandidateReview: vi.fn(async () => {}),
    loadAuthentic: vi.fn(async (date: string) => ({
      date,
      exists: true,
      revision: rev(1),
      body: "A\n\nB\n\n",
    })),
  };
  const editor = {
    flush: vi.fn(async () => true),
    show: vi.fn(async () => true),
    reload: vi.fn(),
  } satisfies CandidateReviewEditor;
  return { bridge: bridge as unknown as Bridge, calls: bridge, editor };
}
