// @vitest-environment jsdom
import { act, renderHook, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import type { Bridge } from "../src/application/bridge";
import type { StreamEvent } from "../src/application/events";
import { useConnection } from "../src/components/standard-layout/useConnection";

it("passes each server's capabilities to Candidate review before it is used", async () => {
  const status = (capabilities: string[]) => ({
    instance_id: "i",
    workspace_key: "w",
    server_version: "1.0.0",
    api_version: 1 as const,
    api_minor: 0,
    storage_ready: true,
    capabilities,
  });
  let emit!: (event: StreamEvent) => void;
  const order: string[] = [];
  const bridge = {
    metadata: async () => ({ version: "1.0.0" }),
    connect: async () => status(["generation"]),
    status: async () => status(["generation", "candidate_review"]),
    watch: async (observer: typeof emit) => {
      order.push("watch");
      emit = observer;
      return async () => {};
    },
    serverSettings: async () => ({ sources: [], config_generation: 1 }),
  } as unknown as Bridge;
  const idle = () => new Proxy({}, { get: () => vi.fn(async () => {}) });
  const setServerCapabilities = vi.fn(() => {
    order.push("capabilities");
  });
  const controllers = {
    model: idle(),
    trash: idle(),
    messages: idle(),
    chat: idle(),
    generator: idle(),
    activity: idle(),
    review: { setServerCapabilities, onAuthenticChanged: vi.fn() },
  } as unknown as Parameters<typeof useConnection>[2];
  const { result } = renderHook(() =>
    useConnection(bridge, false, controllers),
  );
  await waitFor(() => expect(result.current.connected).toBe(true));
  expect(setServerCapabilities).toHaveBeenLastCalledWith(["generation"]);
  // Set before the event stream, so nothing can use the new server first.
  expect(order.slice(0, 2)).toEqual(["capabilities", "watch"]);
  await act(async () => {
    emit({ kind: "resync_required", instance_id: "i", session_id: "s" });
  });
  await waitFor(() =>
    expect(setServerCapabilities).toHaveBeenLastCalledWith([
      "generation",
      "candidate_review",
    ]),
  );
});
