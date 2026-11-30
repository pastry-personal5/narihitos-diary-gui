import {
  useLayoutEffect,
  useRef,
  useState,
  useSyncExternalStore,
  type ReactNode,
} from "react";
import type {
  ActivitiesStore,
  ActivityRecord,
} from "../../application/activities/store";
import type { SnapshotJob } from "../../application/jobs";
import { agentProgress } from "../../application/jobs";
import {
  KIND_LABEL,
  groups,
  hasResults,
  jobDate,
  laneOf,
  rowFact,
  uncertain,
  type ActivityRow,
  type Lane,
} from "../../application/activities/rows";
import { ActivityGroupList } from "./ActivityGroupList";

const PHASE_LABEL: Record<string, string> = {
  preparing_context: "Preparing your text",
  starting_agent: "Starting the AI Agent",
  waiting_for_output: "Waiting for a response",
  receiving_output: "Receiving the response",
  validating_output: "Checking the response",
  between_candidates: "Preparing the next candidate",
  stopping: "Stopping the request",
  finished: "Finished",
};
export type ActivityDetail = { title: string; label: string; parts: string[] };

/** One row on one line, actions right-aligned; Detail appears only when the text is cut off. */
function ActivityLine({
  jobId,
  label,
  lane,
  finished,
  parts,
  onDetail,
  children,
}: {
  jobId?: string;
  label: string;
  lane: Lane;
  finished: boolean;
  parts: string[];
  onDetail?: ActivityListProps["onDetail"];
  children: ReactNode;
}) {
  const line = useRef<HTMLSpanElement>(null);
  const [long, setLong] = useState(false);
  const text = parts.join(" · ");
  useLayoutEffect(() => {
    const element = line.current;
    if (!element) return;
    const check = () => setLong(element.scrollWidth > element.clientWidth);
    check();
    // The native Activities window is another realm; observe with its own ResizeObserver.
    const Observer = element.ownerDocument.defaultView?.ResizeObserver;
    if (!Observer) return;
    const observer = new Observer(check);
    observer.observe(element);
    return () => observer.disconnect();
  }, [text]);
  return (
    <li className="activity-row" data-job-id={jobId}>
      <span className="activity-lane">{lane}</span>
      <span
        ref={line}
        className="activity-line"
        title={long ? text : undefined}
      >
        {text}
      </span>
      <span className="activity-actions">
        {long && onDetail && (
          <button
            aria-label={`Details for ${label}`}
            aria-haspopup="dialog"
            onClick={(event) =>
              onDetail(
                {
                  title: finished ? "Completed task details" : "Task details",
                  label,
                  parts,
                },
                event.currentTarget,
              )
            }
          >
            Detail
          </button>
        )}
        {children}
      </span>
    </li>
  );
}

const live = (job: SnapshotJob) => ["queued", "running"].includes(job.state);
/** Kind and date, for row text and accessible action names. */
const name = (job: SnapshotJob) =>
  `${KIND_LABEL[job.kind]} ${jobDate(job) ?? ""}`.trim();
/** Rows for every job kind with explicit actions; feature controllers own their own results. */
type ActivityListProps = Parameters<typeof ActivityList>[0];

