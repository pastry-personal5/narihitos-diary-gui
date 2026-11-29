import {
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type ComponentProps,
} from "react";
import { composing } from "../../application/actions/shortcut";
import infoIcon from "../../assets/state-details.png";
import { AIActivityDetails, type ActivityDetail } from "./AIActivityDetails";
import { ModalDialog } from "../ModalDialog";

const HELP = {
  "Progress and cancellation":
    "Activities groups every background job into three cards: Happening now, Queued and Finished. Each row is tagged with its lane: AI for AI work, Image for Illustrated photos, Export or Import. Queued jobs show their place in line; AI Chat and paragraph review go ahead of queued generation. Elapsed time measures how long a request has been running; it is not an estimate of time remaining. Cancel asks the job to stop and waits for acknowledgement; completed candidates remain available, and a cancelled Notion upload keeps what it already created. Closing this window does not stop a job. You can keep editing or change dates while it runs.",
  "Results and session storage":
    "Open goes to the job's date, AI Chat or the Export dialog. View results opens the original date for generation or Illustrated, or returns you to AI Chat. Dismiss removes a finished row and keeps its results; Dismiss all finished removes every finished row. Discard generation results removes those temporary suggestions from this session; it does not change your Authentic file or source snippets. Chat and candidates are temporary and may be lost when the session ends. Profile choices live in Settings → AI Agents.",
};

export function AIActivitiesDialog({
  onClose,
  ...details
}: ComponentProps<typeof AIActivityDetails> & { onClose: () => void }) {
  const description = useId();
  const [help, setHelp] = useState<keyof typeof HELP | null>(null);
  const [detail, setDetail] = useState<ActivityDetail | null>(null);
  const helpButton = useRef<HTMLButtonElement | null>(null);
  const host = useRef<HTMLDivElement>(null);
  // Modeless: the app stays usable; focus starts on Close and returns to the invoker.
  useLayoutEffect(() => {
    const invoker = document.activeElement as HTMLElement | null;
    host.current?.querySelector<HTMLElement>("[data-initial-focus]")?.focus();
    const dialog = host.current;
    return () => {
      const focus = document.activeElement;
      if (
        invoker?.isConnected &&
        (!focus || focus === document.body || dialog?.contains(focus))
      )
        invoker.focus();
    };
  }, []);
  const closeHelp = () => {
    setHelp(null);
    setDetail(null);
    // The native Activities window's own frame: the covered main window may not paint.
    (host.current?.ownerDocument.defaultView ?? window).requestAnimationFrame(
      () => helpButton.current?.focus(),
    );
  };
  return (
    <>
      <div
        ref={host}
        role="dialog"
        aria-label="Activities"
        aria-describedby={description}
        tabIndex={-1}
        className="modeless-dialog ai-activities-dialog"
        onKeyDown={(event) => {
          if (composing(event.nativeEvent) || event.key !== "Escape") return;
          event.preventDefault();
          event.stopPropagation();
          onClose();
        }}
      >
        <header className="ai-activities-header">
          <div>
            <p className="ai-activities-eyebrow">
              Background jobs &amp; results
            </p>
            <h2>Activities</h2>
          </div>
          <button
            data-initial-focus
            aria-label="Close Activities"
            title="Close Activities"
            onClick={onClose}
          >
            <span aria-hidden="true">×</span>
          </button>
        </header>
        <div className="ai-activities-body">
          <p id={description} className="ai-activities-intro">
            See every background job, from AI work to exports and imports, and
            return to its results. You can close this window and keep writing
            while a job runs.
          </p>
          <div className="ai-activities-guidance">
            {(Object.keys(HELP) as (keyof typeof HELP)[]).map((topic) => (
              <article key={topic}>
                <h3>
                  {topic}{" "}
                  <button
                    className="activity-info"
                    aria-label={`About ${topic.toLowerCase()}`}
                    title={`About ${topic.toLowerCase()}`}
                    aria-haspopup="dialog"
                    onClick={(event) => {
                      helpButton.current = event.currentTarget;
                      setHelp(topic);
                    }}
                  >
                    <span
                      className="bitmap-icon"
                      aria-hidden="true"
                      style={{
                        maskImage: `url(${infoIcon})`,
                        WebkitMaskImage: `url(${infoIcon})`,
                      }}
                    />
                  </button>
                </h3>
                <p>
                  {topic === "Progress and cancellation"
                    ? "Check the current stage or stop a request below. Closing this window keeps the activity running."
                    : "Open a job's date or dialog, or view a finished job's results. Dismiss removes the row; Discard removes temporary generation suggestions."}
                </p>
              </article>
            ))}
          </div>
          <AIActivityDetails
            {...details}
            onDetail={(next, invoker) => {
              helpButton.current = invoker;
              setDetail(next);
            }}
          />
        </div>
      </div>
      {help && (
        <ModalDialog
          label={help}
          onDismiss={closeHelp}
          className="activity-help-dialog"
        >
          <header className="ai-activities-header">
            <h2>{help}</h2>
            <button
              data-initial-focus
              aria-label="Close explanation"
              onClick={closeHelp}
            >
              ×
            </button>
          </header>
          <p>{HELP[help]}</p>
        </ModalDialog>
      )}
      {detail && (
        <ModalDialog
          label={`${detail.title}: ${detail.label}`}
          onDismiss={closeHelp}
          className="activity-help-dialog"
        >
          <header className="ai-activities-header">
            <h2>{detail.title}</h2>
            <button
              data-initial-focus
              aria-label="Close details"
              onClick={closeHelp}
            >
              ×
            </button>
          </header>
          {detail.parts.map((part, i) => (
            <p key={i}>{part}</p>
          ))}
        </ModalDialog>
      )}
    </>
  );
}
