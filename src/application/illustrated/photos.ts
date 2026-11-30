/** A loaded photo; the holder must release it. */
export interface PhotoLease {
  url: string;
  width: number;
  height: number;
  release(): void;
}
/** Loads published photos on demand. Implementations own transport, limits and cleanup. */
export interface PhotoLoader {
  acquire(
    date: string,
    version: string,
    n: number,
    signal: AbortSignal,
  ): Promise<PhotoLease>;
}
