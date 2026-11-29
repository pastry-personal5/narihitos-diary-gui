import { expect, it, vi } from "vitest";
import { openOrigin } from "../src/application/ai-activities/open";

const targets = () => ({
  exportOperation: vi.fn(async () => true),
  illustrated: vi.fn(async () => true),
  date: vi.fn(async () => false),
});

it("routes Open by origin: export operation, Illustrated tab, or working date (B04)", async () => {
  const to = targets();
  await expect(
    openOrigin({ operation_id: "op" }, "notion_export", to),
  ).resolves.toBe(true);
  expect(to.exportOperation).toHaveBeenCalledWith("op");
  await openOrigin({ date: "2026-11-14" }, "illustrated", to);
  await openOrigin({ date: "2026-11-15" }, "illustrated_render", to);
  expect(to.illustrated.mock.calls).toEqual([["2026-11-14"], ["2026-11-15"]]);
  // A refused date move reports false so Activities reopens and the row stays unread.
  await expect(openOrigin({ date: "2026-11-16" }, "import", to)).resolves.toBe(
    false,
  );
  expect(to.date).toHaveBeenCalledWith("2026-11-16");
});
