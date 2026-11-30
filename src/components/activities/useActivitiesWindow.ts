import { useCallback, useRef, useState } from "react";

const WIDTH = 1200,
  HEIGHT = 900;

/** undefined: closed. null: no native window available (tests, browser), shown inline. */
export type ActivitiesHost = Window | null | undefined;

/** Opens Activities as a native window that shares this page's script context.
 * `setOpen(true)` must run inside the click or key handler: WebKit allows
 * `window.open` only during a user gesture. */
export function useActivitiesWindow(native?: NativeWindows) {
  const current = useRef<ActivitiesHost>(undefined);
  const [host, setHost] = useState<ActivitiesHost>(undefined);
  const setOpen = useCallback(
    (open: boolean) => {
      const now = current.current;
      if (open && now && !now.closed)
        return void windowAction(native, "focus", now);
      if (open && now === null) return;
      if (!open && now === undefined) return;
      if (!open && now) windowAction(native, "close", now);
      current.current = open ? openWindow() : undefined;
      setHost(current.current);
    },
    [native],
  );
  return [host, setOpen] as const;
}

export type NativeWindows = (
  action: "close" | "focus" | "focus_main",
) => Promise<void>;

/** WKWebView ignores script close and focus, so the native command does it when present. */
export function windowAction(
  native: NativeWindows | undefined,
  action: "close" | "focus" | "focus_main",
  target: Window,
) {
  if (!native) return action === "close" ? target.close() : target.focus();
  native(action).catch(() =>
    action === "close" ? target.close() : target.focus(),
  );
}

function openWindow(): Window | null {
  const left = Math.round(window.screenX + (window.outerWidth - WIDTH) / 2),
    top = Math.max(
      0,
      Math.round(window.screenY + (window.outerHeight - HEIGHT) / 2),
    );
  try {
    return (
      // Tauri denies an empty URL before main.rs sees it; the native window needs about:blank.
      window.open(
        "about:blank",
        "activities",
        `popup,width=${WIDTH},height=${HEIGHT},left=${left},top=${top}`,
      ) ?? null
    );
  } catch {
    return null;
  }
}

/** Gives the window this page's styles and theme; `onClosed` runs when the
 * native close button unloads it. Returns the cleanup. */
export function prepareWindow(host: Window, onClosed: () => void) {
  const doc = host.document;
  // shortcut: styles are copied once, so dev hot-reloaded CSS needs a reopen.
  for (const { name, value } of document.documentElement.attributes)
    doc.documentElement.setAttribute(name, value);
  doc.body.className = "activities-window";
  doc.head.replaceChildren(
    ...[
      ...document.head.querySelectorAll<HTMLElement>(
        'meta[charset], style, link[rel="stylesheet"]',
      ),
    ].map((node) => {
      const copy = node.cloneNode(true) as HTMLElement;
      if (node instanceof HTMLLinkElement) copy.setAttribute("href", node.href);
      return copy;
    }),
  );
  doc.title = "Activities";
  host.addEventListener("pagehide", onClosed);
  return () => host.removeEventListener("pagehide", onClosed);
}
