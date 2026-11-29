import { SessionBudget, payloadBytes } from "../navigation/budget";
import type { SnapshotJob, StreamEvent } from "../events";
import {
  announce,
  needsAttention,
  paused,
  resultKind,
  type Announcement,
} from "./rows";
export interface AIActivityRecord {
  job: SnapshotJob;
  unread: boolean;
}
/** `notice` numbers announcements so a reader posts each exactly once. */
export type QueuedAnnouncement = Announcement & { notice: number };
export interface AIActivitiesState {
  scope: string | null;
  stale: boolean;
  jobs: ReadonlyMap<string, AIActivityRecord>;
  /** The most recent announcements, oldest first. */
  announcements: readonly QueuedAnnouncement[];
  notice: number;
  capacity: boolean;
}
const terminal = (job: SnapshotJob) =>
  !["queued", "running"].includes(job.state);
/** Rows Activities keeps: harness jobs and finished renders never show (Q3). */
export const shown = (job: SnapshotJob) =>
  job.kind !== "harness" &&
  !(job.kind === "illustrated_render" && terminal(job));
/** A result kind without progress lost its server state (as before M40); others keep a row. */
const keep = (job: SnapshotJob) =>
  shown(job) && (!!job.progress || !resultKind(job.kind));
/** Enough for every job one snapshot can finish; older entries were already read. */
const QUEUE = 32;
/** Metadata only. Controllers retain sole ownership of transcript/candidate payloads. */
export class AIActivitiesStore {
  state: AIActivitiesState = {
    scope: null,
    stale: true,
    jobs: new Map(),
    announcements: [],
    notice: 0,
    capacity: false,
  };
  private listeners = new Set<() => void>();
  private staged: Map<string, SnapshotJob> | null = null;
  private initialized = false;
  private terminals = new Map<string, number>();
  constructor(private budget = new SessionBudget()) {}
  private reserve(
    jobs: ReadonlyMap<string, AIActivityRecord>,
    terminals: Map<string, number>,
    staged: Map<string, SnapshotJob> | null,
  ) {
    if (
      this.budget.reserveMany([
        [
          "activity:live",
          jobs.size || terminals.size
            ? payloadBytes({ jobs: [...jobs], terminals: [...terminals] })
            : 0,
        ],
        ["activity:stage", staged?.size ? payloadBytes([...staged]) : 0],
      ])
    )
      return true;
    this.staged = null;
    this.budget.release("activity:stage");
    this.publish({ capacity: true, stale: true });
    return false;
  }
  subscribe = (listener: () => void) => {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  };
  private publish(update: Partial<AIActivitiesState>) {
    this.state = { ...this.state, ...update };
    this.listeners.forEach((listener) => listener());
  }
  /** Appends announcements; returns the fields to publish with them. */
  private queue(items: Announcement[]) {
    let notice = this.state.notice;
    const added = items.map((a) => ({ ...a, notice: ++notice }));
    return {
      notice,
      announcements: [...this.state.announcements, ...added].slice(-QUEUE),
    };
  }
  /** Merges a read into its record: announcement, unread and kept progress. */
  private merge(
    job: SnapshotJob,
    previous: AIActivityRecord | undefined,
    terminals: Map<string, number>,
    announce_: boolean,
  ): { record: AIActivityRecord; said: Announcement | null } {
    // Non-result kinds keep their last progress when the server's feature state is gone.
    const latest =
      !job.progress && previous?.job.progress && !resultKind(job.kind)
        ? { ...job, progress: previous.job.progress }
        : job;
    const completed =
      terminal(latest) && latest.sequence > (this.terminals.get(job.id) ?? 0);
    if (terminal(latest)) terminals.set(job.id, latest.sequence);
    // A paused export needs the user once per pause (Q14).
    const pausing = paused(latest) && !(previous && paused(previous.job));
    const said = announce_ && (completed || pausing) ? announce(latest) : null;
    return {
      record: {
        job: latest,
        // A new outcome replaces the mark, so a paused export that then succeeds is read (Q13).
        unread:
          completed || pausing
            ? needsAttention(latest)
            : (previous?.unread ?? false),
      },
      said,
    };
  }
  event(event: StreamEvent) {
    if (event.kind === "disconnected") {
      this.staged = null;
      this.budget.release("activity:stage");
      this.publish({ stale: true });
      return;
    }
    const scope = `${event.instance_id}/${event.session_id}`;
    if (event.kind === "job_snapshot") {
      if (event.first) {
        if (this.state.scope !== scope) {
          const interrupted = this.state.scope !== null;
          this.initialized = false;
          this.terminals.clear();
          this.budget.release("activity:live");
          this.budget.release("activity:stage");
          this.publish({
            scope,
            notice: this.state.notice + (interrupted ? 1 : 0),
            jobs: new Map(),
            stale: true,
            ...(interrupted
              ? this.queue([
                  {
                    text: "The AI session ended. Transient results are unavailable.",
                    severity: "info",
                  },
                ])
              : {}),
          });
        }
        this.staged = new Map();
        this.budget.release("activity:stage");
        this.publish({ stale: true });
      }
      if (this.state.scope !== scope || !this.staged) return;
      const staged = new Map(this.staged);
      for (const job of event.jobs) {
        if (keep(job)) staged.set(job.id, job);
        else staged.delete(job.id);
      }
      if (!event.complete) {
        if (this.reserve(this.state.jobs, this.terminals, staged))
          this.staged = staged;
        return;
      }
      const terminals = new Map(this.terminals);
      const jobs = new Map<string, AIActivityRecord>();
      const said: Announcement[] = [];
      for (const [id, job] of staged) {
        const previous = this.state.jobs.get(id);
        const read =
          previous && previous.job.sequence > job.sequence ? previous.job : job;
        const merged = this.merge(read, previous, terminals, this.initialized);
        if (merged.said) said.push(merged.said);
        jobs.set(id, merged.record);
      }
      if (!this.reserve(jobs, terminals, null)) return;
      this.terminals = terminals;
      this.staged = null;
      this.initialized = true;
      this.publish({
        jobs,
        stale: false,
        capacity: false,
        ...this.queue(said),
      });
      return;
    }
    if (scope !== this.state.scope) return;
    if (event.kind === "resync_required") this.publish({ stale: true });
    // Lifecycle hints intentionally require an authoritative progress read by the owner.
  }
  observe(job: SnapshotJob) {
    const p = job.progress;
    const previous = this.state.jobs.get(job.id);
    if (!keep(job)) {
      this.remove(job.id);
      return true;
    }
    // A job without progress (import) relies on the runtime epoch for its scope.
    if (p && `${p.instance_id}/${p.session_id}` !== this.state.scope)
      return false;
    // An older observation is a benign race, not a read failure.
    if (previous && previous.job.sequence > job.sequence) return true;
    const terminals = new Map(this.terminals);
    const merged = this.merge(job, previous, terminals, true);
    const jobs = new Map(this.state.jobs);
    jobs.set(job.id, merged.record);
    if (!this.reserve(jobs, terminals, this.staged)) return false;
    this.terminals = terminals;
    this.publish({
      jobs,
      ...this.queue(merged.said ? [merged.said] : []),
    });
    return true;
  }
  markStale() {
    this.publish({ stale: true });
  }
  /** Clears staleness caused by failed single-job reads; never during a baseline or at capacity. */
  markFresh() {
    if (this.state.stale && !this.state.capacity && this.staged === null)
      this.publish({ stale: false });
  }
  remove(id: string) {
    const jobs = new Map(this.state.jobs);
    jobs.delete(id);
    if (!this.reserve(jobs, this.terminals, this.staged)) return;
    this.publish({ jobs });
  }
  dismiss(id: string) {
    const record = this.state.jobs.get(id);
    if (!record) return;
    const jobs = new Map(this.state.jobs);
    jobs.set(id, { ...record, unread: false });
    if (!this.reserve(jobs, this.terminals, this.staged)) return;
    this.publish({ jobs });
  }
  dispose() {
    this.initialized = false;
    this.staged = null;
    this.terminals.clear();
    this.budget.release("activity:live");
    this.budget.release("activity:stage");
    this.publish({
      jobs: new Map(),
      scope: null,
      stale: true,
      capacity: false,
      announcements: [],
    });
  }
}
