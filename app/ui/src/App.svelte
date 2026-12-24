<script lang="ts">
  // The app's shell: the skip link, the sidebar and the section the address names (lib/route.ts). The screens come
  // with their slices, and a section appears only once its screen exists.
  import { onMount, tick, untrack } from "svelte";

  import type { BriefView, HostTabs, LanguageTag, MachineSectionsView, Settings as Saved, SettingsChange } from "./lib/bindings";
  import type { ConsoleSource } from "./lib/console";
  import { type DailySource, Discussed } from "./lib/daily.svelte";
  import { Decisions, type DecisionSource } from "./lib/decisions.svelte";
  import type { Catalog } from "./lib/i18n";
  import { type LeversSource, quotaOf } from "./lib/levers";
  import { draw, type Look, type Saving } from "./lib/look";
  import type { ListMode } from "./lib/moviola/listbox";
  import type { MoviolaSource } from "./lib/moviola/types";
  import { dailyHref, href, parse, type Route, same, type Section, taskHref } from "./lib/route";
  import Brief from "./screens/Brief.svelte";
  import Console from "./screens/Console.svelte";
  import Daily from "./screens/Daily.svelte";
  import Idea from "./screens/Idea.svelte";
  import Moviola from "./screens/Moviola.svelte";
  import Session from "./screens/Session.svelte";
  import type { SessionSource } from "./lib/session";
  import type { Updates } from "./lib/updates.svelte";
  import Settings from "./screens/Settings.svelte";
  import Setup from "./screens/Setup.svelte";
  import type { SetupSource } from "./lib/setup";
  import Help from "./shell/Help.svelte";
  import type { Quota } from "./shell/Quota.svelte";
  import Sidebar from "./shell/Sidebar.svelte";
  import Toasts from "./shell/Toasts.svelte";
  import UpdateNotice from "./shell/UpdateNotice.svelte";

  interface Props {
    /** The catalog the app opened in. */
    strings: Catalog;
    /** Any language's catalog: the one chosen replaces `strings` without reloading. */
    catalogFor: (language: LanguageTag) => Catalog;
    product: string;
    load: () => Promise<BriefView>;
    /** The brief's second phase (#450): the sections of this machine, read after the queue. */
    loadMachine: () => Promise<MachineSectionsView>;
    /** The memo's commands (#477): the app's, or the harness's fixtures. */
    decisionSource: DecisionSource;
    /** The dailies' commands (#479): the app's, or the harness's fixtures. */
    dailySource: DailySource;
    /** On only for the harness's negative control: a memo with its fields before its options (prove/limits.js). */
    memoFieldsFirst?: boolean;
    /** The settings as `get_settings` answered them, before the shell was drawn. */
    settings: Saved;
    /** Saves the fields given, and answers what is saved (`set_settings`). */
    save: (change: SettingsChange) => Promise<Saved>;
    /** A fixture's quota for the sidebar, over the levers' (the harness's `quota=`), or none. */
    quota?: Quota | null;
    /** The levers' commands, or the harness's fixtures: the settings' areas, and the sidebar's quota. */
    levers?: LeversSource | null;
    /** This build's updates (lib/updates.svelte.ts), checked once at start, or none where nothing updates. */
    updates?: Updates | null;
    /** The moviola's portfolio and timelines: the app's commands, or the harness's fixtures. */
    moviola: MoviolaSource;
    /** The console's feed and the controller's actions: the app's commands, or the harness's fixtures. */
    consoleSource: ConsoleSource;
    /** The ideas and the sessions on a task (#478): the app's commands, or the harness's fixtures. */
    sessionSource: SessionSource;
    /** The host app of the sessions is on this machine (`get_app_info`): its tabs' setting shows (R06). */
    host?: boolean;
    /** The guided setup's commands (#483): the app's, or the harness's fixtures. */
    setupSource?: SetupSource | null;
    /** This machine had a tracker's configuration at start (`get_app_info`): the setup may be left before its end. */
    configured?: boolean;
    /** Off only for the harness's negative control: a moviola that does not redraw on a new direction. */
    observeTheme?: boolean;
    /** The list of moments as the product has it, or a negative control of the harness (lib/moviola/listbox.ts). */
    listMode?: ListMode;
    /** Called each time the screen the address names has drawn: the brief once its data or error is in the DOM, and
     * its second phase's answer. */
    onsettled?: () => void;
  }

  let { strings, catalogFor, product, load, loadMachine, decisionSource, dailySource, memoFieldsFirst = false, settings, save, quota = null, levers = null, updates = null, moviola, consoleSource, sessionSource, host = false, setupSource = null, configured = true, observeTheme = true, listMode = "window", onsettled }: Props =
    $props();

  // The principal's quota, from the levers' read: only with the owner's consent to the probes, read at start,
  // every five minutes (the probes' own cache), and after a change of principal or policy.
  let leversQuota: Quota | null = $state(null);
  async function readQuota(): Promise<void> {
    if (!levers) return;
    try {
      leversQuota = quotaOf(await levers.read());
    } catch {
      leversQuota = null;
    }
  }

  // The decisions of this session: they outlive the screens, so a decision keeps its seconds while the owner moves on.
  const decisions = new Decisions(untrack(() => decisionSource));
  // The tasks the dailies took to a chat: they outlive the screen too, until the dailies close.
  const discussed = new Discussed();

  /** `z`: undoes the newest decision or deferral in its seconds, back to its memo; or says there is nothing. */
  function undo(): void {
    const undone = decisions.undo();
    if (undone === null) {
      decisions.notify(words.message("toast-undo-none"));
      return;
    }
    decisions.notify(words.message("toast-undone", { n: undone.number }));
    if (undone.decision !== "defer") {
      location.hash = route.section === "daily" ? dailyHref(undone.number) : taskHref(undone.number);
    }
  }

  let route: Route = $state(parse(location.hash));
  let main: HTMLElement | undefined = $state();
  let look: Look = $state(untrack(() => ({ direction: settings.direction, density: settings.density })));
  let saving: Saving = $state({ kind: "idle" });
  // «Open at login», as saved: the core changes the system's list with it, or refuses and says why.
  let login: boolean = $state(untrack(() => settings.open_at_login));
  // What happens to the host's tabs at the end of work (#478, R06), as saved.
  let tabs: HostTabs = $state(untrack(() => settings.host_tabs));
  // The catalog every screen reads: a new one redraws their text, and nothing else.
  let words: Catalog = $state.raw(untrack(() => strings));

  function speak(next: Catalog): void {
    words = next;
    document.documentElement.lang = next.language;
    document.title = next.message("app-title");
  }

  /**
   * Another language at once, in place: the same address, scroll and focus, since only text changes and focus
   * follows navigation alone. Then saved; a save that fails puts the language back, and says why.
   */
  async function changeLanguage(language: LanguageTag): Promise<void> {
    const before = words;
    speak(catalogFor(language));
    try {
      await save({ language });
      saving = { kind: "saved" };
    } catch (error) {
      speak(before);
      saving = { kind: "failed", reason: String(error) };
    }
  }

  /** Drawn at once, then saved; a save that fails puts the page back as it was, and says why. */
  async function changeLook(change: Partial<Look>): Promise<void> {
    const before = look;
    look = { ...look, ...change };
    draw(look);
    try {
      const saved = await save(change);
      look = { direction: saved.direction, density: saved.density };
      saving = { kind: "saved" };
    } catch (error) {
      look = before;
      saving = { kind: "failed", reason: String(error) };
    }
    draw(look);
  }

  /** On at once, then saved; a save the system refuses puts the switch back, and says why. */
  async function changeLogin(on: boolean): Promise<void> {
    login = on;
    try {
      login = (await save({ open_at_login: on })).open_at_login;
      saving = { kind: "saved" };
    } catch (error) {
      login = !on;
      saving = { kind: "failed", reason: String(error) };
    }
  }

  /** Chosen at once, then saved; a save that fails puts the choice back, and says why. */
  async function changeTabs(next: HostTabs): Promise<void> {
    const before = tabs;
    tabs = next;
    try {
      tabs = (await save({ host_tabs: next })).host_tabs;
      saving = { kind: "saved" };
    } catch (error) {
      tabs = before;
      saving = { kind: "failed", reason: String(error) };
    }
  }

  /** The screens that say themselves when they have drawn: their data comes later than the frame. */
  const SELF_SETTLING: readonly Section[] = ["brief", "daily", "moviola", "console", "idea", "session", "settings", "setup"];

  function heading(): HTMLElement | null {
    return main?.querySelector<HTMLElement>("h1") ?? null;
  }

  async function follow(): Promise<void> {
    const next = parse(location.hash);
    if (same(next, route)) {
      await tick();
      onsettled?.();
      return;
    }
    route = next;
    await tick();
    // Focus follows navigation, and only navigation: the keyboard and a screen reader land on the new screen.
    heading()?.focus({ preventScroll: true });
    if (!SELF_SETTLING.includes(route.section)) {
      onsettled?.();
    }
  }

  // The keyboard: g and a letter goes to a section within 1.2 s, ? opens the help (its Esc is the dialog's own).
  // A letter acts only when no field holds the focus and no modifier is held; Esc leaves a field.
  const GO: Record<string, Section> = { b: "brief", d: "daily", m: "moviola", c: "console", s: "settings", i: "idea" };
  let going: ReturnType<typeof setTimeout> | null = null;
  let help = $state(false);
  let opener: HTMLElement | null = null;

  function openHelp(): void {
    if (!help) {
      opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
      help = true;
    }
  }

  async function closeHelp(): Promise<void> {
    help = false;
    await tick();
    opener?.focus();
  }

  function keydown(event: KeyboardEvent): void {
    // The setup is a room of its own: no section to go to, no help to open yet.
    if (event.ctrlKey || event.metaKey || event.altKey || help || route.section === "setup") {
      return;
    }
    const target = event.target instanceof HTMLElement ? event.target : null;
    const typing = target?.matches("textarea, select, [contenteditable], input:not([type=radio], [type=checkbox])") ?? false;
    if (typing) {
      if (event.key === "Escape") {
        target?.blur();
      }
      return;
    }
    if (going !== null) {
      clearTimeout(going);
      going = null;
      const section = GO[event.key];
      if (section) {
        event.preventDefault();
        location.hash = href(section);
        return;
      }
    }
    if (event.key === "g") {
      going = setTimeout(() => (going = null), 1200);
    } else if (event.key === "z") {
      event.preventDefault();
      undo();
    } else if (event.key === "?") {
      event.preventDefault();
      openHelp();
    }
  }

  function skip(event: MouseEvent): void {
    // The address stays the section's: #main would read as an unknown section.
    event.preventDefault();
    heading()?.focus();
  }

  onMount(() => {
    void readQuota();
    const quotaTimer = setInterval(() => void readQuota(), 5 * 60 * 1000);
    addEventListener("hashchange", follow);
    // Quietly: a failure at start shows nothing; a release ready shows its notice.
    void updates?.check();
    if (!SELF_SETTLING.includes(route.section)) {
      void tick().then(() => onsettled?.());
    }
    return () => {
      clearInterval(quotaTimer);
      removeEventListener("hashchange", follow);
    };
  });
