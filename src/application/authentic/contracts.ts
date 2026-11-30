export interface Revision {
  sequence: number;
  sha256: string;
}
export interface AuthenticFile {
  date: string;
  exists: boolean;
  revision: Revision | null;
  body: string;
}
export interface SaveAck {
  operation_id: string;
  revision: Revision;
  buffer_generation: number;
}
export interface AuthenticPage {
  items: { date: string; revision: Revision | null; problem: string | null }[];
  next_cursor: string | null;
}
export interface RefreshReport {
  files: number;
  problems: number;
}
export interface SaveRequest {
  date: string;
  operationId: string;
  expectedRevision: Revision | null;
  body: string;
  bufferGeneration: number;
}
