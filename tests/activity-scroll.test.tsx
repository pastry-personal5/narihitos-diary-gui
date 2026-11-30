// @vitest-environment jsdom
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { ActivitiesStore } from "../src/application/activities/store";
import type { SnapshotJob } from "../src/application/jobs";
import { ActivitiesPanel } from "../src/components/activities/ActivitiesPanel";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

function fixture() {
  const store = new ActivitiesStore();
  const baseline = (jobs: SnapshotJob[], session_id = "s") =>
    act(() =>
      store.event({
        kind: "job_snapshot",
        instance_id: "i",
        session_id,
        first: true,
        complete: true,
        jobs,
      }),
    );
  const view = () => (
    <ActivitiesPanel
      store={store}
      view={vi.fn()}
      cancel={vi.fn()}
      discard={vi.fn()}
      onClose={vi.fn()}
    />
  );
  const get = (title: string) =>
    screen.getByRole("region", {
      name: `${title} scroll area`,
    }) as HTMLDivElement;
  return { store, baseline, view, get };
}

function completed(id: string, completion_order: number): SnapshotJob {
  return {
    id,
    completion_order,
    state: "succeeded",
    kind: "import",
    sequence: 2,
  };
}

function geometry() {
  const rowHeight = 30;
  let height = 60;
  const callbacks = new Set<() => void>();
  vi.stubGlobal(
    "ResizeObserver",
    class {
      constructor(private resize: () => void) {
        callbacks.add(resize);
      }
      observe() {}
      disconnect() {
        callbacks.delete(this.resize);
      }
    },
  );
  vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockImplementation(
    function (this: HTMLElement) {
      return this.hasAttribute("data-activity-list") ? height : 0;
    },
  );
  vi.spyOn(HTMLElement.prototype, "scrollHeight", "get").mockImplementation(
    function (this: HTMLElement) {
      return this.querySelectorAll("li").length * rowHeight;
    },
  );
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(
    function (this: HTMLElement) {
      if (this.hasAttribute("data-activity-list"))
        return new DOMRect(0, 0, 400, height);
      if (this.localName === "ul")
        return new DOMRect(0, 0, 400, this.children.length * rowHeight);
      const row = this.closest("li");
      const list = row?.closest("[data-activity-list]");
      if (row && list) {
        const index = [...row.parentElement!.children].indexOf(row);
        return new DOMRect(
          0,
          index * rowHeight - list.scrollTop,
          400,
          rowHeight,
        );
      }
      return new DOMRect();
    },
  );
  return (next: number) => {
    height = next;
    act(() => callbacks.forEach((callback) => callback()));
  };
}

function scroll(list: HTMLElement, top: number) {
  list.scrollTop = top;
  fireEvent.scroll(list);
}

it("follows delayed history, anchors late inserts and removals, and resets on reopen or a new session", () => {
  const resize = geometry();
  const { store, baseline, view, get } = fixture();
  const running: SnapshotJob = {
    id: "live",
    kind: "import",
    sequence: 1,
    state: "running",
  };
  const jobs = Array.from({ length: 6 }, (_, i) => completed(`j${i}`, i + 2));
  const ui = render(view());
  expect(screen.queryByRole("list", { name: "Finished" })).toBeNull();
  baseline([running, ...jobs]);
  const list = get("Finished");
  const sibling = get("Happening now");
  const outer = list.closest<HTMLElement>(".activities-body")!;
  sibling.scrollTop = 8;
  outer.scrollTop = 7;
  expect(list.scrollTop).toBe(120);

  scroll(list, 35);
  act(() => store.observe(completed("late", 1)));
  expect(list.scrollTop).toBe(65);
  act(() => store.remove("j1"));
  expect(list.scrollTop).toBe(35);
  act(() => store.observe(completed("new", 12)));
  expect(list.scrollTop).toBe(35);

  scroll(list, list.scrollHeight - list.clientHeight - 0.75);
  act(() => store.observe(completed("newer", 13)));
  expect(list.scrollTop).toBe(180);
  resize(90);
  expect(list.scrollTop).toBe(150);
  expect([sibling.scrollTop, outer.scrollTop]).toEqual([8, 7]);

  scroll(list, 40);
  ui.unmount();
  render(view());
  expect(get("Finished").scrollTop).toBe(150);
  scroll(get("Finished"), 10);
  baseline(jobs, "replacement");
  expect(get("Finished").scrollTop).toBe(90);
  fireEvent.click(screen.getByRole("button", { name: "Dismiss all finished" }));
  act(() => store.observe(completed("again", 1)));
  expect(get("Finished").scrollTop).toBe(0);
});

