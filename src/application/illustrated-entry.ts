export interface IllustratedEntry {
  date: string;
  version: string;
  markdown: string;
  source_authentic_id: string;
  source_revision: number;
  source_sha256: string;
  agent_profile: string;
  image_engine: string;
  theme_count: number;
  photos: { file: string; seed: number; prompt: string }[];
}
