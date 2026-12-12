// @vitest-environment jsdom
import { afterEach, expect, it, vi } from "vitest";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { IllustratedCandidates } from "../src/application/illustrated/candidates";
import { IllustratedCandidates as Picker } from "../src/components/illustrated/IllustratedCandidates";
import { illustratedCandidatesDto } from "../src/adapters/illustrated-validation";
import type { CandidateSet } from "../src/application/illustrated/contracts";
const setId = "11111111-1111-4111-8111-111111111111",
  image = "22222222-2222-4222-8222-222222222222";
const fixture = (): CandidateSet => ({
  date: "2026-11-16",
  set_id: setId,
  created_at: "2026-11-16T01:00:00Z",
  markdown: "Tea",
  stale: false,
  bytes: 1024,
  slots: [
    {
      index: 1,
      alt: "Tea",
      pick: null,
      queued: 0,
      candidates: [{ id: image, seed: 12 }],
    },
  ],
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});
it("requires a pick per slot, exposes keyboard controls and sends the bound set identity", async () => {
  let current = fixture();
  const update = vi.fn(async (_date: string, input: { action: string }) => {
    if (input.action === "pick")
      current = { ...current, slots: [{ ...current.slots[0], pick: image }] };
  });
  const controller = new IllustratedCandidates(
    {
      getIllustratedCandidates: async () => current,
      updateIllustratedCandidates: update,
    },
    async () => {},
  );
  controller.connect(true);
  await controller.open(current.date);
  render(<Picker controller={controller} date={current.date} />);
  const publish = screen.getByRole<HTMLButtonElement>("button", {
    name: "Publish Illustrated diary",
  });
  const body = screen.getByRole("region", {
    name: "Illustrated review content",
  });
  const row = screen.getByRole("region", { name: "Slot 1 photos" });
  const reroll = screen.getByRole("button", { name: "Re-roll slot 1" });
  expect(
    publish.compareDocumentPosition(body) & Node.DOCUMENT_POSITION_FOLLOWING,
  ).toBeTruthy();
  const discard = screen.getByRole("button", { name: "Discard candidates" });
  expect(
    discard.compareDocumentPosition(body) & Node.DOCUMENT_POSITION_FOLLOWING,
  ).toBeTruthy();
  expect(
    reroll.compareDocumentPosition(row) & Node.DOCUMENT_POSITION_FOLLOWING,
  ).toBeTruthy();
  expect(body.tabIndex).toBe(0);
  expect(row.tabIndex).toBe(0);
  expect(publish.disabled).toBe(true);
  await act(async () => {
    fireEvent.click(
      screen.getByRole("button", { name: "Pick slot 1 candidate 1" }),
    );
  });
  expect(
    screen
      .getByRole("button", { name: "Pick slot 1 candidate 1" })
      .getAttribute("aria-pressed"),
  ).toBe("true");
  expect(publish.disabled).toBe(false);
  expect(update).toHaveBeenCalledWith(
    current.date,
    expect.objectContaining({
      setId,
      action: "pick",
      candidateId: image,
      slot: 1,
    }),
  );
  await act(async () => {
    fireEvent.click(reroll);
  });
  expect(update).toHaveBeenLastCalledWith(
    current.date,
    expect.objectContaining({
      setId,
      action: "reroll",
      requestId: expect.any(String),
    }),
  );
  controller.dispose();
});
it("does not adopt a late response for a previously selected date", async () => {
  let release: (value: CandidateSet) => void = () => {};
  const late = new Promise<CandidateSet>((resolve) => {
    release = resolve;
  });
  const controller = new IllustratedCandidates(
    {
      getIllustratedCandidates: async (date) =>
        date === "2026-11-16" ? late : { ...fixture(), date },
    },
    async () => {},
  );
  controller.connect(true);
  const first = controller.open("2026-11-16");
  await controller.open("2026-11-17");
  release(fixture());
  await first;
  expect(controller.state.set?.date).toBe("2026-11-17");
  controller.dispose();
});
it("validates candidate identities, pending caps and picks before rendering", () => {
  expect(illustratedCandidatesDto(fixture()).slots).toHaveLength(1);
  const bad = fixture();
  bad.slots[0].queued = 25;
  expect(() => illustratedCandidatesDto(bad)).toThrow();
  const stalePick = fixture();
  stalePick.slots[0].pick = setId;
  expect(() => illustratedCandidatesDto(stalePick)).toThrow();
});
