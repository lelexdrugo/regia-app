<script lang="ts">
  // The settings this version has, in their general area: how the app looks and how dense it is, each a group of
  // radio buttons, so the arrow keys move within it; whether the system opens the app at login (#481), a checkbox.
  // Each saves itself. Then the updates (#834): the version, and «Check for updates», or «Restart to update» when a
  // newer release is ready, the same offer as the notice in the corner. Last, the way back to the guided setup (#483/V12),
  // for whoever left it before its end, and the guided demo on a sample project (#845). The other areas, one link each above: the agents' services and principal, the
  // projects' levers, the budget's, the dailies' chat, the programs.
  import { tick } from "svelte";

  import type { Density, Direction, HostTabs, LanguageTag, Settings as Saved, SettingsChange, UpdateCheck } from "../lib/bindings";
  import type { Catalog } from "../lib/i18n";
  import type { LeversSource } from "../lib/levers";
  import { DENSITIES, DIRECTIONS, type Look, type Saving } from "../lib/look";
  import { SETTINGS_AREAS, type SettingsArea, setupHref } from "../lib/route";
  import type { Updates } from "../lib/updates.svelte";
  import LanguageSwitch from "../shell/LanguageSwitch.svelte";
  import Budget from "./settings/Budget.svelte";
  import Dailies from "./settings/Dailies.svelte";
  import Github from "./settings/Github.svelte";
  import Programs from "./settings/Programs.svelte";
  import Projects from "./settings/Projects.svelte";
  import Services from "./settings/Services.svelte";

  interface Props {
    strings: Catalog;
    catalogFor: (language: LanguageTag) => Catalog;
    look: Look;
    /** What the last save said. */
    saving: Saving;
    onlook: (change: Partial<Look>) => void;
    onlanguage: (language: LanguageTag) => void;
    /** «Open at login» (#481), off unless the owner turns it on. */
    login: boolean;
    onlogin: (on: boolean) => void;
    /** None where nothing updates, as in the harness. */
    updates?: Updates | null;
    /** The host app of the sessions is on this machine (#478): only then its tabs' setting shows (R06). */
    host?: boolean;
    /** What happens to the host's tabs at the end of work, as saved. */
    tabs?: HostTabs;
    ontabs?: (tabs: HostTabs) => void;
    /** The area the address names. */
    area?: SettingsArea;
    /** The app has the guided setup (#483): the general area offers to open it again. */
    setup?: boolean;
    /** The levers' commands, or the harness's fixtures. */
    levers?: LeversSource | null;
    /** Opens the guided demo on a sample project (#845), or none where the app has no demo. */
    ondemo?: (() => void) | null;
    /** `set_settings`, for the principal: the core asks the system's confirmation first. */
    save?: ((change: SettingsChange) => Promise<Saved>) | null;
    /** The principal or the policy changed: the sidebar's quota reads again. */
    onlevers?: (() => void) | undefined;
    /** Called once the area is drawn: the general one at once, the others when their read is in. */
    onsettled?: (() => void) | undefined;
  }

  let {
    strings,
    catalogFor,
    look,
    saving,
    onlook,
    onlanguage,
    login,
    onlogin,
    updates = null,
    host = false,
    tabs = "keep_open",
    ontabs,
    area = "general",
    setup = false,
    levers = null,
    ondemo = null,
    save = null,
    onlevers,
    onsettled,
  }: Props = $props();

  // The general area has nothing to read: it has drawn as soon as it is in the DOM. The others say it themselves.
  $effect(() => {
    if (area === "general" || !levers || (area === "services" && !save)) {
      void tick().then(() => onsettled?.());
    }
  });

  const TABS: HostTabs[] = ["keep_open", "close"];

  /** What a check the person asked for found, when it is not a release to install. */
  const HEARD: Record<Exclude<UpdateCheck["kind"], "ready">, string> = {
    up_to_date: "settings-updates-current",
    busy: "settings-updates-busy",
    unavailable: "settings-updates-unavailable",
    failed: "settings-updates-failed",
  };

  /** The message of what a check found; a release ready has its own line, with its version, above. */
  function heardKey(kind: UpdateCheck["kind"]): string {
    return kind === "ready" ? "settings-updates-check" : HEARD[kind];
  }

  const DIRECTION_NAMES: Record<Direction, string> = {
    montaggio: "dir-montaggio",
    foglio: "dir-foglio",
    nero: "dir-nero",
  };
  const DENSITY_NAMES: Record<Density, string> = {
    compact: "settings-density-compact",
    comfortable: "settings-density-comfortable",
  };
</script>

