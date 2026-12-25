export const PRIMARY_WEBLOCK_NAME = "planetarymesh_primary_lease";

export type TabLeadershipRole = "primary_leader" | "readonly_observer";

export interface LeaseElectionState {
  readonly role: TabLeadershipRole;
  readonly lockSupported: boolean;
  readonly acquiredAtMs: number;
}

interface NavigatorLocksLike {
  request(
    name: string,
    options: { mode: "exclusive"; ifAvailable?: boolean; signal?: AbortSignal },
    callback: (lock: { name: string } | null) => Promise<void> | void,
  ): Promise<void>;
}

export class LeaderWebLockElection {
  private role: TabLeadershipRole = "readonly_observer";
  private acquiredAtMs = 0;
  private releaseResolver: (() => void) | null = null;
  private abortController: AbortController | null = null;
  private electionGen = 0;
  private readonly listeners: Array<(state: LeaseElectionState) => void> = [];

  public getRole(): TabLeadershipRole {
    return this.role;
  }

  public getState(): LeaseElectionState {
    return {
      role: this.role,
      lockSupported: this.getLocksApi() !== null,
      acquiredAtMs: this.acquiredAtMs,
    };
  }

  public subscribe(listener: (state: LeaseElectionState) => void): () => void {
    this.listeners.push(listener);
    return () => {
      const idx = this.listeners.indexOf(listener);
      if (idx >= 0) {
        this.listeners.splice(idx, 1);
      }
    };
  }

  public async elect(): Promise<LeaseElectionState> {
    if (this.abortController !== null || this.releaseResolver !== null) {
      this.release();
    }
    const gen = ++this.electionGen;
    const locks = this.getLocksApi();
    if (locks === null) {
      this.role = "primary_leader";
      this.acquiredAtMs = Date.now();
      this.notify();
      return this.getState();
    }

    let grantedImmediately = false;
    await locks.request(
      PRIMARY_WEBLOCK_NAME,
      { mode: "exclusive", ifAvailable: true },
      (lock) => {
        if (gen !== this.electionGen) {
          return;
        }
        if (lock === null) {
          this.role = "readonly_observer";
          this.notify();
          return;
        }
        grantedImmediately = true;
        this.role = "primary_leader";
        this.acquiredAtMs = Date.now();
        this.notify();
        if (gen !== this.electionGen) {
          return;
        }
        return new Promise<void>((resolve) => {
          this.releaseResolver = resolve;
        });
      },
    );

    if (!grantedImmediately && gen === this.electionGen) {
      this.startStandbyPromotion(locks, gen);
    }
    return this.getState();
  }

  public release(): void {
    this.electionGen += 1;
    if (this.abortController !== null) {
      this.abortController.abort();
      this.abortController = null;
    }
    if (this.releaseResolver !== null) {
      const fn = this.releaseResolver;
      this.releaseResolver = null;
      fn();
    }
    this.role = "readonly_observer";
    this.notify();
  }

  private startStandbyPromotion(locks: NavigatorLocksLike, gen: number): void {
    const ac = new AbortController();
    this.abortController = ac;
    void locks
      .request(
        PRIMARY_WEBLOCK_NAME,
        { mode: "exclusive", signal: ac.signal },
        (lock) => {
          if (lock === null || gen !== this.electionGen || ac.signal.aborted) {
            return;
          }
          this.role = "primary_leader";
          this.acquiredAtMs = Date.now();
          this.notify();
          if (gen !== this.electionGen || ac.signal.aborted) {
            return;
          }
          return new Promise<void>((resolve) => {
            this.releaseResolver = resolve;
          });
        },
      )
      .catch(() => undefined)
      .finally(() => {
        if (this.abortController === ac) {
          this.abortController = null;
        }
      });
  }

  private getLocksApi(): NavigatorLocksLike | null {
    if (typeof navigator === "undefined") {
      return null;
    }
    const nav = navigator as unknown as { locks?: NavigatorLocksLike };
    return typeof nav.locks?.request === "function" ? nav.locks : null;
  }

  private notify(): void {
    const snap = this.getState();
    for (const fn of [...this.listeners]) {
      fn(snap);
    }
  }
}