/** Source timestamps and their projection onto diary dates. */

export type TimeAuthority = "header" | "filename";
export interface SourceInstant {
  unix_ms: number;
  precision: "second" | "milli";
}
export type SourceDating =
  | {
      state: "agreed" | "timestamp_conflict";
      header: SourceInstant;
      filename: SourceInstant;
    }
  | { state: "header_only"; header: SourceInstant }
  | { state: "filename_only"; filename: SourceInstant }
  | { state: "undated" };
export interface LocalTime {
  date: string;
  datetime: string;
  offset_seconds: number;
}
export interface SourceDisplay {
  group_id: string;
  header: LocalTime | null;
  filename: LocalTime | null;
  included: LocalTime | null;
  authority: TimeAuthority | null;
}
