<script lang="ts">
  import { toOriginError, type LicenseApi, type LicenseStatus, type OriginError, type Workstation } from "@casoon/origin-client";

  /**
   * The license section of an application's settings: status, key entry and the license's
   * workstations (freeing the seat of an old computer). The application passes its own
   * commands as `api` and says in `description` what the trial and the restricted mode mean.
   */
  interface Props {
    api: LicenseApi;
    description?: string;
    keyPlaceholder?: string;
    /** Asked before a workstation is removed from the license; `window.confirm` by default. */
    confirm?: (message: string) => Promise<boolean>;
    locale?: string;
  }

  let {
    api,
    description,
    keyPlaceholder = "TOOL-XXXX-XXXX-XXXX-XXXX",
    confirm = (message: string) => Promise.resolve(window.confirm(message)),
    locale = "de-DE",
  }: Props = $props();

  let status = $state<LicenseStatus | null>(null);
  let workstations = $state<Workstation[]>([]);
  let key = $state("");
  let busy = $state(false);
  let error = $state<OriginError | null>(null);

  const day = (value: string | null) => (value ? new Date(value).toLocaleDateString(locale) : "unbegrenzt");
  const moment = (value: string) => new Date(value).toLocaleString(locale, { dateStyle: "short", timeStyle: "short" });
  const overbooked = $derived(workstations.filter((entry) => entry.overbooked_until !== null));

  async function attempt(action: () => Promise<void>) {
    busy = true;
    try {
      await action();
      error = null;
    } catch (thrown) {
      error = toOriginError(thrown);
      status = await api.status().catch(() => status);
    } finally {
      busy = false;
    }
  }

  async function loadWorkstations() {
    await attempt(async () => {
      workstations = await api.workstations();
      status = await api.status();
    });
  }

  $effect(() => {
    void attempt(async () => {
      status = await api.status();
    }).then(() => {
      if (status?.key_present) void loadWorkstations();
    });
  });

  function save() {
    void attempt(async () => {
      status = await api.setKey(key);
      key = "";
      workstations = await api.workstations();
    });
  }

  async function remove() {
    const removeKey = api.removeKey;
    if (!removeKey || !(await confirm("Lizenz von diesem Arbeitsplatz entfernen? Der Platz wird frei."))) return;
    await attempt(async () => {
      status = await removeKey();
      workstations = [];
    });
  }

  async function release(entry: Workstation) {
    const name = entry.name ?? entry.id;
    if (!(await confirm(`„${name}“ von der Lizenz abmelden? Sein Platz wird frei, etwa nach dem Umzug auf einen neuen Rechner.`))) return;
    await attempt(async () => {
      workstations = await api.release(entry.id);
      status = await api.status();
    });
  }
</script>

<section class="space-y-3 rounded-lg border border-border-subtle bg-surface p-4" aria-labelledby="origin-license-title">
  <h2 id="origin-license-title" class="text-sm font-semibold">Lizenz</h2>
  {#if description}
    <p class="text-xs text-muted">{description}</p>
  {/if}
  {#if error}
    <p role="alert" class="text-sm text-critical">{error.message}</p>
  {/if}
  {#if status}
    {#if status.access === "licensed"}
      <dl class="grid grid-cols-[max-content_1fr] gap-x-4 gap-y-1 text-sm">
        <dt class="text-muted">Lizenziert für</dt>
        <dd>{status.customer}</dd>
        {#if status.seats !== null}
          <dt class="text-muted">Arbeitsplätze</dt>
          <dd>{status.seats}</dd>
        {/if}
        {#if status.features !== null}
          <dt class="text-muted">Funktionen</dt>
          <dd>{status.features.join(", ")}</dd>
        {/if}
        {#if status.overbooked_until}
          <dt class="text-muted">Dieser Arbeitsplatz</dt>
          <dd class="text-warning">überbucht bis {moment(status.overbooked_until)}</dd>
        {/if}
        <dt class="text-muted">Nutzung bis</dt>
        <dd>
          {day(status.expires_on)}
          {#if status.expires_in_days !== null && status.expires_in_days <= 30}
            <span class="text-warning">
              – {status.expires_in_days <= 0
                ? "endet heute"
                : `noch ${status.expires_in_days} Tage`}
            </span>
          {/if}
        </dd>
        {#if status.max_version}
          <dt class="text-muted">Gilt für Version</dt>
          <dd>bis {status.max_version}</dd>
        {/if}
        <dt class="text-muted">Updates bis</dt>
        <dd>{day(status.updates_until)}</dd>
      </dl>
    {:else}
      <p class="text-sm">
        {#if status.access === "trial"}
          Testzeitraum bis {day(status.trial_ends_on)}.
        {:else}
          Ohne Lizenz – eingeschränkter Betrieb.
        {/if}
        {#if status.problem}
          <span class="text-critical">{status.problem}</span>
        {/if}
      </p>
    {/if}

    {#if workstations.length > 0}
      <h3 class="pt-1 text-sm font-semibold">
        Arbeitsplätze: {workstations.length - overbooked.length}{status.seats !== null ? ` von ${status.seats}` : ""} belegt{overbooked.length
          ? `, ${overbooked.length} überbucht`
          : ""}
      </h3>
      <table class="w-full text-sm">
        <thead class="text-left text-muted">
          <tr>
            <th class="font-normal">Name</th>
            <th class="font-normal">Version</th>
            <th class="font-normal">Zuletzt gemeldet</th>
            <th class="font-normal">Platz</th>
            <th><span class="sr-only">Aktion</span></th>
          </tr>
        </thead>
        <tbody>
          {#each workstations as entry (entry.id)}
            <tr class="border-t border-border-subtle">
              <td class="py-1">{entry.name ?? "–"}{entry.this ? " (dieser)" : ""}</td>
              <td>{entry.app_version ?? "–"}</td>
              <td>{moment(entry.last_seen_at)}</td>
              <td class={entry.overbooked_until ? "text-warning" : ""}>
                {entry.overbooked_until === null ? "belegt" : `überbucht bis ${moment(entry.overbooked_until)}`}
              </td>
              <td class="text-right">
                {#if !entry.this}
                  <button type="button" class="text-critical hover:underline disabled:opacity-50" disabled={busy} onclick={() => void release(entry)}>
                    Abmelden
                  </button>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}

    <form
      class="flex flex-wrap items-end gap-2"
      onsubmit={(event) => {
        event.preventDefault();
        save();
      }}
    >
      <label class="flex w-80 max-w-full flex-col gap-1 text-sm">
        <span class="text-muted">{status.key_present ? "Anderen Lizenzschlüssel eintragen" : "Lizenzschlüssel"}</span>
        <input
          bind:value={key}
          autocomplete="off"
          spellcheck="false"
          placeholder={keyPlaceholder}
          class="rounded-md border border-border-subtle bg-surface px-2 py-1.5 font-mono"
        />
      </label>
      <button
        type="submit"
        class="rounded-md bg-accent px-3 py-1.5 text-sm text-white disabled:opacity-50"
        disabled={busy || key.trim() === ""}
      >
        {busy ? "Wird geprüft …" : "Freischalten"}
      </button>
      {#if status.key_present && api.removeKey}
        <button type="button" class="px-2 py-1.5 text-sm text-muted hover:underline" disabled={busy} onclick={() => void remove()}>
          Lizenz entfernen
        </button>
      {/if}
    </form>
  {/if}
</section>
