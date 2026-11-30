/* global window, document */
(async () => {
  if (window.__activitiesSmoke) return;
  const observations = [];
  const inputErrors = [];
  let step = "connect";
  const report = (next) => {
    step = next;
    window.__activitiesSmoke = {
      state: "running",
      step,
      observations,
      inputErrors,
    };
  };
  const check = (value, message) => {
    if (!value) throw Error(message);
  };
  let wake;
  window.__activitiesReport = () => {
    wake?.();
    return window.__activitiesSmoke;
  };
  const sleep = (ms) =>
    new Promise((resolve) => {
      const host = popup && !popup.closed ? popup : window;
      const deadline = Date.now() + ms;
      const done = () => {
        if (wake !== wakeAtDeadline) return;
        wake = undefined;
        resolve();
      };
      const wakeAtDeadline = () => {
        if (Date.now() >= deadline) done();
      };
      wake = wakeAtDeadline;
      host.setTimeout(done, ms);
    });
  const wait = async (condition, message, timeout = 8000) => {
    const deadline = Date.now() + timeout;
    do {
      const value = condition();
      if (value) return value;
      await sleep(50);
    } while (Date.now() < deadline);
    throw Error(typeof message === "function" ? message() : message);
  };
  const button = (root, label) =>
    root.querySelector(`button[aria-label="${label}"]`);
  const panel = (doc) =>
    doc.querySelector('[role="dialog"][aria-label="Activities"]');
  const regions = (root) => [...root.querySelectorAll("[data-activity-list]")];
  const bottom = (list) => list.scrollHeight - list.clientHeight;
  const atBottom = (list) => Math.abs(list.scrollTop - bottom(list)) <= 2;
  const visible = (element, viewport) => {
    const bounds = element.getBoundingClientRect();
    const clip = viewport.getBoundingClientRect();
    return bounds.top >= clip.top - 1 && bounds.bottom <= clip.bottom + 1;
  };
  const move = async (element, top) => {
    element.scrollTop = top;
    await sleep(75);
  };
  let inputId = 0;
  const scrollInput = async (list, kind) => {
    let trusted = false;
    let hit = null;
    const eventName = kind === "wheel" ? "wheel" : "keydown";
    const listener = (event) => {
      if (!event.isTrusted) return;
      trusted ||= list.contains(event.target);
      hit = [event.clientX, event.clientY, event.target.className];
    };
    list.ownerDocument.addEventListener(eventName, listener, {
      capture: true,
      passive: true,
    });
    const box = list.getBoundingClientRect();
    const clip = list.closest(".activities-body").getBoundingClientRect();
    const before = list.scrollTop;
    const scrolled = () =>
      kind === "tab"
        ? list.querySelector("li").contains(list.ownerDocument.activeElement)
        : list.scrollTop > before;
    const x = box.left + box.width / 2;
    const y =
      (Math.max(box.top, clip.top) + Math.min(box.bottom, clip.bottom)) / 2;
    check(
      list.contains(list.ownerDocument.elementFromPoint(x, y)),
      `visible hit target for ${list.dataset.activityList} at ${x}, ${y}`,
    );
    window.__activitiesSmoke.input = {
      id: ++inputId,
      kind,
      native: list.ownerDocument !== document,
      viewportHeight: list.ownerDocument.defaultView.innerHeight,
      x,
      y,
    };
    try {
      await wait(
        () => trusted && scrolled(),
        () =>
          `trusted ${kind} scroll for ${list.dataset.activityList} (${trusted}, ${before} → ${list.scrollTop}, target ${JSON.stringify(hit)})`,
        3000,
      );
    } finally {
      delete window.__activitiesSmoke.input;
      list.ownerDocument.removeEventListener(eventName, listener, true);
    }
  };
  const layout = async (root, label) => {
    const lists = regions(root);
    check(lists.length === 3, "all groups present");
    const body = root.querySelector(".activities-body");
    const close = button(root, "Close Activities");
    const closeTop = close.getBoundingClientRect().top;
    const notice = root.ownerDocument.createElement("p");
    if (label.endsWith("compact")) {
      notice.setAttribute("role", "alert");
      notice.textContent =
        "The connection is interrupted. The activity below may be out of date.";
      body.querySelector(".activity-groups").before(notice);
      await move(body, 0);
      check(visible(notice, body), "notice reachable at top");
    }
    // Start from settled positions away from the end of Finished. Its trailing
    // edge can itself move when the window is resized or the initial styles load.
    for (const list of lists) await move(list, 0);
    for (const list of lists) {
      check(
        bottom(list) > 0 && list.tabIndex === 0,
        `${list.dataset.activityList} overflows and is focusable`,
      );
      list.focus();
      list.scrollIntoView({ block: "center" });
      await move(list, 0);
      for (const kind of ["wheel", "down", "tab"]) {
        try {
          if (!inputErrors.some((error) => error.kind === kind)) {
            await move(list, 0);
            list.focus();
            const outer = body.scrollTop;
            await scrollInput(list, kind);
            if (kind !== "tab")
              check(body.scrollTop === outer, `${kind} stays in its list`);
          }
        } catch (error) {
          inputErrors.push({ kind, host: label, error: String(error) });
        }
      }
      const siblings = lists.filter((other) => list !== other);
      const before = siblings.map((other) => other.scrollTop);
      const outer = body.scrollTop;
      await move(list, bottom(list));
      check(
        visible(list.querySelector("li:last-child"), list),
        `last row reachable for ${list.dataset.activityList} at ${list.scrollTop}/${bottom(list)}`,
      );
      await move(list, 0);
      check(
        visible(list.querySelector("li:first-child"), list),
        "first row reachable",
      );
      check(
        body.scrollTop === outer &&
          siblings.every((other, i) => other.scrollTop === before[i]),
        `list offsets independent for ${list.dataset.activityList} at ${label}: body ${outer} → ${body.scrollTop}, siblings ${before} → ${siblings.map((other) => other.scrollTop)}`,
      );
    }
    if (label.endsWith("compact")) {
      check(body.scrollHeight > body.clientHeight, "compact body overflows");
      await move(body, body.scrollHeight);
      const dismiss = root.querySelector(
        ".activity-group:last-child h3 button",
      );
      check(visible(dismiss, body), "Finished heading action reachable");
      check(
        close.getBoundingClientRect().top === closeTop,
        "Close remains fixed",
      );
      await move(body, 0);
    }
    const doc = root.ownerDocument;
    const finished = lists.at(-1);
    const rowAction = finished.querySelector("li:last-child button");
    rowAction.focus();
    await wait(
      () => doc.activeElement === rowAction && visible(rowAction, finished),
      "row focus revealed",
    );
    check(visible(rowAction, body), "body reveals focused row action");
    const view = doc.defaultView;
    observations.push({
      host: label,
      viewport: [view.innerWidth, view.innerHeight],
      lists: lists.map((list) => [list.clientHeight, list.scrollHeight]),
      body: [body.clientHeight, body.scrollHeight],
    });
    notice.remove();
  };

  const originalOpen = window.open;
  let popup = null;
  try {
    report("connect");
    window.open = (...args) => (popup = originalOpen.apply(window, args));
    const open = await wait(
      () => button(document, "Activities"),
      "Activities toolbar",
    );
    open.click();
    const native = await wait(
      () => popup && panel(popup.document),
      "native Activities portal",
    );
    await wait(() => regions(native).length === 3, "fixture jobs");
    const finished = regions(native).at(-1);
    await wait(
      () => atBottom(finished) && bottom(finished) > 0,
      "initial Finished position",
    );
    check(
      finished.querySelector("li:last-child").dataset.jobId ===
        "activities-finished-00",
      "ordinal differs from ID order",
    );
    report("native-default");
    await layout(native, "native-default");
    button(native, "Close Activities").focus();
    await move(finished, 70);
    const browsing = finished.scrollTop;
    open.click();
    await sleep(75);
    check(
      panel(popup.document) === native && finished.scrollTop === browsing,
      "raising preserves the list",
    );
    const cancel = (prefix) =>
      native
        .querySelector(
          `li[data-job-id^="activities-${prefix}-"] button[aria-label^="Cancel"]`,
        )
        .click();
    cancel("running");
    await wait(
      () =>
        finished.querySelector(
          'li:last-child[data-job-id^="activities-running-"]',
        ),
      "running completion",
    );
    check(finished.scrollTop === browsing, "reader stays in history");
    await move(finished, bottom(finished));
    cancel("review");
    await wait(
      () =>
        finished.querySelector(
          'li:last-child[data-job-id^="activities-review-"]',
        ),
      "queued cancellation",
    );
    check(atBottom(finished), "follow resumed");

    report("native-compact");
    await wait(() => popup.innerHeight <= 340, "native compact size");
    report("native-compact-layout");
    await wait(() => atBottom(finished), "follow survives resize");
    const detail = await wait(
      () =>
        finished.querySelector("li:last-child button[aria-haspopup=dialog]"),
      "details invoker",
    );
    detail.focus();
    detail.click();
    const dismissDetail = await wait(
      () => button(native.ownerDocument, "Close details"),
      "Task details opens",
    );
    dismissDetail.click();
    await wait(
      () => native.ownerDocument.activeElement === detail,
      "Task details restores invoker",
    );
    button(native, "Close Activities").focus();
    await layout(native, "native-compact");
    button(native, "Close Activities").click();
    const closing = popup;
    popup = null;
    await wait(() => closing.closed, "native window closes");

    // Use the same application and records with the popup denied.
    window.open = () => null;
    report("inline-default");
    open.click();
    const inline = await wait(() => panel(document), "inline Activities");
    await layout(inline, "inline-default");
    report("inline-compact");
    await wait(() => window.innerHeight <= 520, "inline compact size");
    report("inline-compact-layout");
    await layout(inline, "inline-compact");
    const running = inline.querySelector(
      '[data-activity-list="Happening now"]',
    );
    for (const row of Array.from(running.querySelectorAll("li")).slice(1)) {
      row.querySelector('button[aria-label^="Cancel"]').click();
      await wait(() => !running.contains(row), "running row finishes");
    }
    await wait(
      () =>
        running.querySelectorAll("li").length === 1 && bottom(running) === 0,
      "short list uses its content height",
    );
    while (inline.querySelector('button[aria-label^="Cancel"]')) {
      const action = inline.querySelector('button[aria-label^="Cancel"]');
      action.click();
      await wait(() => !action.isConnected, "active or queued fixture removed");
    }
    inline.querySelector(".activity-group:last-child h3 button").click();
    await wait(
      () =>
        regions(inline).length === 0 &&
        inline.textContent.includes("No activities yet"),
      "empty panel after Dismiss all",
    );
    button(inline, "Close Activities").click();
    window.__activitiesSmoke = {
      state: inputErrors.length === 0 ? "passed" : "failed",
      observations,
      inputErrors,
    };
  } catch (error) {
    window.__activitiesSmoke = {
      state: "failed",
      step,
      message: String(error),
      observations,
      inputErrors,
    };
  } finally {
    window.open = originalOpen;
  }
})();
