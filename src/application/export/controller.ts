import { AuthenticError, type Bridge } from "../bridge";
import type {
  ExportContentKind,
  ExportPreview,
  ExportResult,
  ExportTarget,
  StartExportOutcome,
} from "./contracts";

export type ExportPhase = "idle" | "working" | "preview" | "uncertain";
export interface ExportSnapshot {
  phase: ExportPhase;
  contentKind: ExportContentKind;
  date: string | null;
  target: ExportTarget;
  preview: (ExportPreview & { abandon: boolean }) | null;
  uncertain: ExportResult | null;
  announcement: string;
}
const IDLE: ExportSnapshot = {
  phase: "idle",
  contentKind: "authentic",
  date: null,
  target: "icloud",
  preview: null,
  uncertain: null,
  announcement: "",
};
/** Destination wording; the file for iCloud, the daily section for Notion. */
const NAME: Record<ExportTarget, { place: string; item: string }> = {
  icloud: { place: "iCloud", item: "iCloud file" },
  notion: { place: "Notion", item: "Notion section" },
};
/** App-authored text only; a server message or exception text never reaches the user. */
export function exportMessage(
  error: string,
  target: ExportTarget,
  contentKind: ExportContentKind = "authentic",
): string {
  const { place } = NAME[target];
  const item =
    contentKind === "illustrated" ? "Notion day page" : NAME[target].item;
  const text: Record<string, string> = {
    export_disabled:
      target === "icloud"
        ? "Export is not set up. Set an iCloud export folder in the configuration."
        : "Notion export is not set up or could not connect. Check the Notion settings and that the service is reachable, then restart the server.",
    cloud_unavailable:
      target === "notion"
        ? "The Notion page or its hosted images could not be read and verified. No unchanged-content assumption was made."
        : "The iCloud file is not downloaded or not readable. Open it in Finder, then try again.",
    permission_denied:
      "macOS denied access to the iCloud export folder. Allow access in System Settings, then try again.",
    export_unauthorized:
      "Notion refused the request. Check the token and that the root page is shared with the integration.",
    export_throttled:
      "Notion asked to wait longer than the app will. Try the export again in a few minutes.",
    export_network: "Notion could not be reached. Check the connection.",
    export_structural:
      "The Notion pages contain duplicate or out-of-order sections. Repair them in Notion, then try again.",
    nothing_to_export:
      contentKind === "illustrated"
        ? "There is no published Illustrated diary to upload for this date."
        : "There is no saved Authentic diary to export for this date.",
    stale_revision:
      contentKind === "illustrated"
        ? "The Illustrated diary changed during preparation. Upload it again."
        : "The Authentic diary changed. Save it and export again.",
    resource_reserved:
      "Another export is using this destination. Try again soon.",
    outcome_uncertain: `An earlier export to ${place} has an unknown outcome. Resolve it first.`,
    preview_expired: "The confirmation expired. Export again.",
    preview_stale: `The ${item} changed again. Export again to see the new preview.`,
    save_failed:
      "The Authentic diary could not be saved, so it was not exported.",
    unavailable: "Export is unavailable right now.",
  };
  // A destination failure recorded on the operation uses the same wording as the route error.
  const alias: Record<string, string> = {
    download_needed: "cloud_unavailable",
    unreadable: "cloud_unavailable",
    coordination_failed: "cloud_unavailable",
    unauthorized: "export_unauthorized",
    throttled: "export_throttled",
    network: "export_network",
    structural_conflict: "export_structural",
  };
  return text[error] ?? text[alias[error] ?? ""] ?? text.unavailable;
}
export function exportReasonText(
  reason: string,
  target: ExportTarget = "icloud",
  contentKind: ExportContentKind = "authentic",
) {
  const item =
    contentKind === "illustrated" ? "Notion day page" : NAME[target].item;
  const text: Record<string, string> = {
    changed: `The ${item} was changed outside this app.`,
    deleted: `The ${item} was deleted outside this app.`,
    unowned:
      target === "icloud"
        ? "A file already exists there that this app did not export."
        : `A ${contentKind === "illustrated" ? "day page" : "section"} for this date already exists that this app did not export.`,
    uncertain: "The earlier export may or may not have been written.",
  };
  return text[reason] ?? text.changed;
}

