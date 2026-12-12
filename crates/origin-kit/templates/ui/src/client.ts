/**
 * This product's slice of the client.
 *
 * One typed function per command, so no component ever calls `command()` with a raw
 * string — let alone `invoke()` (ADR-0010).
 */

// origin-kit: if license
import { command, type LicenseApi, type LicenseStatus, type Workstation } from "@casoon/origin-client";
// origin-kit: else
import { command } from "@casoon/origin-client";
// origin-kit: end

export function greeting(): Promise<string> {
  return command<string>("example_greeting");
}
// origin-kit: if license

/** The commands `LicensePanel` works with (Settings.svelte). */
export const licenseApi: LicenseApi = {
  status: () => command<LicenseStatus>("license_status"),
  setKey: (key) => command<LicenseStatus>("license_set_key", { key }),
  removeKey: () => command<LicenseStatus>("license_remove_key"),
  workstations: () => command<Workstation[]>("license_workstations"),
  release: (workstation) => command<Workstation[]>("license_release", { workstation }),
};
// origin-kit: end
