import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import type { IllustratedCandidates as Controller } from "../../application/illustrated/candidates";
import type { CandidateSet } from "../../application/illustrated/contracts";
function CandidatePhoto({
  controller,
  set,
  slot,
  id,
  alt,
}: {
  controller: Controller;
  set: CandidateSet;
  slot: number;
  id: string;
  alt: string;
}) {
  const { date, set_id: setId } = set;
  const host = useRef<HTMLSpanElement>(null);
  const [url, setUrl] = useState<string | null>(null);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    let active = true,
      objectUrl: string | null = null,
      loading = false;
    let visible = false;
    const unload = () => {
      if (objectUrl) URL.revokeObjectURL(objectUrl);
      objectUrl = null;
      setUrl(null);
    };
    const load = async () => {
      if (loading || objectUrl) return;
      loading = true;
      try {
        const bytes = await controller.photo(date, setId, slot, id);
        if (!active || !visible) return;
        objectUrl = URL.createObjectURL(
          new Blob([new Uint8Array(bytes)], { type: "image/png" }),
        );
        setUrl(objectUrl);
      } catch {
        if (active && visible) setFailed(true);
      } finally {
        loading = false;
      }
    };
    const observer =
      typeof IntersectionObserver !== "undefined"
        ? new IntersectionObserver(
            (entries) => {
              visible = entries.some((e) => e.isIntersecting);
              if (visible) void load();
              else unload();
            },
            { rootMargin: "100px" },
          )
        : null;
    if (observer && host.current) observer.observe(host.current);
    else {
      visible = true;
      void load();
    }
    return () => {
      active = false;
      observer?.disconnect();
      if (objectUrl) URL.revokeObjectURL(objectUrl);
    };
  }, [controller, date, setId, slot, id]);
  return (
    <span className="candidate-photo-preview" ref={host}>
      {url ? (
        <img src={url} alt={alt} width={360} height={240} />
      ) : failed ? (
        "Photo unavailable"
      ) : (
        "Loading photo…"
      )}
    </span>
  );
}
export function IllustratedCandidates({
  controller,
  date,
}: {
  controller: Controller;
  date: string;
}) {
  const state = useSyncExternalStore(
    controller.subscribe,
    () => controller.state,
  );
  useEffect(() => {
    void controller.open(date);
    return () => controller.suspend(date);
  }, [controller, date]);
  const set = state.date === date ? state.set : null;
  if (!set)
    return state.error ? (
      <p role="alert">
        {state.error}
        <button onClick={() => void controller.refresh()}>
          Retry candidates
        </button>
      </p>
    ) : null;
  return (
    <section
      className="illustrated-candidates"
      aria-label="Illustrated photo candidates"
      aria-busy={state.busy}
    >
      <header className="candidate-review-heading">
        <h3>Photo candidates · {set.date}</h3>
        <div className="candidate-review-actions">
          <button
            disabled={state.busy || !state.connected}
            onClick={() => void controller.change("discard")}
          >
            Discard candidates
          </button>
          <button
            disabled={
              state.busy || !state.connected || set.slots.some((s) => !s.pick)
            }
            onClick={() => void controller.change("publish")}
          >
            Publish Illustrated diary
          </button>
        </div>
      </header>
      <div
        className="candidate-review-body"
        role="region"
        aria-label="Illustrated review content"
        tabIndex={0}
      >
        <p>
          Illustrated text written {set.created_at}. Pick one image in every
          slot, then Publish.
        </p>
        <div className="candidate-written-text">
          {set.markdown
            .split(/!\[[^\]]*\]\(\d{4}-\d{2}-\d{2}\/\d{2}\.png\)/u)
            .map((text, index) => (
              <p key={index}>{text.trim()}</p>
            ))}
        </div>
        {set.stale && (
          <p role="status">
            Authentic diary changed since this text was written. Publishing is
            still available.
          </p>
        )}
        {state.error && <p role="alert">{state.error}</p>}
        {set.slots.map((slot) => (
          <fieldset key={slot.index} disabled={state.busy || !state.connected}>
            <legend>
              Slot {slot.index} · {slot.alt}
            </legend>
            <button
              type="button"
              disabled={slot.candidates.length + slot.queued >= 24}
              onClick={() => void controller.change("reroll", slot.index)}
            >
              Re-roll slot {slot.index}
            </button>
            {!slot.candidates.length && slot.queued === 0 && (
              <p>No photos rendered. Re-roll to try again.</p>
            )}
            {slot.queued > 0 && (
              <p role="status">
                {set.renders?.some(
                  (r) => r.slot === slot.index && r.state === "running",
                )
                  ? "Rendering · "
                  : ""}
                {slot.queued} remaining
              </p>
            )}
            {slot.candidates.length > 0 && (
              <div
                className="candidate-photo-row"
                role="region"
                aria-label={`Slot ${slot.index} photos`}
                tabIndex={0}
              >
                {slot.candidates.map((image, i) => (
                  <button
                    key={image.id}
                    type="button"
                    aria-pressed={slot.pick === image.id}
                    aria-label={`Pick slot ${slot.index} candidate ${i + 1}`}
                    onClick={() =>
                      void controller.change("pick", slot.index, image.id)
                    }
                  >
                    <CandidatePhoto
                      controller={controller}
                      set={set}
                      slot={slot.index}
                      id={image.id}
                      alt={`${slot.alt}, candidate ${i + 1}`}
                    />
                    <span>
                      {slot.pick === image.id ? "Selected" : "Pick"} · {i + 1}
                    </span>
                  </button>
                ))}
              </div>
            )}
          </fieldset>
        ))}
        <p>{(set.bytes / 1024 / 1024).toFixed(1)} MB stored</p>
      </div>
    </section>
  );
}