</script>

<svelte:window onkeydown={keydown} />

{#if route.section === "setup" && setupSource}
  <div class="setup-room">
    <a class="skip" href="#main" onclick={skip}>{words.message("nav-skip")}</a>
    <Setup
      strings={words}
      {catalogFor}
      {product}
      step={route.step ?? "welcome"}
      {look}
      onlook={changeLook}
      onlanguage={changeLanguage}
      source={setupSource}
      {levers}
      {save}
      {configured}
      bind:main
      {...onsettled ? { onsettled } : {}}
    />
  </div>
{:else}
<div class="shell">
  <a class="skip" href="#main" onclick={skip}>{words.message("nav-skip")}</a>
  <Sidebar
    strings={words}
    {product}
    current={route.section}
    onhelp={openHelp}
    quota={quota ?? leversQuota}
  />
  <main id="main" tabindex="-1" bind:this={main}>
    {#if route.section === "brief"}
      <Brief strings={words} {load} {loadMachine} {decisions} task={route.task} fieldsFirst={memoFieldsFirst} {...onsettled ? { onsettled } : {}} />
    {:else if route.section === "daily"}
      <Daily strings={words} source={dailySource} {decisions} {discussed} task={route.task} {...onsettled ? { onsettled } : {}} />
    {:else if route.section === "moviola"}
      <Moviola
        strings={words}
        source={moviola}
        project={route.project}
        moment={route.moment}
        query={route.query}
        filters={route.filters}
        hide={route.hide}
        lane={route.lane}
        {observeTheme}
        {listMode}
        {...onsettled ? { onsettled } : {}}
      />
    {:else if route.section === "console"}
      <Console strings={words} source={consoleSource} sessions={sessionSource} {...onsettled ? { onsettled } : {}} />
    {:else if route.section === "settings"}
      <Settings strings={words} {catalogFor} {look} {saving} {login} {updates} {host} {tabs} onlook={changeLook} onlanguage={changeLanguage} onlogin={changeLogin} ontabs={changeTabs} area={route.area ?? "general"} setup={setupSource !== null} {levers} {save} onlevers={readQuota} {...onsettled ? { onsettled } : {}} />
    {:else if route.section === "idea"}
      <Idea strings={words} source={sessionSource} {...onsettled ? { onsettled } : {}} />
    {:else if route.section === "session" && route.task !== null}
      {#key `${route.task}-${route.from}`}
        <Session strings={words} source={sessionSource} task={route.task} from={route.from} {...onsettled ? { onsettled } : {}} />
      {/key}
    {/if}
  </main>
  {#if updates}
    <UpdateNotice strings={words} {updates} />
  {/if}
  <Toasts strings={words} {decisions} />
  {#if help}
    <Help strings={words} onclose={closeHelp} />
  {/if}
</div>
{/if}
