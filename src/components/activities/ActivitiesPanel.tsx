import { useLayoutEffect, useRef, useState, type ComponentProps } from "react";
import { composing } from "../../application/actions/shortcut";
import { ActivityList, type ActivityDetail } from "./ActivityList";
import { ModalDialog } from "../ModalDialog";

export function ActivitiesPanel({
  onClose,
  ...details
}: ComponentProps<typeof ActivityList> & { onClose: () => void }) {
  const [detail, setDetail] = useState<ActivityDetail | null>(null);
  const detailInvoker = useRef<{
    button: HTMLButtonElement;
    group: HTMLElement | null;
  } | null>(null);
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
  const restoreDetailFocus = () => {
    const panel = host.current;
    const invoker = detailInvoker.current;
    detailInvoker.current = null;
    if (!panel?.isConnected) return;
    const button = invoker?.button;
    const group = invoker?.group;
    if (button?.isConnected && !button.disabled) button.focus();
    else if (group?.isConnected) group.focus();
    else panel.querySelector<HTMLElement>("[data-initial-focus]")?.focus();
  };
  return (
    <>
      <div
        ref={host}
        role="dialog"
        aria-label="Activities"
        tabIndex={-1}
        className="modeless-dialog activities-dialog"
        onKeyDown={(event) => {
          if (composing(event.nativeEvent) || event.key !== "Escape") return;
          event.preventDefault();
          event.stopPropagation();
          onClose();
        }}
      >
        <header className="activities-header">
          <div>
            <p className="activities-eyebrow">Background jobs &amp; results</p>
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
        <div className="activities-body">
          <ActivityList
            {...details}
            onDetail={(next, invoker) => {
              detailInvoker.current = {
                button: invoker,
                group: invoker.closest<HTMLElement>("[data-activity-list]"),
              };
              setDetail(next);
            }}
          />
        </div>
      </div>
      {detail && (
        <ModalDialog
          label={`${detail.title}: ${detail.label}`}
          onDismiss={() => setDetail(null)}
          restoreFocus={restoreDetailFocus}
          className="activity-help-dialog"
        >
          <header className="activities-header">
            <h2>{detail.title}</h2>
            <button
              data-initial-focus
              aria-label="Close details"
              onClick={() => setDetail(null)}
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