export interface ExportDeps {
  /** Settles pending Authentic saves; false when the buffer cannot be saved. */
  flush(date: string): Promise<boolean>;
  notify(text: string, severity: "info" | "warning" | "error"): void;
  newId(): string;
  sleep?(ms: number): Promise<void>;
}
const code = (e: unknown) =>
  e instanceof AuthenticError ? e.code : "unavailable";

export class ExportController {
  private snapshot = IDLE;
  private readonly listeners = new Set<() => void>();
  private pending: { key: string; id: string } | null = null;
  private disposed = false;
  private currentOperation: string | null = null;
  private cancelRequested = false;
  constructor(
    private readonly bridge: Bridge,
    private readonly deps: ExportDeps,
  ) {}
  subscribe = (l: () => void) => {
    this.listeners.add(l);
    return () => {
      this.listeners.delete(l);
    };
  };
  getSnapshot = () => this.snapshot;
  dispose() {
    this.disposed = true;
  }
  /** The operation the Export dialog shows (preview or unknown outcome); it speaks for it. */
  shownOperation(): string | null {
    return (
      this.snapshot.preview?.operation_id ??
      this.snapshot.uncertain?.operation_id ??
      null
    );
  }
  /** Whether the dialog speaks this announcement: anything for the operation it shows,
   * and a pause or unknown outcome for the one it is working on (it opens that next). */
  speaks(a: { operation?: string; handoff?: true }): boolean {
    if (!a.operation) return false;
    if (a.operation === this.shownOperation()) return true;
    return (
      !!a.handoff &&
      this.snapshot.phase === "working" &&
      a.operation === this.currentOperation
    );
  }
  /** Opens the Export dialog for an existing operation (Activities Open origin); `false` when busy. */
  async open(operationId: string): Promise<boolean> {
    if (this.snapshot.phase !== "idle") return false;
    this.set({ ...IDLE, phase: "working" });
    this.currentOperation = operationId;
    try {
      const op = await this.bridge.getOperation(operationId);
      if (!op.export) {
        this.fail("unavailable");
        return true;
      }
      this.set({
        date: op.export.date,
        target: op.export.target,
        contentKind: op.export.content_kind ?? "authentic",
      });
      await this.finish(op.export);
    } catch (e) {
      this.fail(code(e));
    }
    return true;
  }
  /** Re-reads an operation this dialog shows after another surface changed it (Cancel). */
  async refresh(operationId: string): Promise<void> {
    if (this.shownOperation() !== operationId) return;
    this.set({ phase: "working", preview: null, uncertain: null });
    try {
      const op = await this.bridge.getOperation(operationId);
      if (!op.export) return this.fail("unavailable");
      await this.finish(op.export);
    } catch (e) {
      this.fail(code(e));
    }
  }
  /** Why Export cannot run now (`null` when it can). */
  reason(date: string | null, authenticOpen: boolean): string | null {
    if (!this.bridge.startExport)
      return "Export is not supported by this server.";
    if (!date) return "Select a date first.";
    if (!authenticOpen) return "Open the Authentic diary for this date first.";
    if (this.snapshot.phase !== "idle") return "An export is in progress.";
    return null;
  }
  private set(patch: Partial<ExportSnapshot>) {
    if (this.disposed) return;
    this.snapshot = { ...this.snapshot, ...patch };
    for (const l of this.listeners) l();
  }
  /** Activities announces job outcomes; a job the server never admitted (Limit, closing) has no row. */
  private async untracked(operationId: string): Promise<boolean> {
    try {
      await this.bridge.getJob(operationId);
      return false;
    } catch (e) {
      return e instanceof AuthenticError && e.code === "not_found";
    }
  }
  /** `notify` is false for a job outcome, which Activities announces. */
  private fail(error: string, notify = true) {
    const text = exportMessage(
      error,
      this.snapshot.target,
      this.snapshot.contentKind,
    );
    if (notify) this.deps.notify(text, "error");
    // Keep the destination for the next attempt's wording.
    this.set({
      ...IDLE,
      target: this.snapshot.target,
      contentKind: this.snapshot.contentKind,
      announcement: text,
    });
  }

