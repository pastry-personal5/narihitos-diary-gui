/** Read-only profile status and its explicit refresh command, independent of React polling. */
export interface ProfileStatusModel {
  supported: boolean;
  profiles: ProfileInfo[] | undefined;
  checking: string[];
  error: string | undefined;
  check(alias: string): Promise<void>;
}

export type ProfileState =
  | "unchecked"
  | "missing"
  | "unsupported_version"
  | "unavailable"
  | "available_auth_unknown"
  | "unauthenticated"
  | "ready"
  | "busy"
  | "failed";
export type ProfileReason =
  "assets_missing" | "assets_invalid" | "adapter_unimplemented";
export interface ProfileCapability {
  available: boolean;
  reason: ProfileReason | null;
}
/** Closed reasons behind a profile status; the list lives in profile-reasons.json. */
export type ProfileStatusReason = string;
/** Read-only agent profile status. Nothing here can start a run. */
export interface ProfileInfo {
  alias: string;
  type: string;
  status: ProfileState;
  /** `null` when ready, unchecked or not attributed. */
  reason: ProfileStatusReason | null;
  capabilities: {
    chat: ProfileCapability;
    generate: ProfileCapability;
    illustrated?: ProfileCapability;
  };
}
