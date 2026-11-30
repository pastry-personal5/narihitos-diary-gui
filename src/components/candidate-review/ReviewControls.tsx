import {
  CANDIDATE_REVIEW_MESSAGE,
  type CandidateReviewController,
} from "../../application/candidate-review/controller";
import { useCandidateReview } from "./useCandidateReview";

/** Review status and the controls that are not tied to one change. Announcements come from one
 * polite status region so a long review never floods the screen reader. */
export function ReviewControls({
  controller,
  coordinated = false,
}: {
  controller: CandidateReviewController;
  coordinated?: boolean;
}) {
  const s = useCandidateReview(controller);
  const pending = s.view?.hunks.length ?? 0;
  return (
    <>
      {(s.view || s.invalidated || s.error) && (
        <div
          className="review-controls"
          role="group"
          aria-label="Review controls"
        >
          {s.view && (
            <>
              <strong>
                Reviewing candidate {s.view.candidate_id.split("-").at(-1)}
              </strong>
              <span>
                {pending
                  ? `${pending} ${pending === 1 ? "change" : "changes"} to review · editing paused`
                  : "All changes decided"}
              </span>
              {s.uncertain && (
                <span>
                  Retry the same change from its Accept or Reject button.
                </span>
              )}
              <button disabled={s.busy} onClick={() => void controller.end()}>
                End review
              </button>
            </>
          )}
          {s.invalidated && (
            <>
              <span role="alert">
                {CANDIDATE_REVIEW_MESSAGE.review_invalidated}
              </span>
              <button onClick={() => controller.dismissInvalidated()}>
                Dismiss
              </button>
            </>
          )}
          {s.error && !s.invalidated && (
            <span role="alert">
              {CANDIDATE_REVIEW_MESSAGE[s.error] ??
                CANDIDATE_REVIEW_MESSAGE.failed}
            </span>
          )}
        </div>
      )}
      <p
        role={coordinated ? undefined : "status"}
        aria-live={coordinated ? "off" : undefined}
        aria-atomic="true"
        className="visually-hidden"
      >
        {s.announcement}
      </p>
    </>
  );
}
