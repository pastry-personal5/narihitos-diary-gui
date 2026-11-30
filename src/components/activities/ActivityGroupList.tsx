import {
  useCallback,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";
import type { ActivityGroupTitle } from "../../application/activities/rows";

const BOTTOM_TOLERANCE = 2;
const OFFSET_TOLERANCE = 0.5;
type VisibleRow = { id: string; offset: number };
type ReadingPosition = {
  following: boolean;
  top: number;
  height: number;
  max: number;
  rows: VisibleRow[];
  visibleFocus: Element | null;
};

const maximum = (list: HTMLDivElement) =>
  Math.max(0, list.scrollHeight - list.clientHeight);

function visibleAction(list: HTMLDivElement, content: HTMLUListElement) {
  const focus = list.ownerDocument.activeElement;
  if (!focus || !content.contains(focus)) return null;
  const viewport = list.getBoundingClientRect();
  const bounds = focus.getBoundingClientRect();
  return bounds.top >= viewport.top && bounds.bottom <= viewport.bottom
    ? focus
    : null;
}

function position(
  list: HTMLDivElement,
  content: HTMLUListElement,
  following: boolean,
): ReadingPosition {
  const { top, bottom } = list.getBoundingClientRect();
  const rows: VisibleRow[] = [];
  if (!following) {
    // Rows are in visual order. Find the first visible row without scanning history.
    let start = 0;
    let end = content.children.length;
    while (start < end) {
      const middle = Math.floor((start + end) / 2);
      if (content.children[middle].getBoundingClientRect().bottom <= top)
        start = middle + 1;
      else end = middle;
    }
    for (let i = start; i < content.children.length; i++) {
      const row = content.children[i];
      const bounds = row.getBoundingClientRect();
      if (bounds.top >= bottom) break;
      const id = row.getAttribute("data-job-id");
      if (id !== null) rows.push({ id, offset: bounds.top - top });
    }
  }
  return {
    following,
    rows,
    top: list.scrollTop,
    height: list.clientHeight,
    max: maximum(list),
    visibleFocus: visibleAction(list, content),
  };
}

function anchoredTop(
  list: HTMLDivElement,
  content: HTMLUListElement,
  previous: ReadingPosition,
) {
  const rows = new Map(
    Array.from(content.children, (row) => [
      row.getAttribute("data-job-id"),
      row,
    ]),
  );
  for (const { id, offset } of previous.rows) {
    const row = rows.get(id);
    if (row)
      return (
        list.scrollTop +
        row.getBoundingClientRect().top -
        list.getBoundingClientRect().top -
        offset
      );
  }
  return previous.top;
}

/** Return the nearest offset that reveals a focused action in this list. */
function reveal(list: HTMLDivElement, target: Element, next: number) {
  const viewport = list.getBoundingClientRect();
  const bounds = target.getBoundingClientRect();
  const top = list.scrollTop + bounds.top - viewport.top - list.clientTop;
  const bottom = top + bounds.height;
  return Math.min(top, Math.max(bottom - list.clientHeight, next));
}

export function ActivityGroupList({
  title,
  children,
}: {
  title: ActivityGroupTitle;
  children: ReactNode;
}) {
  const viewport = useRef<HTMLDivElement>(null);
  const content = useRef<HTMLUListElement>(null);
  const reading = useRef<ReadingPosition | null>(null);
  const [overflowing, setOverflowing] = useState(false);
  const finished = title === "Finished";

  const adjust = useCallback(() => {
    const list = viewport.current;
    const rows = content.current;
    if (!list || !rows) return;
    const group = list.parentElement;
    if (group) {
      const height = Math.ceil(rows.getBoundingClientRect().height);
      const frame = Math.ceil(
        group.getBoundingClientRect().height -
          list.getBoundingClientRect().height,
      );
      const firstRow = Math.ceil(
        rows.firstElementChild?.getBoundingClientRect().height ?? 0,
      );
      group.style.setProperty("--activity-frame", `${frame}px`);
      group.style.setProperty("--activity-content", `${height}px`);
      group.style.setProperty("--activity-first-row", `${firstRow}px`);
    }
    const max = maximum(list);
    setOverflowing(max > 0);
    if (!finished) return;

    const previous = reading.current;
    // Input can move the viewport before WebKit dispatches its scroll event.
    // A shrink can also clamp scrollTop, so compare against the clamped offset.
    const currentTop = Math.max(0, Math.min(list.scrollTop, max));
    if (
      previous &&
      Math.abs(currentTop - Math.min(previous.top, max)) > OFFSET_TOLERANCE
    ) {
      reading.current = position(
        list,
        rows,
        max - currentTop <= BOTTOM_TOLERANCE,
      );
      return;
    }
    const following = max === 0 || (previous?.following ?? true);
    let next = following || !previous ? max : anchoredTop(list, rows, previous);
    const focus = list.ownerDocument.activeElement;
    if (
      max > 0 &&
      focus &&
      rows.contains(focus) &&
      (previous?.visibleFocus === focus || visibleAction(list, rows) === focus)
    ) {
      // A focused action can hold the offset temporarily while following.
      next = reveal(list, focus, next);
    }
    const offset = Math.max(0, Math.min(next, max));
    if (Math.abs(list.scrollTop - offset) > OFFSET_TOLERANCE)
      list.scrollTop = offset;
    reading.current = position(list, rows, following);
  }, [finished]);

  useLayoutEffect(() => adjust());
  useLayoutEffect(() => {
    const list = viewport.current;
    const rows = content.current;
    const Observer = list?.ownerDocument.defaultView?.ResizeObserver;
    if (!list || !rows || !Observer) return;
    const observer = new Observer(adjust);
    observer.observe(list);
    observer.observe(rows);
    const heading = list.previousElementSibling;
    if (heading) observer.observe(heading);
    return () => observer.disconnect();
  }, [adjust]);

  return (
    <div
      ref={viewport}
      className="activity-list-scroll"
      data-activity-list={title}
      role="region"
      aria-label={`${title} scroll area`}
      tabIndex={overflowing ? 0 : -1}
      onFocus={(event) => {
        const rows = content.current;
        if (finished && rows && reading.current)
          reading.current.visibleFocus = visibleAction(
            event.currentTarget,
            rows,
          );
      }}
      onKeyDown={(event) => {
        const list = event.currentTarget;
        if (
          !overflowing ||
          event.target !== list ||
          event.nativeEvent.isComposing ||
          event.altKey ||
          event.ctrlKey ||
          event.metaKey ||
          event.shiftKey
        )
          return;
        // WebKit can otherwise scroll the containing body when both are scrollable.
        const max = maximum(list);
        const next: Record<string, number> = {
          ArrowDown: list.scrollTop + 24,
          ArrowUp: list.scrollTop - 24,
          PageDown: list.scrollTop + list.clientHeight,
          PageUp: list.scrollTop - list.clientHeight,
          Home: 0,
          End: max,
        };
        if (!Object.hasOwn(next, event.key)) return;
        event.preventDefault();
        list.scrollTop = Math.max(0, Math.min(next[event.key], max));
      }}
      onScroll={(event) => {
        const list = event.currentTarget;
        const rows = content.current;
        if (!finished || !rows) return;
        const previous = reading.current;
        const max = maximum(list);
        if (previous?.height !== list.clientHeight || previous.max !== max) {
          adjust();
          return;
        }
        if (Math.abs(previous.top - list.scrollTop) <= OFFSET_TOLERANCE) return;
        reading.current = position(
          list,
          rows,
          max - list.scrollTop <= BOTTOM_TOLERANCE,
        );
      }}
    >
      <ul ref={content} aria-label={title}>
        {children}
      </ul>
    </div>
  );
}