<div class="screen">
  <header class="titlerow">
    <h1 tabindex="-1">{strings.message("settings-title", { area: strings.message(`settings-area-${area}`) })}</h1>
  </header>
  <nav class="settings-nav" aria-label={strings.message("settings-areas")}>
    {#each SETTINGS_AREAS as each (each)}
      <a href={`#/settings/${each}`} aria-current={each === area ? "page" : undefined}>{strings.message(`settings-area-${each}`)}</a>
    {/each}
  </nav>
  {#if area !== "general" && levers}
    <div class="settings" data-area={area}>
      {#if area === "services" && save}
        <Services {strings} source={levers} {save} onchanged={onlevers} ondrawn={onsettled} />
      {:else if area === "projects"}
        <Projects {strings} source={levers} ondrawn={onsettled} />
      {:else if area === "budget"}
        <Budget {strings} source={levers} onchanged={onlevers} ondrawn={onsettled} />
      {:else if area === "dailies"}
        <Dailies {strings} source={levers} ondrawn={onsettled} />
      {:else if area === "programs"}
        <Programs {strings} source={levers} ondrawn={onsettled} />
      {:else if area === "github"}
        <Github {strings} source={levers} ondrawn={onsettled} />
      {/if}
    </div>
  {:else}
  <div class="settings">
    <section class="setting" aria-labelledby="setting-language">
      <div class="setting-label">
        <h2 id="setting-language">{strings.message("settings-language")}</h2>
        <p class="note">{strings.message("settings-language-help")}</p>
      </div>
      <LanguageSwitch {strings} {catalogFor} name="language-settings" labelledby="setting-language" {onlanguage} />
    </section>
    <section class="setting" aria-labelledby="setting-look">
      <div class="setting-label">
        <h2 id="setting-look">{strings.message("settings-look")}</h2>
      </div>
      <div class="choices" role="radiogroup" aria-labelledby="setting-look">
        {#each DIRECTIONS as direction (direction)}
          <label class="choice">
            <input
              type="radio"
              name="direction"
              value={direction}
              checked={look.direction === direction}
              onchange={() => onlook({ direction })}
            />
            <span>{strings.message(DIRECTION_NAMES[direction])}</span>
          </label>
        {/each}
      </div>
    </section>
    <section class="setting" aria-labelledby="setting-login">
      <div class="setting-label">
        <h2 id="setting-login">{strings.message("settings-login")}</h2>
      </div>
      <div class="choices">
        <label class="choice">
          <input
            type="checkbox"
            name="open-at-login"
            checked={login}
            onchange={(event) => onlogin(event.currentTarget.checked)}
          />
          <span>{strings.message("settings-login-on")}</span>
        </label>
      </div>
    </section>
    <section class="setting" aria-labelledby="setting-density">
      <div class="setting-label">
        <h2 id="setting-density">{strings.message("settings-density")}</h2>
      </div>
      <div class="choices" role="radiogroup" aria-labelledby="setting-density">
        {#each DENSITIES as density (density)}
          <label class="choice">
            <input
              type="radio"
              name="density"
              value={density}
              checked={look.density === density}
              onchange={() => onlook({ density })}
            />
            <span>{strings.message(DENSITY_NAMES[density])}</span>
          </label>
        {/each}
      </div>
    </section>
    {#if host}
      <section class="setting" aria-labelledby="setting-host-tabs">
        <div class="setting-label">
          <h2 id="setting-host-tabs">{strings.message("settings-host-tabs")}</h2>
          <p class="note">{strings.message("settings-host-tabs-help")}</p>
        </div>
        <div class="choices" role="radiogroup" aria-labelledby="setting-host-tabs">
          {#each TABS as choice (choice)}
            <label class="choice">
              <input type="radio" name="host-tabs" value={choice} checked={tabs === choice} onchange={() => ontabs?.(choice)} />
              <span>{strings.message(`settings-host-tabs-${choice}`)}</span>
            </label>
          {/each}
        </div>
      </section>
    {/if}
    {#if updates}
      {@const run = updates}
      <section class="setting" aria-labelledby="setting-updates">
        <div class="setting-label">
          <h2 id="setting-updates">{strings.message("settings-updates")}</h2>
          <p class="note" id="setting-updates-help">{strings.message("settings-updates-help", { version: run.version })}</p>
        </div>
        <div class="choices update-row">
          {#if run.ready}
            <button type="button" class="btn" disabled={run.installing} aria-describedby="setting-updates-help" onclick={() => run.install()}>
              {strings.message(run.installing ? "update-installing" : "update-restart")}
            </button>
          {:else}
            <button type="button" class="btn" disabled={run.checking} aria-describedby="setting-updates-help" onclick={() => run.check(true)}>
              {strings.message(run.checking ? "settings-updates-checking" : "settings-updates-check")}
            </button>
          {/if}
          <p class="note" role="status">
            {#if run.ready}
              {strings.message("settings-updates-ready", { version: run.ready })}
            {:else if run.installFailed}
              <span class="warning">{strings.message("update-install-failed")}</span>
            {:else if run.asked && run.heard && !run.checking}
              {#if run.heard.kind === "failed"}
                <span class="warning">{strings.message(HEARD.failed)}</span>
              {:else}
                {strings.message(heardKey(run.heard.kind))}
              {/if}
            {/if}
          </p>
        </div>
      </section>
    {/if}
    {#if setup}
      <!-- A plain link, always here: no notice insists, and the setup's last step lists what is still open. -->
      <section class="setting" aria-labelledby="setting-setup">
        <div class="setting-label">
          <h2 id="setting-setup">{strings.message("settings-setup")}</h2>
          <p class="note" id="setting-setup-help">{strings.message("settings-setup-help")}</p>
        </div>
        <div class="choices">
          <a class="btn" href={setupHref("finish")} aria-describedby="setting-setup-help">{strings.message("settings-setup-open")}</a>
        </div>
      </section>
    {/if}
    {#if ondemo}
      {@const openDemo = ondemo}
      <!-- Opened only from here or from the setup's last step: never over a screen by itself. -->
      <section class="setting" aria-labelledby="setting-demo">
        <div class="setting-label">
          <h2 id="setting-demo">{strings.message("demo-setting")}</h2>
          <p class="note" id="setting-demo-help">{strings.message("demo-setting-help")}</p>
        </div>
        <div class="choices">
          <button type="button" class="btn" data-demo-open aria-describedby="setting-demo-help" onclick={() => openDemo()}>{strings.message("demo-open")}</button>
        </div>
      </section>
    {/if}
  </div>
  <p class="saving note" role="status">
    {#if saving.kind === "saved"}
      {strings.message("settings-saved")}
    {:else if saving.kind === "failed"}
      <span class="warning">{strings.message("settings-save-failed", { reason: saving.reason })}</span>
    {/if}
  </p>
  {/if}
</div>
