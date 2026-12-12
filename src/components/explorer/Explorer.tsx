import type { IllustratedController } from "../../application/illustrated/controller";
import illustratedIcon from "../../assets/toolbar/illustrated-create.png";
import type { SourceTrashController } from "../../application/trash/source-controller";
import { useRef, useState } from "react";
import type {
  CalendarAction,
  CalendarDay,
} from "../../application/navigation/contracts";
import dateIcon from "../../assets/tab-date.png";
import snippetIcon from "../../assets/tab-snippet.png";
import draftIcon from "../../assets/tab-draft.png";
import entryIcon from "../../assets/tab-entry.png";
import previousMonthIcon from "../../assets/navigation/previous-month.png";
import nextMonthIcon from "../../assets/navigation/next-month.png";
import { snippetLabels } from "../../application/navigation/snippet-label";
import { SymbolLabel } from "../Symbol";
import { CandidateTable } from "./CandidateTable";
import { DiaryDateTree } from "./DiaryDateTree";
import { SnippetTable } from "./SnippetTable";
import type { NavigationModel } from "../../application/navigation/model";
import type { GenerationController } from "../../application/generation/controller";

const views = [
  "Date tab",
  "Snippet tab",
  "Draft tab",
  "Entry tab",
  "Illustrated tab",
] as const;
const viewIcons = {
  "Date tab": dateIcon,
  "Snippet tab": snippetIcon,
  "Draft tab": draftIcon,
  "Entry tab": entryIcon,
  "Illustrated tab": illustratedIcon,
};
const weekdays = [
  "Sunday",
  "Monday",
  "Tuesday",
  "Wednesday",
  "Thursday",
  "Friday",
  "Saturday",
];

function calendarWeeks(days: CalendarDay[]) {
  const weeks: CalendarDay[][] = [];
  for (const day of days) {
    if (weeks.length === 0 || day.weekday === 0) weeks.push([]);
    weeks[weeks.length - 1].push(day);
  }
  return weeks;
}

