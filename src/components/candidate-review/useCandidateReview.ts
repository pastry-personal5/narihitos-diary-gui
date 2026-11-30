import {
  EMPTY_CANDIDATE_REVIEW_STATE,
  type CandidateReviewController,
} from "../../application/candidate-review/controller";
import { useControllerSnapshot } from "../useControllerSnapshot";
/** A missing controller (tests, fakes without review) reads as an idle review. */
export function useCandidateReview(controller?: CandidateReviewController) {
  return useControllerSnapshot(controller, EMPTY_CANDIDATE_REVIEW_STATE);
}
