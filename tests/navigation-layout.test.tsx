import { appAdapters } from "../src/composition";
// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from "vitest";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { useState } from "react";
import { App } from "../src/components/App";
import { PaneSeparator } from "../src/components/standard-layout/PaneSeparator";
import { GlobalMessages } from "../src/components/global-messages/GlobalMessages";
import { GlobalMessagesStore } from "../src/application/global-messages/store";
import { navigationFake } from "./navigation-fake";
import { settingsFake } from "./settings-fake";
import type { Bridge } from "../src/application/bridge";
import type { AuthenticPage } from "../src/application/authentic/contracts";
import { connectFromSettings } from "./server-connection";
import { deferred, illustratedEntry } from "./illustrated-fixtures";

afterEach(cleanup);

function Fixture({ reverse = false }: { reverse?: boolean }) {
  const [value, setValue] = useState(200);
  return (
    <PaneSeparator
      label="Sep"
      orientation="vertical"
      min={160}
      max={480}
      value={value}
      change={setValue}
      reverse={reverse}
    />
  );
}
function drag(el: HTMLElement, from: number, to: number) {
  // jsdom lacks pointer capture; stub it so the handler path matches a browser.
  el.setPointerCapture = vi.fn();
  el.releasePointerCapture = vi.fn();
  fireEvent.pointerDown(el, { pointerId: 1, button: 0, clientX: from });
  fireEvent.pointerMove(el, { pointerId: 1, clientX: to });
  return () => fireEvent.pointerUp(el, { pointerId: 1 });
}

describe("N01 pane separators", () => {
  it("clamps pointer drags to the usable range in both directions", () => {
    render(<Fixture />);
    const sep = screen.getByRole("separator", { name: "Sep" });
    const up = drag(sep, 0, 5000);
    expect(sep.getAttribute("data-dragging")).toBe("true");
    expect(sep.getAttribute("aria-valuenow")).toBe("480");
    fireEvent.pointerMove(sep, { pointerId: 1, clientX: -5000 });
    expect(sep.getAttribute("aria-valuenow")).toBe("160");
    up();
    expect(sep.hasAttribute("data-dragging")).toBe(false);
    // After release, further moves do nothing.
    fireEvent.pointerMove(sep, { pointerId: 1, clientX: 300 });
    expect(sep.getAttribute("aria-valuenow")).toBe("160");
  });
  it("inverts pointer direction for a right-hand pane and ignores other buttons/pointers", () => {
    render(<Fixture reverse />);
    const sep = screen.getByRole("separator", { name: "Sep" });
    drag(sep, 100, 60);
    expect(sep.getAttribute("aria-valuenow")).toBe("240");
    fireEvent.pointerMove(sep, { pointerId: 2, clientX: 0 });
    expect(sep.getAttribute("aria-valuenow")).toBe("240");
    fireEvent.pointerCancel(sep, { pointerId: 1 });
    expect(sep.hasAttribute("data-dragging")).toBe(false);
    fireEvent.pointerMove(sep, { pointerId: 1, clientX: 0 });
    expect(sep.getAttribute("aria-valuenow")).toBe("240");
    fireEvent.pointerDown(sep, { pointerId: 3, button: 2, clientX: 0 });
    fireEvent.pointerMove(sep, { pointerId: 3, clientX: 90 });
    expect(sep.getAttribute("aria-valuenow")).toBe("240");
  });
  it("ignores arrow keys during IME composition and off-axis keys", () => {
    render(<Fixture />);
    const sep = screen.getByRole("separator", { name: "Sep" });
    fireEvent.keyDown(sep, { key: "ArrowRight", isComposing: true });
    fireEvent.keyDown(sep, { key: "ArrowUp" });
    expect(sep.getAttribute("aria-valuenow")).toBe("200");
    fireEvent.keyDown(sep, { key: "ArrowLeft" });
    expect(sep.getAttribute("aria-valuenow")).toBe("190");
  });
});

