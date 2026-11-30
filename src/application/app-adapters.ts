import type { Bridge } from "./bridge";
import type { PhotoLoader } from "./illustrated/photos";
import type { ParagraphReviewer } from "./paragraph-review/contracts";
import type { SessionBudget } from "./session-budget";

/** Outer implementations the composition root supplies. Keep one stable value per app. */
export interface AppAdapters {
  paragraphReviewer(bridge: Bridge): ParagraphReviewer;
  photoLoader(bridge: Bridge, budget: SessionBudget): PhotoLoader;
}
