// @vitest-environment jsdom
import { act, cleanup, render, renderHook } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { ActivitiesWindow } from "../src/components/ai-activities/ActivitiesWindow";
import { useActivitiesWindow } from "../src/components/ai-activities/useActivitiesWindow";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  document.body.replaceChildren();
});

function fakeWindow() {
  const frame = document.createElement("iframe");
  document.body.append(frame);
  const host = frame.contentWindow!;
  vi.spyOn(host, "close").mockImplementation(() => {});
  return host;
}

it("opens one native window, focuses it again, and falls back inline", () => {
  const host = fakeWindow();
  const open = vi.spyOn(window, "open").mockReturnValue(host);
  const focus = vi.spyOn(host, "focus");
  const { result } = renderHook(() => useActivitiesWindow());
  expect(result.current[0]).toBeUndefined();
  act(() => result.current[1](true));
  expect(result.current[0]).toBe(host);
  expect(open.mock.calls[0][0]).toBe("about:blank");
  expect(open.mock.calls[0][2]).toMatch(/width=1200,height=900/);
  act(() => result.current[1](true));
  expect(open).toHaveBeenCalledTimes(1);
  expect(focus).toHaveBeenCalled();
  act(() => result.current[1](false));
  expect(host.close).toHaveBeenCalled();
  expect(result.current[0]).toBeUndefined();

  open.mockReturnValue(null);
  act(() => result.current[1](true));
  expect(result.current[0]).toBeNull();
});

it("renders into the window with app styles and closes on unload", () => {
  const style = document.createElement("style");
  style.textContent = ".x{}";
  document.head.append(style);
  const host = fakeWindow();
  const onClose = vi.fn();
  render(
    <ActivitiesWindow host={host} onClose={onClose}>
      <p>inside</p>
    </ActivitiesWindow>,
  );
  expect(host.document.body.textContent).toBe("inside");
  expect(host.document.body.className).toBe("activities-window");
  expect(host.document.title).toBe("Activities");
  expect(host.document.head.querySelector("style")?.textContent).toBe(".x{}");
  host.dispatchEvent(new Event("pagehide"));
  expect(onClose).toHaveBeenCalledTimes(1);
  style.remove();
});

it("renders inline without a native window", () => {
  const { container } = render(
    <ActivitiesWindow host={null} onClose={() => {}}>
      <p>inline</p>
    </ActivitiesWindow>,
  );
  expect(container.textContent).toBe("inline");
});

it("closes and focuses through the native command when the bridge has one", () => {
  const host = fakeWindow();
  vi.spyOn(window, "open").mockReturnValue(host);
  const native = vi.fn(() => Promise.resolve());
  const { result } = renderHook(() => useActivitiesWindow(native));
  act(() => result.current[1](true));
  act(() => result.current[1](true));
  act(() => result.current[1](false));
  expect(native.mock.calls).toEqual([["focus"], ["close"]]);
  expect(host.close).not.toHaveBeenCalled();
  expect(result.current[0]).toBeUndefined();
});
