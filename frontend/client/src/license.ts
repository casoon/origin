/**
 * The license as `origin-license` reports it. The commands are the application's own
 * (it decides who may enter a key); it hands them to `LicensePanel` as a `LicenseApi`.
 */

/** `licensed`: a valid license; `trial`: no license, everything works; `restricted`: the application's reduced mode. */
export type LicenseAccess = "licensed" | "trial" | "restricted";

export interface LicenseStatus {
  access: LicenseAccess;
  customer: string | null;
  seats: number | null;
  /** Last day of use, `YYYY-MM-DD`. */
  expires_on: string | null;
  /** Last release date covered by the license, `YYYY-MM-DD`. */
  updates_until: string | null;
  /** Highest application version the license covers (`1` is every 1.x), `null`: every version. */
  max_version: string | null;
  /** Days until `expires_on` (0: the last day), for a reminder; `null` without an end. */
  expires_in_days: number | null;
  /** This workstation is beyond the license's seats and works until then. */
  overbooked_until: string | null;
  /** What the license unlocks; `null`: everything. */
  features: string[] | null;
  trial_ends_on: string | null;
  trial_days_left: number | null;
  key_present: boolean;
  /** Why a present key does not license this workstation. */
  problem: string | null;
}

export interface Workstation {
  id: string;
  name: string | null;
  app_version: string | null;
  activated_at: string;
  last_seen_at: string;
  overbooked_until: string | null;
  /** This workstation. */
  this: boolean;
}

export interface LicenseApi {
  status(): Promise<LicenseStatus>;
  setKey(key: string): Promise<LicenseStatus>;
  /** Optional: gives this workstation's seat back and forgets the key. */
  removeKey?(): Promise<LicenseStatus>;
  workstations(): Promise<Workstation[]>;
  release(workstation: string): Promise<Workstation[]>;
}