it("keeps newer user scrolling when a completion arrives before its scroll event", () => {
  geometry();
  const { store, baseline, view, get } = fixture();
  baseline(Array.from({ length: 6 }, (_, i) => completed(`j${i}`, i + 3)));
  render(view());
  const list = get("Finished");
  expect(list.scrollTop).toBe(120);
  // WebKit can update the offset before it dispatches the scroll event.
  list.scrollTop = 40;
  act(() => store.observe(completed("late", 11)));
  expect(list.scrollTop).toBe(40);
  fireEvent.scroll(list);
  act(() => store.observe(completed("later", 12)));
  expect(list.scrollTop).toBe(40);

  // A one-pixel move is reader input even within the bottom-follow tolerance.
  list.scrollTop = 41;
  act(() => store.observe(completed("inserted-above", 2)));
  expect(list.scrollTop).toBe(41);
  fireEvent.scroll(list);
  act(() => store.observe(completed("inserted-first", 1)));
  expect(list.scrollTop).toBe(71);
});

it("keeps a focused row visible as newer completions arrive", () => {
  geometry();
  const { store, baseline, view, get } = fixture();
  baseline(Array.from({ length: 6 }, (_, i) => completed(`j${i}`, i + 1)));
  render(view());
  const list = get("Finished");
  const button = list.querySelector<HTMLButtonElement>("li:last-child button")!;
  button.focus();
  for (let i = 0; i < 4; i++)
    act(() => store.observe(completed(`new${i}`, i + 7)));
  expect(document.activeElement).toBe(button);
  expect(list.scrollTop).toBeLessThan(240);
  const bounds = button.getBoundingClientRect();
  expect(bounds.top).toBeGreaterThanOrEqual(0);
  expect(bounds.bottom).toBeLessThanOrEqual(60);

  // The reader can scroll a focused action out of view and follow the end.
  scroll(list, 240);
  act(() => store.observe(completed("latest", 11)));
  expect(list.scrollTop).toBe(270);
  expect(document.activeElement).toBe(button);
});

it("continues following after focus leaves the row that held the scroll position", () => {
  geometry();
  const { store, baseline, view, get } = fixture();
  baseline(Array.from({ length: 6 }, (_, i) => completed(`j${i}`, i + 1)));
  render(view());
  const list = get("Finished");
  const button = list.querySelector<HTMLButtonElement>("li:last-child button")!;
  button.focus();
  act(() => store.observe(completed("new", 7)));
  expect(list.scrollTop).toBe(150);
  act(() => store.observe(completed("newer", 8)));
  expect(list.scrollTop).toBe(150);

  screen.getByRole("button", { name: "Close Activities" }).focus();
  act(() => store.observe(completed("latest", 9)));
  expect(list.scrollTop).toBe(210);
});

it("scrolls the focused list with navigation keys while preserving the body and row keys", () => {
  geometry();
  const { baseline, view, get } = fixture();
  baseline(Array.from({ length: 6 }, (_, i) => completed(`j${i}`, i + 1)));
  render(view());
  const list = get("Finished");
  const body = list.closest<HTMLElement>(".activities-body")!;
  body.scrollTop = 40;
  list.focus();
  expect(fireEvent.keyDown(list, { key: "Home" })).toBe(false);
  expect(list.scrollTop).toBe(0);
  fireEvent.keyDown(list, { key: "ArrowDown" });
  expect(list.scrollTop).toBe(24);
  fireEvent.keyDown(list, { key: "PageDown" });
  expect(list.scrollTop).toBe(84);
  const action = list.querySelector<HTMLButtonElement>("li button")!;
  expect(fireEvent.keyDown(action, { key: "Home" })).toBe(true);
  expect(list.scrollTop).toBe(84);
  expect(body.scrollTop).toBe(40);
});

it("restores detail focus to its group or Close when the invoker disappears", async () => {
  geometry();
  vi.spyOn(HTMLElement.prototype, "scrollWidth", "get").mockReturnValue(500);
  const { store, baseline, view, get } = fixture();
  baseline([completed("one", 1), completed("two", 2)]);
  render(view());
  const openDetails = () =>
    fireEvent.click(screen.getAllByRole("button", { name: /^Details for/ })[0]);
  const closeDetails = () =>
    fireEvent.click(screen.getByRole("button", { name: "Close details" }));
  openDetails();
  act(() => store.remove("one"));
  closeDetails();
  await waitFor(() => expect(document.activeElement).toBe(get("Finished")));
  openDetails();
  act(() => store.remove("two"));
  closeDetails();
  await waitFor(() =>
    expect(document.activeElement).toBe(
      screen.getByRole("button", { name: "Close Activities" }),
    ),
  );
});
