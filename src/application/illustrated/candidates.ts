import { SessionBudget, payloadBytes } from "../navigation/budget";
import { AuthenticError } from "../bridge";
import type {
  IllustratedBridge,
  CandidateSet,
  CandidateUpdate,
} from "./contracts";
export class IllustratedCandidates {
  state: {
    connected: boolean;
    date: string | null;
    set: CandidateSet | null;
    busy: boolean;
    error: string | null;
  } = { connected: false, date: null, set: null, busy: false, error: null };
  private online = false;
  private viewing = false;
  private epoch = 0;
  private loading = false;
  private listeners = new Set<() => void>();
  private timer: ReturnType<typeof setTimeout> | null = null;
  constructor(
    private bridge: IllustratedBridge,
    private published: (date: string) => Promise<void>,
    private budget = new SessionBudget(),
  ) {}
  subscribe = (fn: () => void) => {
    this.listeners.add(fn);
    return () => {
      this.listeners.delete(fn);
    };
  };
  private update(value: Partial<typeof this.state>) {
    if (value.set !== undefined) {
      if (
        !this.budget.reserve(
          "illustrated-candidate-set",
          value.set ? payloadBytes(value.set) : 0,
        )
      ) {
        value = {
          ...value,
          set: null,
          error: "Close unused tabs to make space for photo candidates.",
        };
        this.budget.release("illustrated-candidate-set");
      }
    }
    this.state = { ...this.state, ...value };
    this.listeners.forEach((fn) => fn());
  }
  connect(online: boolean) {
    if (this.online === online) return;
    this.online = online;
    this.update({ connected: online });
    this.epoch++;
    this.loading = false;
    if (!online) {
      if (this.timer) clearTimeout(this.timer);
      this.timer = null;
      this.update({ busy: false });
    } else void this.refresh();
  }
  async open(date: string) {
    this.viewing = true;
    if (this.state.date !== date) {
      this.epoch++;
      this.loading = false;
      this.update({ date, set: null, error: null, busy: false });
    }
    await this.refresh();
  }
  async refresh() {
    const date = this.state.date,
      epoch = this.epoch;
    if (
      !this.viewing ||
      !date ||
      !this.online ||
      this.loading ||
      !this.bridge.getIllustratedCandidates
    )
      return;
    this.loading = true;
    try {
      const set = await this.bridge.getIllustratedCandidates(date);
      if (epoch === this.epoch) this.update({ set, error: null });
    } catch (e) {
      if (epoch === this.epoch) {
        if (e instanceof AuthenticError && e.code === "not_found")
          this.update({ set: null, error: null });
        else
          this.update({
            error: "Candidates could not be refreshed. Retry when connected.",
          });
      }
    } finally {
      if (epoch === this.epoch) {
        this.loading = false;
        if (this.timer) clearTimeout(this.timer);
        this.timer = setTimeout(() => {
          void this.refresh();
        }, 1000);
      }
    }
  }
  async change(
    action: CandidateUpdate["action"],
    slot?: number,
    candidateId?: string,
  ) {
    const set = this.state.set,
      epoch = this.epoch;
    if (
      !set ||
      !this.online ||
      this.state.busy ||
      !this.bridge.updateIllustratedCandidates
    )
      return;
    this.update({ busy: true, error: null });
    try {
      await this.bridge.updateIllustratedCandidates(set.date, {
        setId: set.set_id,
        action,
        slot,
        candidateId,
        requestId: action === "reroll" ? crypto.randomUUID() : undefined,
      });
      if (epoch !== this.epoch) return;
      if (action === "publish" || action === "discard") {
        this.update({ set: null });
        if (action === "publish") await this.published(set.date);
      }
      await this.refresh();
    } catch {
      if (epoch === this.epoch)
        this.update({
          error:
            "The candidate action was not confirmed. Refresh to check the result.",
        });
    } finally {
      if (epoch === this.epoch) this.update({ busy: false });
    }
  }
  photo(date: string, setId: string, slot: number, id: string) {
    if (!this.online || !this.bridge.readIllustratedCandidatePhoto)
      return Promise.reject(new Error("disconnected"));
    return this.bridge.readIllustratedCandidatePhoto(date, setId, slot, id);
  }
  suspend(date: string) {
    if (this.state.date !== date) return;
    this.viewing = false;
    this.epoch++;
    this.loading = false;
    if (this.timer) clearTimeout(this.timer);
    this.timer = null;
  }
  dispose() {
    this.epoch++;
    if (this.timer) clearTimeout(this.timer);
    this.budget.release("illustrated-candidate-set");
    this.listeners.clear();
  }
}
