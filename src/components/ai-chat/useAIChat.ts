import { useEffect, useState, useSyncExternalStore } from "react";
import type { ChatDocumentSnapshot } from "../../application/ai-chat/contracts";
import {
  STAGE_TEXT,
  type AIChatController,
} from "../../application/ai-chat/controller";

export interface ChatContext {
  document: ChatDocumentSnapshot | null;
  /** What this message will carry, for example "Entry on 2026-11-06, unsaved edits included". */
  chip: string;
}

/** One-line AI Chat activity summary; empty when nothing is running. */
export function activitySummary(c: AIChatController, now: number): string {
  const { chat, startedAt } = c.state;
  if (!c.running) return "";
  if (chat?.turn?.state === "queued") return "AI Chat: Queued";
  const stage = chat?.turn?.stage ? STAGE_TEXT[chat.turn.stage] : "Submitting";
  const secs =
    startedAt === null ? 0 : Math.max(0, Math.floor((now - startedAt) / 1000));
  return `AI Chat: ${stage ?? "Working"} · ${secs}s`;
}

export function useAIChat(c: AIChatController) {
  return useSyncExternalStore(c.subscribe, () => c.state);
}
/** Re-renders each second while a turn runs, so elapsed time stays truthful. */
export function useTick(active: boolean) {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!active) return;
    const t = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(t);
  }, [active]);
  return now;
}
