import { useLayoutEffect, useRef, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { prepareWindow } from "./useActivitiesWindow";

/** Renders Activities into its native window, or inline when there is none. */
export function ActivitiesWindow({
  host,
  onClose,
  children,
}: {
  host: Window | null;
  onClose: () => void;
  children: ReactNode;
}) {
  const close = useRef(onClose);
  useLayoutEffect(() => {
    close.current = onClose;
  });
  useLayoutEffect(
    () => (host ? prepareWindow(host, () => close.current()) : undefined),
    [host],
  );
  return host ? createPortal(children, host.document.body) : children;
}