export function ActivityList({
  store,
  view,
  cancel,
  discard,
  open,
  openRenders,
  dismiss,
  retry,
  onDetail,
}: {
  store: ActivitiesStore;
  view: (job: SnapshotJob) => Promise<boolean>;
  cancel: (job: SnapshotJob) => Promise<void>;
  discard: (job: SnapshotJob) => Promise<void>;
  /** Open origin: the date, AI Chat or the Export dialog. */
  open?: (job: SnapshotJob) => Promise<unknown>;
  /** The Illustrated tab for a date's queued photos. */
  openRenders?: (date: string) => Promise<unknown>;
  /** Removes a finished row; never its results. */
  dismiss?: (job: SnapshotJob) => void;
  retry?: () => void;
  /** Opens the detail overlay for a row whose line does not fit. */
  onDetail?: (detail: ActivityDetail, invoker: HTMLButtonElement) => void;
}) {
  const state = useSyncExternalStore(store.subscribe, () => store.state);
  const [error, setError] = useState(false);
  const act = (work: () => Promise<unknown>) => {
    setError(false);
    void work().catch(() => setError(true));
  };
  const remove = dismiss ?? ((job: SnapshotJob) => store.remove(job.id));
  const records = [...state.jobs.values()];
  const active = records.filter((r) => live(r.job));
  const unread = records.filter((r) => r.unread).length;
  const row = (r: ActivityRow<ActivityRecord>) => {
    if (r.kind === "renders")
      return (
        <ActivityLine
          key={`renders-${r.date}`}
          label={`Queued Illustrated photos ${r.date}`}
          lane="Image"
          finished={false}
          parts={[
            `${r.count} photos queued for ${r.date}`,
            "Discard on the Illustrated tab stops the whole set. Cancelling the running photo starts the next one.",
          ]}
          onDetail={onDetail}
        >
          {openRenders && (
            <button
              aria-label={`Open queued Illustrated photos ${r.date}`}
              disabled={state.stale}
              onClick={() => act(() => openRenders(r.date))}
            >
              Open
            </button>
          )}
        </ActivityLine>
      );
    const { job, unread } = r.record;
    const p = job.progress;
    const agent = agentProgress(job);
    const running = live(job);
    const finished = !running;
    const label = name(job);
    const canOpen =
      !!open &&
      !!job.origin &&
      job.kind !== "paragraph_review" &&
      !(finished && hasResults(job)) &&
      !("chat_id" in job.origin && job.kind !== "chat");
    const parts = [
      `${KIND_LABEL[job.kind]} · ${jobDate(job) ?? "No date"} · ${rowFact(job)}${unread ? " · Unread" : ""}`,
    ];
    if (agent) {
      parts.push(
        `Profile: ${agent.profile_id} · Writing Language: ${agent.locale}`,
        `${PHASE_LABEL[agent.phase ?? ""] ?? "Preparing"} · ${
          job.state === "queued"
            ? "Waiting in queue"
            : `${Math.floor(agent.elapsed_ms / 1000)}s elapsed`
        }${
          agent.last_agent_activity_at === null
            ? " · Waiting for the AI Agent to respond"
            : " · Response received from the AI Agent"
        }${
          running && !state.stale && (agent.silence_ms ?? 0) >= 30_000
            ? " · Still waiting for the agent; you can keep editing or cancel."
            : ""
        }${
          agent.cancellation_requested
            ? " · Stopping; waiting for the AI Agent to finish"
            : ""
        }`,
      );
    }
    if (agent?.kind === "generation")
      parts.push(
        `${agent.ready_count} ready · ${agent.failed_count} failed · ${agent.cancelled_count} cancelled · ${agent.not_started_count} not started of ${agent.requested_count}`,
      );
    if (job.kind === "illustrated_render" && running)
      parts.push(
        "Cancelling this photo starts the next queued photo. Discard on the Illustrated tab stops the whole set.",
      );
    if (uncertain(job))
      parts.push(
        "The destination may or may not have been written. Open the export to check and resolve it.",
      );
    if (job.state === "failed" && !uncertain(job))
      parts.push(
        `${
          job.kind === "illustrated"
            ? "Illustrated creation failed. Any previous published version is preserved."
            : agent
              ? "The AI Agent could not finish this request. Any completed candidates remain available."
              : "This activity could not finish."
        } Check Global Messages for details before trying again.`,
      );
    if (job.state === "cancelled")
      parts.push(
        `This activity was stopped.${
          job.kind === "illustrated"
            ? " Any previous published version is preserved."
            : agent
              ? " Completed candidates remain available."
              : ""
        }`,
      );
    return (
      <ActivityLine
        key={job.id}
        jobId={job.id}
        label={label}
        lane={laneOf(job)}
        finished={finished}
        parts={parts}
        onDetail={onDetail}
      >
        {running && (
          <button
            aria-label={`Cancel ${label}`}
            disabled={
              state.stale ||
              !!agent?.cancellation_requested ||
              (p?.kind === "illustrated" && p.phase === "stopping")
            }
            onClick={() => act(() => cancel(job))}
          >
            Cancel
          </button>
        )}
        {canOpen && (
          <button
            aria-label={`Open ${label}`}
            disabled={state.stale}
            onClick={() =>
              act(async () => {
                // Only a row that actually opened counts as seen, as for View results.
                if (
                  (await open(job)) !== false &&
                  store.state.scope === state.scope
                )
                  store.dismiss(job.id);
              })
            }
          >
            Open
          </button>
        )}
        {finished && hasResults(job) && (
          <button
            aria-label={`View results for ${label}`}
            disabled={state.stale}
            onClick={() =>
              act(() =>
                view(job).then((opened) => {
                  if (opened && store.state.scope === state.scope)
                    store.dismiss(job.id);
                }),
              )
            }
          >
            View results
          </button>
        )}
        {finished && (
          <button aria-label={`Dismiss ${label}`} onClick={() => remove(job)}>
            Dismiss
          </button>
        )}
        {finished && job.kind === "generation" && (
          <button
            disabled={state.stale}
            onClick={() => act(() => discard(job))}
          >
            Discard generation results
          </button>
        )}
      </ActivityLine>
    );
  };
  return (
    <div className="activity-details">
      <p>
        {active.length} {state.stale ? "previously active" : "active"} ·{" "}
        {unread} unread results
      </p>
      {error && (
        <p role="alert">
          The action could not be completed. Retry when connected.
        </p>
      )}
      {state.capacity && (
        <p role="alert">
          This session is running out of space. Discard generation results you
          no longer need or close unused tabs, then reconnect.{" "}
          {retry && <button onClick={retry}>Retry activity</button>}
        </p>
      )}
      {state.stale && (
        <p>
          The connection is interrupted. The activity below may be out of date.
          Reconnect to check what is still running.{" "}
          {retry && <button onClick={retry}>Reconnect</button>}
        </p>
      )}
      <section className="activity-groups" aria-label="Activities details">
        {records.length === 0 && (
          <p>
            No activities yet. Send a message in AI Chat, generate candidates,
            export or import to see them here.
          </p>
        )}
        {groups(records).map((group) => (
          <section
            className="activity-group"
            key={group.title}
            aria-label={group.title}
          >
            <h3>
              {group.title}
              {group.title === "Finished" && (
                <>
                  {" "}
                  <button
                    onClick={() =>
                      group.rows.forEach(
                        (r) => r.kind === "job" && remove(r.record.job),
                      )
                    }
                  >
                    Dismiss all finished
                  </button>
                </>
              )}
            </h3>
            <ActivityGroupList
              key={group.title === "Finished" ? state.scope : group.title}
              title={group.title}
            >
              {group.rows.map(row)}
            </ActivityGroupList>
          </section>
        ))}
      </section>
    </div>
  );
}
