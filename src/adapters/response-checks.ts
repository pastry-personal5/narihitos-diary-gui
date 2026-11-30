/**
 * The checks whose rules are the same in every response parser. Each parser binds its own error
 * message. Text, ID, date and number checks differ between parsers, so they stay with them.
 */
export function responseChecks(message: string) {
  const bad = (): never => {
    throw new Error(message);
  };
  return {
    bad,
    record(value: unknown): Record<string, unknown> {
      if (typeof value !== "object" || value === null || Array.isArray(value))
        return bad();
      return value as Record<string, unknown>;
    },
    list(value: unknown, max: number): unknown[] {
      if (!Array.isArray(value) || value.length > max) return bad();
      return value;
    },
  };
}
