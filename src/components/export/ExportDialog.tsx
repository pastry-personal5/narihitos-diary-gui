import {
  exportMessage,
  exportReasonText,
  type ExportController,
} from "../../application/export/controller";
import { ModalDialog } from "../ModalDialog";
import { useExport } from "./useExport";

export function ExportDialog({ controller }: { controller: ExportController }) {
  const s = useExport(controller);
  const item =
    s.contentKind === "illustrated"
      ? "Notion day page"
      : s.target === "notion"
        ? "Notion section"
        : "iCloud file";
  const diary =
    s.contentKind === "illustrated"
      ? "published Illustrated diary"
      : "saved Authentic diary";
  return (
    <>
      <p role="status" className="visually-hidden">
        {s.announcement}
      </p>
      {s.phase === "working" && s.contentKind === "illustrated" && (
        <div role="status" className="notice">
          Uploading Illustrated diary for {s.date}. Follow progress in
          Activities.
          <button onClick={() => void controller.cancel()}>Stop upload</button>
        </div>
      )}
      {s.phase === "preview" && s.preview && (
        <ModalDialog
          label={
            s.preview.abandon ? "Abandon unknown export" : "Confirm export"
          }
          description="export-description"
          onDismiss={() => void controller.decline()}
        >
          <h2>
            {s.preview.abandon ? "Abandon unknown export" : "Confirm export"}
          </h2>
          <p id="export-description">
            Diary date: {s.date}.{" "}
            {exportReasonText(s.preview.reason, s.target, s.contentKind)}{" "}
            {s.preview.abandon
              ? `Abandoning stops tracking this export. The ${item} is not touched.`
              : s.preview.write === "create"
                ? `Confirming creates it again with your ${diary}.`
                : `Confirming replaces it with your ${diary}.`}
          </p>
          {s.contentKind === "illustrated" && (
            <p>
              Replacement keeps the day page URL. Old body blocks move to Notion
              trash after verification. Partial content and uploaded files may
              remain if the upload stops.
            </p>
          )}
          <div className="dialog-actions">
            <button
              data-initial-focus
              onClick={() => void controller.decline()}
            >
              Cancel
            </button>
            <button onClick={() => void controller.confirm()}>
              {s.preview.abandon
                ? "Abandon"
                : s.preview.write === "create"
                  ? "Create"
                  : "Replace"}
            </button>
          </div>
        </ModalDialog>
      )}
      {s.phase === "uncertain" && (
        <ModalDialog
          label="Export outcome unknown"
          description="export-uncertain"
          onDismiss={() => controller.close()}
        >
          <h2>Export outcome unknown</h2>
          <p id="export-uncertain">
            Diary date: {s.date}.{" "}
            {exportMessage("outcome_uncertain", s.target, s.contentKind)} Check
            the {item}, then resolve it: if it matches your {diary} the export
            is marked done, otherwise you can abandon it.
          </p>
          <div className="dialog-actions">
            <button data-initial-focus onClick={() => controller.close()}>
              Close
            </button>
            <button onClick={() => void controller.abandon()}>Resolve</button>
          </div>
        </ModalDialog>
      )}
    </>
  );
}