  async start(
    date: string,
    target: ExportTarget = "icloud",
    contentKind: ExportContentKind = "authentic",
  ): Promise<void> {
    if (this.snapshot.phase !== "idle" || !this.bridge.startExport) return;
    this.set({ ...IDLE, phase: "working", date, target, contentKind });
    this.cancelRequested = false;
    this.currentOperation = null;
    try {
      let expected: {
        expected_revision?: { sequence: number; sha256: string };
        expected_version?: string;
      };
      let version: string;
      if (contentKind === "illustrated") {
        if (!this.bridge.readIllustrated) return this.fail("unavailable");
        const entry = await this.bridge.readIllustrated(date);
        expected = { expected_version: entry.version };
        version = entry.version;
      } else {
        if (!(await this.deps.flush(date))) return this.fail("save_failed");
        const file = await this.bridge.loadAuthentic(date);
        if (!file.exists || !file.revision)
          return this.fail("nothing_to_export");
        expected = { expected_revision: file.revision };
        version = `${file.revision.sequence}:${file.revision.sha256}`;
      }
      const key = `${contentKind}:${target}:${date}:${version}`;
      const id =
        this.pending?.key === key ? this.pending.id : this.deps.newId();
      this.pending = { key, id };
      this.currentOperation = id;
      const outcome = await this.bridge.startExport({
        operation_id: id,
        date,
        target,
        ...(contentKind === "illustrated" ? { content_kind: contentKind } : {}),
        ...expected,
      });
      this.pending = null;
      if (this.cancelRequested) await this.bridge.cancelJob(id);
      await this.handle(outcome, false);
    } catch (e) {
      if (code(e) === "outcome_uncertain" || code(e) === "resource_reserved")
        return this.findUnfinished(code(e));
      this.fail(code(e));
    }
  }
  private async handle(outcome: StartExportOutcome, abandon: boolean) {
    if (outcome.outcome === "needs_confirmation") {
      this.set({
        phase: "preview",
        preview: { ...outcome.preview, abandon },
        announcement: exportReasonText(
          outcome.preview.reason,
          this.snapshot.target,
          this.snapshot.contentKind,
        ),
      });
      return;
    }
    await this.finish(outcome.result);
  }
  private async finish(result: ExportResult) {
    let latest = result;
    while (latest.state === "running") {
      await (
        this.deps.sleep ?? ((ms) => new Promise((r) => setTimeout(r, ms)))
      )(500);
      if (this.disposed) return;
      let op;
      try {
        op = await this.bridge.getOperation(result.operation_id);
      } catch (error) {
        if (this.snapshot.contentKind !== "illustrated") throw error;
        continue;
      }
      if (!op.export) return this.fail("unavailable");
      latest = op.export;
    }
    switch (latest.state) {
      // Outcomes are announced by Activities; the projection note is a result detail.
      case "succeeded":
        if (latest.reason === "projection_warnings")
          this.deps.notify(
            "Some Markdown could not be shown as Notion formatting and was kept as plain text.",
            "warning",
          );
        if (await this.untracked(latest.operation_id))
          this.deps.notify("Export finished.", "info");
        return this.set({
          ...IDLE,
          target: latest.target,
          announcement: "Export finished.",
        });
      case "uncertain":
        return this.set({
          phase: "uncertain",
          date: latest.date,
          target: latest.target,
          contentKind: latest.content_kind ?? "authentic",
          preview: null,
          uncertain: latest,
          announcement: "Export outcome unknown.",
        });
      case "cancelled": {
        // Abandoning acts on an already finished job, so Activities has nothing to announce.
        const abandoned =
          latest.reason === "abandoned"
            ? `The unknown export was abandoned. The ${latest.content_kind === "illustrated" ? "Notion day page" : NAME[latest.target].item} was not touched.`
            : null;
        if (abandoned) this.deps.notify(abandoned, "info");
        else if (await this.untracked(latest.operation_id))
          this.deps.notify("Export cancelled.", "info");
        return this.set({
          ...IDLE,
          announcement: abandoned ?? "Export cancelled.",
        });
      }
      case "failed":
        return this.fail(
          latest.reason ?? "unavailable",
          await this.untracked(latest.operation_id),
        );
      case "needs_confirmation": {
        // Drift pauses the existing operation and retains its reservation. Re-preview
        // that exact saved revision instead of stranding it behind a new operation ID.
        this.snapshot = {
          ...this.snapshot,
          target: latest.target,
          contentKind: latest.content_kind ?? "authentic",
        };
        const outcome = await this.bridge.startExport!({
          operation_id: latest.operation_id,
          date: latest.date,
          target: latest.target,
          ...(latest.content_kind === "illustrated"
            ? {
                content_kind: "illustrated" as const,
                expected_version: latest.illustrated_version!,
              }
            : { expected_revision: latest.revision }),
        });
        if (
          outcome.outcome === "result" &&
          outcome.result.state === "needs_confirmation"
        )
          return this.fail("preview_stale");
        await this.handle(outcome, false);
        return;
      }
    }
  }
  private async findUnfinished(error: string) {
    try {
      const list = (await this.bridge.listExports?.()) ?? [];
      const found = list.find(
        (r) =>
          r.target === this.snapshot.target &&
          (r.content_kind ?? "authentic") === this.snapshot.contentKind,
      );
      if (found) {
        this.set({
          phase: "working",
          date: found.date,
          target: found.target,
          contentKind: found.content_kind ?? "authentic",
        });
        await this.finish(found);
        return;
      }
      // Diagnostic: say what was listed, since the reservation text alone hides the mismatch.
      this.deps.notify(
        `No resumable ${this.snapshot.target} export was listed (${list.map((r) => `${r.target}:${r.state}`).join(", ") || "none"}).`,
        "error",
      );
    } catch (e) {
      // Name the recovery failure: the reservation text alone hides why it could not be resolved.
      this.deps.notify(
        `Could not resume the earlier export (${code(e)}).`,
        "error",
      );
      return this.set({ ...IDLE, target: this.snapshot.target });
    }
    this.fail(error);
  }

