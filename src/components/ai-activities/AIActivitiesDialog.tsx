import { useLayoutEffect, useRef, useState, type ComponentProps } from "react";
import { composing } from "../../application/actions/shortcut";
import { AIActivityDetails, type ActivityDetail } from "./AIActivityDetails";
import { ModalDialog } from "../ModalDialog";

export function AIActivitiesDialog({
  onClose,
  ...details
}: ComponentProps<typeof AIActivityDetails> & { onClose: () => void }) {
  const [detail, setDetail] = useState<ActivityDetail | null>(null);
  const detailButton = useRef<HTMLButtonElement | null>(null);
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
  const closeDetail = () => {
    setDetail(null);
    // The native Activities window's own frame: the covered main window may not paint.
    (host.current?.ownerDocument.defaultView ?? window).requestAnimationFrame(
      () => detailButton.current?.focus(),
    );
  };
  return (
    <>
      <div
        ref={host}
        role="dialog"
        aria-label="Activities"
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
          <AIActivityDetails
            {...details}
            onDetail={(next, invoker) => {
              detailButton.current = invoker;
              setDetail(next);
            }}
          />
        </div>
      </div>
      {detail && (
        <ModalDialog
          label={`${detail.title}: ${detail.label}`}
          onDismiss={closeDetail}
          className="activity-help-dialog"
        >
          <header className="ai-activities-header">
            <h2>{detail.title}</h2>
            <button
              data-initial-focus
              aria-label="Close details"
              onClick={closeDetail}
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