export function Explorer({
  model,
  sourceTrash,
  generator,
  illustrated,
  hidden,
}: {
  model: NavigationModel;
  sourceTrash: SourceTrashController;
  generator: GenerationController;
  illustrated?: IllustratedController;
  hidden?: boolean;
}) {
  const [view, setView] = useState<(typeof views)[number]>("Date tab");
  const entryActive = !hidden && view === "Entry tab";
  const illustratedActive = !hidden && view === "Illustrated tab";
  const date = model.resources.selectedDate;
  const calendar = model.calendar;
  const [focusDate, setFocusDate] = useState<string | null>(null);
  const grid = useRef<HTMLDivElement>(null);
  const activeDate = calendar?.days.some((day) => day.date === focusDate)
    ? focusDate
    : calendar?.anchor;
  async function moveFocus(from: string, action: CalendarAction) {
    const result = await model.browse(from, action);
    if (!result) return;
    setFocusDate(result.anchor);
    requestAnimationFrame(() =>
      grid.current
        ?.querySelector<HTMLButtonElement>(`[data-date="${result.anchor}"]`)
        ?.focus(),
    );
  }
  const context = date ? model.imports.view(date) : null;
  const labels = snippetLabels(context?.page?.items ?? []);
  const groups = context?.page?.groups ?? [];
  return (
    <aside aria-label="Explorer" className="explorer">
      <h2>Explorer</h2>
      <div aria-label="Explorer tabs" className="explorer-tabs">
        {views.map((name) => (
          <button
            key={name}
            aria-pressed={view === name}
            title={name}
            onClick={() => setView(name)}
          >
            <span
              aria-hidden="true"
              className="symbol"
              style={{
                maskImage: `url(${viewIcons[name]})`,
                WebkitMaskImage: `url(${viewIcons[name]})`,
              }}
            />
            <span className="visually-hidden">{name}</span>
          </button>
        ))}
      </div>
      {view === "Date tab" && (
        <>
          <label>
            Date{" "}
            <input
              type="date"
              value={date ?? ""}
              disabled={!calendar || model.resources.transitioning}
              onChange={(e) => {
                if (e.target.value) void model.chooseDate(e.target.value);
              }}
            />
          </label>
          <button disabled={!calendar} onClick={() => void model.today()}>
            Today
          </button>
          {model.calendarLoading && <p role="status">Loading calendar…</p>}
          {model.calendarError && (
            <p role="alert">
              {model.calendarError}{" "}
              <button onClick={() => void model.browse()}>
                Retry calendar
              </button>
            </p>
          )}
          {calendar && (
            <>
              <div className="calendar-heading">
                <button
                  type="button"
                  className="calendar-month-button"
                  aria-label="Previous month"
                  title="Previous month"
                  disabled={!calendar.previous_month}
                  onClick={() =>
                    void model.browse(calendar.anchor, "previous_month")
                  }
                >
                  <span
                    aria-hidden="true"
                    className="bitmap-icon"
                    style={{
                      maskImage: `url(${previousMonthIcon})`,
                      WebkitMaskImage: `url(${previousMonthIcon})`,
                    }}
                  />
                </button>
                <strong>
                  {calendar.year}-{String(calendar.month).padStart(2, "0")}
                </strong>
                <button
                  type="button"
                  className="calendar-month-button"
                  aria-label="Next month"
                  title="Next month"
                  disabled={!calendar.next_month}
                  onClick={() =>
                    void model.browse(calendar.anchor, "next_month")
                  }
                >
                  <span
                    aria-hidden="true"
                    className="bitmap-icon"
                    style={{
                      maskImage: `url(${nextMonthIcon})`,
                      WebkitMaskImage: `url(${nextMonthIcon})`,
                    }}
                  />
                </button>
              </div>
              <div
                ref={grid}
                role="grid"
                aria-label={`Calendar ${calendar.year}-${String(calendar.month).padStart(2, "0")}`}
                className="calendar-grid"
              >
                <div role="row" className="calendar-row">
                  {weekdays.map((weekday) => (
                    <span
                      role="columnheader"
                      aria-label={weekday}
                      key={weekday}
                    >
                      {weekday.slice(0, 2)}
                    </span>
                  ))}
                </div>
                {calendarWeeks(calendar.days).map((week) => (
                  <div role="row" className="calendar-row" key={week[0].date}>
                    {week.map((day) => (
                      <button
                        type="button"
                        role="gridcell"
                        key={day.date}
                        aria-selected={date === day.date}
                        aria-label={day.date}
                        aria-colindex={day.weekday + 1}
                        data-date={day.date}
                        style={{ gridColumn: day.weekday + 1 }}
                        tabIndex={day.date === activeDate ? 0 : -1}
                        onFocus={() => setFocusDate(day.date)}
                        onKeyDown={(e) => {
                          const action: Record<string, CalendarAction> = {
                            ArrowLeft: "previous_day",
                            ArrowRight: "next_day",
                            ArrowUp: "previous_week",
                            ArrowDown: "next_week",
                          };
                          if (action[e.key] && !e.nativeEvent.isComposing) {
                            e.preventDefault();
                            void moveFocus(day.date, action[e.key]);
                          }
                        }}
                        onClick={() => void model.chooseDate(day.date)}
                      >
                        {day.day}
                      </button>
                    ))}
                  </div>
                ))}
              </div>
            </>
          )}
        </>
      )}
      {view === "Snippet tab" && (
        <div data-snippet-tree>
          <button
            disabled={
              !date ||
              context?.phase === "running" ||
              context?.phase === "loading" ||
              context?.phase === "admitting"
            }
            onClick={() => date && void model.imports.refresh(date)}
          >
            <SymbolLabel name="arrow.clockwise" label="Refresh snippets" />
          </button>
          {context && (
            <>
              <p role="status">
                {context.phase === "running" || context.phase === "admitting"
                  ? "Import in progress…"
                  : context.phase === "loading"
                    ? "Loading snippets…"
                    : context.stale
                      ? "Results are stale. Refresh to use them."
                      : context.phase === "cancelled"
                        ? "Import cancelled."
                        : context.page?.incomplete
                          ? "Scan incomplete; some sources may be missing."
                          : context.partial
                            ? "More results are available."
                            : ""}
              </p>
              {context.error && (
                <p role="alert">
                  Import could not be completed ({context.error}).{" "}
                  <button
                    onClick={() => date && void model.imports.retry(date)}
                  >
                    Retry import
                  </button>
                </p>
              )}
              {context.resolutionSaved && (
                <p>Timestamp choice saved. A new import applies it.</p>
              )}
              {context.page?.reimport_required && (
                <p>Re-import to see groups and open sources.</p>
              )}
              {context.page && context.items.length === 0 && (
                <p>No snippets found.</p>
              )}
              <SnippetTable
                model={model}
                sourceTrash={sourceTrash}
                context={context}
                date={date}
                labels={labels}
                groups={groups}
              />
              {context.page?.next_cursor != null && (
                <button
                  disabled={context.phase === "loading"}
                  onClick={() => date && void model.imports.loadMore(date)}
                >
                  Load more snippets
                </button>
              )}
              {(context.phase === "running" ||
                context.phase === "admitting") && (
                <button onClick={() => date && void model.imports.cancel(date)}>
                  Cancel import
                </button>
              )}
            </>
          )}
        </div>
      )}
      {view === "Draft tab" && (
        <>
          {date ? (
            <button onClick={() => void model.resources.openAuthentic(date)}>
              Open Authentic · {date}
            </button>
          ) : (
            <p>Select a date.</p>
          )}
          <CandidateTable
            key={date ?? "no-date"}
            controller={generator}
            resources={model.resources}
            date={date}
          />
        </>
      )}
      {illustrated && (
        <section
          aria-label="Illustrated diaries"
          hidden={view !== "Illustrated tab"}
        >
          <button
            disabled={illustrated.state.loading}
            onClick={() => void illustrated.refresh()}
          >
            Refresh Illustrated diaries
          </button>
          {illustrated.state.loading && (
            <p role="status">Loading Illustrated diaries…</p>
          )}
          {illustrated.state.error && (
            <p role="alert">{illustrated.state.error}</p>
          )}
          {!illustrated.state.loading &&
            !illustrated.state.error &&
            illustrated.state.dates.length === 0 && (
              <p>
                No Illustrated diaries yet. Save an Authentic diary, then choose
                Create Illustrated Diary.
              </p>
            )}
          <DiaryDateTree
            active={illustratedActive}
            today={calendar?.today}
            items={
              illustratedActive
                ? illustrated.state.dates.map((date) => ({ date }))
                : []
            }
            label="Illustrated dates"
            onOpen={(day) => void illustrated.open(day)}
          />
        </section>
      )}
      <section hidden={view !== "Entry tab"}>
        {model.catalog.loading && <p role="status">Loading saved dates…</p>}
        {!model.catalog.loading &&
          !model.catalog.error &&
          model.catalog.items.length === 0 && <p>No saved dates yet.</p>}
        <DiaryDateTree
          active={entryActive}
          today={calendar?.today}
          items={model.catalog.items}
          label="Saved dates"
          onOpen={(day) => void model.chooseDate(day)}
          loadNextPage={
            model.catalog.cursor &&
            !model.catalog.loading &&
            !model.catalog.error
              ? () => void model.catalog.more()
              : undefined
          }
        />
        {model.catalog.error && (
          <p role="alert">
            {model.catalog.error}{" "}
            <button onClick={() => void model.catalog.refresh()}>
              Retry saved dates
            </button>
          </p>
        )}
        {model.catalog.cursor && (
          <button
            disabled={model.catalog.loading}
            onClick={() => void model.catalog.more()}
          >
            Load more dates
          </button>
        )}
      </section>
    </aside>
  );
}