  async confirm(): Promise<void> {
    const p = this.snapshot.preview;
    if (this.snapshot.phase !== "preview" || !p) return;
    this.set({ phase: "working", preview: null });
    this.currentOperation = p.operation_id;
    const request = {
      step_id: this.deps.newId(),
      expected_checkpoint: p.expected_checkpoint,
      token: p.token,
    };
    try {
      if (p.abandon) {
        await this.finish(
          await this.bridge.confirmAbandonExport!(p.operation_id, request),
        );
      } else {
        await this.bridge.confirmExport!(p.operation_id, request);
        const op = await this.bridge.getOperation(p.operation_id);
        if (!op.export) return this.fail("unavailable");
        await this.finish(op.export);
      }
    } catch (e) {
      this.fail(code(e));
    }
  }
  /** Declines a preview. A normal export is cancelled; an abandon preview just closes. */
  async decline(): Promise<void> {
    const p = this.snapshot.preview;
    if (!p) return;
    if (p.abandon) return this.set({ ...IDLE });
    this.set({ phase: "working", preview: null });
    try {
      await this.bridge.cancelJob(p.operation_id);
      const op = await this.bridge.getOperation(p.operation_id);
      if (!op.export) return this.fail("unavailable");
      await this.finish(op.export);
    } catch (e) {
      this.fail(code(e));
    }
  }
  async abandon(): Promise<void> {
    const u = this.snapshot.uncertain;
    if (this.snapshot.phase !== "uncertain" || !u) return;
    this.set({ phase: "working", uncertain: null });
    try {
      await this.handle(await this.bridge.abandonExport!(u.operation_id), true);
    } catch (e) {
      this.fail(code(e));
    }
  }
  close() {
    if (this.snapshot.phase === "uncertain") this.set({ ...IDLE });
  }
  async cancel(): Promise<void> {
    if (this.snapshot.phase !== "working") return;
    this.cancelRequested = true;
    if (this.currentOperation) {
      try {
        await this.bridge.cancelJob(this.currentOperation);
      } catch {
        /* Start may still be preparing; repeat after its acknowledgement. */
      }
    }
  }
}