describe("N01 Standard Layout containment", () => {
  const status = {
    instance_id: "i",
    workspace_key: "w",
    server_version: "1.0.0",
    api_version: 1 as const,
    api_minor: 0,
    storage_ready: true,
    capabilities: ["status", "sessions", "jobs", "events"],
  };
  const bridge = (): Bridge =>
    ({
      ...navigationFake(),
      ...settingsFake(),
      metadata: async () => ({ version: "1.0.0" }),
      connect: async () => status,
      status: async () => status,
      watch: async () => async () => {},
      listAuthentic: async () => ({ items: [], next_cursor: null }),
    }) as unknown as Bridge;

  it("places Global Messages inside the editor column and drives the grid from separators", () => {
    render(<App adapters={appAdapters} bridge={bridge()} />);
    const messages = screen.getByLabelText("Global Messages");
    const editorColumn = messages.closest(".tabbed-editor");
    expect(editorColumn).toBeTruthy();
    expect(editorColumn?.contains(screen.getByLabelText("Editor tabs"))).toBe(
      true,
    );
    expect(
      screen.getByLabelText("Explorer").closest(".tabbed-editor"),
    ).toBeNull();
    expect(
      screen.getByLabelText("AI Chat").closest(".tabbed-editor"),
    ).toBeNull();

    const workspace = document.querySelector<HTMLElement>(".main-content")!;
    const explorer = screen.getByRole("separator", { name: "Resize Explorer" });
    expect(explorer.getAttribute("aria-valuenow")).toBe("440");
    expect(workspace.style.gridTemplateColumns).toMatch(/^48px 440px 6px /);
    for (let i = 0; i < 100; i++)
      fireEvent.keyDown(explorer, { key: "ArrowRight" });
    expect(explorer.getAttribute("aria-valuenow")).toBe("480");
    expect(workspace.style.gridTemplateColumns).toMatch(/^48px 480px 6px /);

    const chat = screen.getByRole("separator", { name: "Resize AI Chat" });
    expect(chat.getAttribute("aria-valuenow")).toBe("480");
    for (let i = 0; i < 100; i++)
      fireEvent.keyDown(chat, { key: "ArrowRight" });
    expect(chat.getAttribute("aria-valuenow")).toBe("160");
    // The editor column keeps a minimum track so a small window never collapses it.
    expect(workspace.style.gridTemplateColumns).toContain("minmax(220px, 1fr)");

    const height = screen.getByRole("separator", {
      name: "Resize Global Messages",
    });
    for (let i = 0; i < 100; i++)
      fireEvent.keyDown(height, { key: "ArrowDown" });
    expect(height.getAttribute("aria-valuenow")).toBe("80");
    for (let i = 0; i < 100; i++) fireEvent.keyDown(height, { key: "ArrowUp" });
    expect(height.getAttribute("aria-valuenow")).toBe("320");
    expect(messages.style.height).toBe("320px");
  });

  const today = "2026-12-05";
  async function openExplorer(overrides: Partial<Bridge> = {}) {
    const navigation = navigationFake();
    render(
      <App
        adapters={appAdapters}
        bridge={{
          ...bridge(),
          getCalendar: async (anchor, action) => ({
            ...(await navigation.getCalendar(
              action === "previous_month" ? "2026-11-01" : (anchor ?? today),
              action,
            )),
            today,
            previous_month: "2026-11-01",
          }),
          loadAuthentic: async (date) => ({
            date,
            body: "",
            exists: false,
            revision: null,
          }),
          ...overrides,
        }}
      />,
    );
    connectFromSettings();
    await screen.findByText("Connected");
    fireEvent.click(screen.getByRole("button", { name: "Go back" }));
    return within(screen.getByRole("complementary", { name: "Explorer" }));
  }

  it("aligns month dates with weekday headers and keeps calendar focus across weeks", async () => {
    const explorer = await openExplorer();
    const calendar = within(await explorer.findByRole("grid"));
    const headers = calendar.getAllByRole("columnheader");
    expect(headers.map((header) => header.getAttribute("aria-label"))).toEqual([
      "Sunday",
      "Monday",
      "Tuesday",
      "Wednesday",
      "Thursday",
      "Friday",
      "Saturday",
    ]);
    const rows = calendar.getAllByRole("row");
    expect(
      within(rows[1])
        .getAllByRole("gridcell")
        .map((day) => day.style.gridColumn),
    ).toEqual(["3", "4", "5", "6", "7"]);
    expect(within(rows[2]).getAllByRole("gridcell")[0].style.gridColumn).toBe(
      "1",
    );

    const saturday = calendar.getByRole("gridcell", { name: today });
    const sunday = calendar.getByRole("gridcell", { name: "2026-12-06" });
    act(() => saturday.focus());
    fireEvent.keyDown(saturday, { key: "ArrowRight" });
    await waitFor(() => expect(document.activeElement).toBe(sunday));
    expect(saturday.getAttribute("aria-selected")).toBe("true");
    fireEvent.click(sunday);
    await waitFor(() =>
      expect(sunday.getAttribute("aria-selected")).toBe("true"),
    );

    fireEvent.click(explorer.getByRole("button", { name: "Previous month" }));
    const previous = within(
      await explorer.findByRole("grid", { name: "Calendar 2026-11" }),
    );
    expect(
      previous.getByRole("gridcell", { name: "2026-11-01" }).style.gridColumn,
    ).toBe("1");
  });

  it("reveals the current month as catalogs arrive, preserves expansion, and opens a day in each tree", async () => {
    const old = "2025-01-09";
    const entryDay = "2026-12-11";
    const illustratedDay = "2026-12-13";
    const catalog = deferred<string[]>();
    const page = deferred<AuthenticPage>();
    const listAuthentic = vi.fn(async (cursor?: string) =>
      cursor === old
        ? page.promise
        : {
            items: [{ date: old, revision: null, problem: "unavailable" }],
            next_cursor: old,
          },
    );
    const readIllustrated = vi.fn(async (date: string) =>
      illustratedEntry({ date }),
    );
    const explorer = await openExplorer({
      listAuthentic,
      listIllustrated: () => catalog.promise,
      readIllustrated,
    });
    fireEvent.click(explorer.getByRole("button", { name: "Entry tab" }));
    await waitFor(() => expect(listAuthentic).toHaveBeenCalledWith(old));
    fireEvent.click(await explorer.findByRole("button", { name: "2025" }));
    fireEvent.click(explorer.getByRole("button", { name: "01" }));
    expect(explorer.getByText("unavailable")).toBeTruthy();
    await act(async () =>
      page.resolve({
        items: [{ date: entryDay, revision: null, problem: null }],
        next_cursor: null,
      }),
    );
    const entry = await explorer.findByRole("button", { name: entryDay });
    expect(explorer.getAllByRole("button", { name: old })).toHaveLength(1);
    fireEvent.click(entry);
    fireEvent.click(explorer.getByRole("button", { name: "12" }));
    fireEvent.click(explorer.getByRole("button", { name: "Date tab" }));
    await waitFor(() =>
      expect((explorer.getByLabelText("Date") as HTMLInputElement).value).toBe(
        entryDay,
      ),
    );

    fireEvent.click(explorer.getByRole("button", { name: "Illustrated tab" }));
    expect(explorer.getByRole("status").textContent).toContain(
      "Loading Illustrated diaries",
    );
    await act(async () => catalog.resolve([old, illustratedDay]));
    const illustrated = await explorer.findByRole("button", {
      name: illustratedDay,
    });
    expect(
      explorer
        .getByRole("button", { name: "12" })
        .getAttribute("aria-expanded"),
    ).toBe("true");
    expect(explorer.queryByRole("button", { name: old })).toBeNull();
    fireEvent.click(illustrated);
    await waitFor(() =>
      expect(readIllustrated).toHaveBeenCalledWith(illustratedDay),
    );

    fireEvent.click(explorer.getByRole("button", { name: "Entry tab" }));
    expect(explorer.queryByRole("button", { name: entryDay })).toBeNull();
    expect(explorer.getByRole("button", { name: old })).toBeTruthy();
    fireEvent.click(explorer.getByRole("button", { name: "Illustrated tab" }));
    expect(explorer.getByRole("button", { name: illustratedDay })).toBeTruthy();
  });

  it("leaves other branches collapsed when there are no dates in the current month", async () => {
    const explorer = await openExplorer({
      listIllustrated: async () => ["2026-11-01"],
    });
    fireEvent.click(explorer.getByRole("button", { name: "Entry tab" }));
    expect(await explorer.findByText("No saved dates yet.")).toBeTruthy();
    fireEvent.click(explorer.getByRole("button", { name: "Illustrated tab" }));
    expect(
      (await explorer.findByRole("button", { name: "2026" })).getAttribute(
        "aria-expanded",
      ),
    ).toBe("false");
  });
});

describe("N10 Global Messages presentation", () => {
  it("lists oldest first with time, severity text and icon, polite log, and no focus theft", () => {
    const messages = new GlobalMessagesStore(() => "09:15");
    messages.add("Imported 3 sources");
    messages.add("Disk nearly full", "warning");
    messages.add("Save failed", "error");
    const outside = document.createElement("button");
    document.body.append(outside);
    outside.focus();
    render(<GlobalMessages messages={messages} height={120} />);
    const log = screen.getByRole("log");
    expect(log.getAttribute("aria-live")).toBe("polite");
    const rows = [...log.querySelectorAll("p")];
    expect(rows.map((r) => r.className)).toEqual([
      "message-info",
      "message-warning",
      "message-error",
    ]);
    expect(rows[0].textContent).toContain("09:15");
    expect(rows[0].textContent).toContain("info");
    expect(rows[1].textContent).toContain("warning: Disk nearly full");
    expect(rows[2].textContent).toContain("✕");
    expect(rows[1].textContent).toContain("!");
    // Icons are decorative; severity is always present as text.
    expect(log.querySelectorAll('[aria-hidden="true"]')).toHaveLength(3);
    expect(document.activeElement).toBe(outside);
    outside.remove();
  });
});
