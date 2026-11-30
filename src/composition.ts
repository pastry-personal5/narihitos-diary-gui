import { IllustratedPhotos } from "./adapters/illustrated-photos";
import { ChatParagraphReviewer } from "./adapters/paragraph-review/chat-reviewer";
import type { AppAdapters } from "./application/app-adapters";

/** Composition root: the only place that chooses the app's adapter implementations. */
export const appAdapters: AppAdapters = {
  paragraphReviewer: (bridge) => new ChatParagraphReviewer(bridge),
  photoLoader: (bridge, budget) => new IllustratedPhotos(bridge, budget),
};
