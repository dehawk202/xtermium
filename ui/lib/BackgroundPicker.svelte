<script lang="ts">
  // Picks what's behind the window (Settings › Appearance), as rows of a `.form` grid: whose it is
  // (every workspace's, or only the one in use), one or several of the built-in shaders, each shown
  // running (shaders.ts), or a picture or a shader from a file or a link, how a picture fits, and how much
  // of it shows. Shaders are compiled first: one that doesn't compile
  // isn't kept, and says why.
  import { _ } from "./i18n.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { FITS, type Background, type Settings } from "./api";
  import { OS } from "./actions";
  import Icon from "./Icon.svelte";
  import { shadersIn, toggled } from "./backdrop";
  import { fault, show } from "./shader";
  import { NAMES, SHADERS } from "./shaders";
  import { app, toast } from "./state.svelte";
  import { filled } from "./slider";
  import { EFFECTS, listenNow, setSound, soundOptions } from "./sound";

  /** Whose background the rows below set: every workspace's, or the one in use's own (it starts
   *  on the one this window shows). */
  let own = $state(!!app.settings!.workspace_backgrounds[app.store.id]?.kind);
  /** Its id, as the backend takes it ("" for every workspace's). */
  const of = $derived(own ? app.store.id : "");
  /** A workspace with none of its own yet: nothing, at the starting strength. */
  const none = $state<Background>({ kind: "", name: "", show: 0.25, fit: "fill", stamp: 0 });
  const b = $derived(own ? (app.settings!.workspace_backgrounds[app.store.id] ?? none) : app.settings!.background);
  /** The strength a new background starts at (src/settings.rs `Background`), for its reset
   *  button: null while asking. */
  let start = $state<number | null>(null);
  invoke<Settings>("default_settings").then((d) => (start = none.show = d.background.show));
  const same = $derived(start === null || Math.abs(b.show - start) < 0.001);
  const title = $derived(start === null ? "" : _("Reset to {keys}", { keys: _("{n} %", { n: Math.round(start * 100) }) }));

  /** The strength back to its default, with an Undo, as Settings' other reset buttons do. The
   *  button hides now, so the keyboard goes to the slider beside it. */
  function resetShow(e: MouseEvent) {
    const [it, was, slider] = [b, b.show, (e.currentTarget as HTMLElement).parentElement?.querySelector("input")];
    b.show = start!;
    slider?.focus();
    toast(_("Back to the default."), { label: _("Undo"), run: () => (it.show = was) });
  }
  let url = $state("");
  let busy = $state(false);
  let error = $state("");
  /** The sound test's options (sound.ts). */
  const heed = $state(soundOptions());
  /** Why nothing is heard, asked when this opens too. */
  let deaf = $state("");
  const hearIt = async () => (deaf = heed.on ? await listenNow() : (await listenNow(), ""));
  if (heed.on) void hearIt();
  const full = $derived(_("Reset to {keys}", { keys: _("{n} %", { n: 100 }) }));
  /** One effect's slider back to its default. The button hides, so the keyboard goes to the slider. */
  function resetMuch(e: MouseEvent, id: keyof typeof heed.much) {
    heed.much[id] = 1;
    setSound({ much: $state.snapshot(heed.much) });
    (e.currentTarget as HTMLElement).parentElement?.querySelector<HTMLInputElement>("input[type=range]")?.focus();
  }
  /** The built-in shaders it is now. */
  const on = $derived(shadersIn(b, NAMES));

  async function set(kind: "" | "image" | "shader", name: string, data: string) {
    error = "";
    if (kind === "shader") {
      const why = await fault(data);
      if (why) return void (error = _("The shader doesn't compile: {why}", { why }));
    }
    try {
      app.settings = await invoke<Settings>("background_set", { workspace: of, kind, name, data });
      url = "";
    } catch (e) {
      error = String(e);
    }
  }

  /** Adds a built-in shader to the ones shown, or takes it out. One at a time, so two quick clicks
   *  both count. What's kept as the source is the first one's, for a version that knows no others. */
  let turn = Promise.resolve();
  const toggle = (one: string, src: string) =>
    (turn = turn.then(async () => {
      const name = toggled(b, NAMES, one);
      const why = await fault(src);
      if (why && !on.includes(one)) return void (error = _("The shader doesn't compile: {why}", { why }));
      const first = SHADERS.find(([n]) => name.startsWith(n));
      await (first ? set("shader", name, first[1]) : set("", "", ""));
    }));

  /** The system's own file dialog (src/support.rs): the page's picker left shader files greyed
   *  out on some desktops. */
  async function pickFile() {
    [busy, error] = [true, ""];
    try {
      const got = await invoke<["image" | "shader", string, string] | null>("pick_background");
      if (got) await set(got[0], got[1], got[2]);
    } catch (e) {
      error = String(e);
    }
    busy = false;
  }

  async function link() {
    [busy, error] = [true, ""];
    try {
      const [kind, data] = await invoke<["image" | "shader", string]>("fetch_background", { url });
      await set(kind, url.trim(), data);
    } catch (e) {
      error = String(e);
    }
    busy = false;
  }
</script>

<span>{_("Show it in")}</span>
<div class="row wrap" role="group" aria-label={_("Show it in")}>
  <button class:selected={!own} aria-pressed={!own} onclick={() => (own = false)}>{_("Every workspace")}</button>
  <button class:selected={own} aria-pressed={own} onclick={() => (own = true)} title={_("Only {name} shows it, instead of every workspace's", { name: app.workspace || _("Default") })}>{_("This workspace")}</button>
</div>
<span class="top">{_("Behind the window")}</span>
<div class="col">
  <div class="row wrap" role="group" aria-label={_("Built-in shaders")}>
    {#each SHADERS as [name, src] (name)}
      <button class="tile" class:selected={on.includes(name)} aria-pressed={on.includes(name)} disabled={busy} onclick={() => toggle(name, src)}>
        <canvas {@attach (el) => show(el, [src], true)}></canvas>{_(name)}
      </button>
    {/each}
  </div>
  <span class="weak">{_("Pick one, or several to show them together.")}</span>
  <div class="row">
    <span class="grow name" class:weak={!b.kind} title={b.name}>
      {b.kind === "shader" ? (b.name ? _("Shader: {name}", { name: on.map((n) => _(n)).join(" + ") || b.name }) : _("Shader")) : b.kind ? (b.name ? _("Picture: {name}", { name: b.name }) : _("Picture")) : _("Nothing")}
    </span>
    <button disabled={busy} onclick={pickFile}><Icon name="upload" />{_("File…")}</button>
    {#if b.kind}<button onclick={() => set("", "", "")}><Icon name="trash" />{_("Remove")}</button>{/if}
  </div>
  <div class="row">
    <input class="grow" bind:value={url} placeholder={_("https://… link to a picture or a shader file")} onkeydown={(e) => e.key === "Enter" && url.trim() && link()} />
    <button disabled={!url.trim() || busy} onclick={link}>{#if busy}<Icon name="loader-alt" spin />{/if}{_("Use link")}</button>
  </div>
  {#if error}<pre class="error">{error}</pre>{/if}
</div>
{#if b.kind === "image"}
  <span>{_("Fit")}</span>
  <div class="row wrap" role="group" aria-label={_("Fit")}>
    {#each FITS as [id, name] (id)}<button class:selected={b.fit === id} aria-pressed={b.fit === id} onclick={() => (b.fit = id)}>{_(name)}</button>{/each}
  </div>
{/if}
<span>{_("Strength")}</span>
<div class="row">
  <input type="range" min="0.05" max="0.95" step="0.05" bind:value={b.show} disabled={!b.kind} {@attach filled(b.show)} />{_("{n} %", { n: Math.round(b.show * 100) })}
  <!-- its way back to the default, as the other sliders have; it keeps its place while hidden -->
  <button class="flat icon-only back" class:same disabled={same || !b.kind} {title} aria-label={title} onclick={resetShow}><Icon name="refresh" /></button>
</div>

{#if b.kind === "shader"}
  <span class="top">{_("Sound")}</span>
  <div class="col">
    <label class="check"><input type="checkbox" bind:checked={heed.on} onchange={() => (setSound({ on: heed.on }), hearIt())} />{_("Move with what this computer plays (test)")}</label>
    {#if heed.on && OS === "macos"}<span class="weak">{_("Nothing moves? Allow xtermium in System Settings › Privacy & Security › Screen & System Audio Recording.")}</span>{/if}
    {#if deaf}<pre class="error">{deaf}</pre>{/if}
  </div>
  {#if heed.on}
    <span class="top">{_("Effects")}</span>
    <div class="col">
      {#each EFFECTS as [id, name] (id)}
        {@const on = !heed.off.includes(id)}
        <div class="row effect">
          <label class="check"><input type="checkbox" checked={on} onchange={() => setSound({ off: (heed.off = on ? [...heed.off, id] : heed.off.filter((e) => e !== id)) })} />{_(name)}</label>
          <input type="range" aria-label={_(name)} min="0.1" max="2" step="0.1" disabled={!on} bind:value={heed.much[id]} oninput={() => setSound({ much: $state.snapshot(heed.much) })} {@attach filled(heed.much[id])} />{_("{n} %", { n: Math.round(heed.much[id] * 100) })}
          <button class="flat icon-only back" class:same={heed.much[id] === 1} disabled={!on} title={full} aria-label={full} onclick={(e) => resetMuch(e, id)}><Icon name="refresh" /></button>
        </div>
      {/each}
    </div>
  {/if}
{/if}

<style>
  .col {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  /* beside the first of several rows, not halfway down them */
  span.top {
    align-self: start;
    line-height: var(--control);
  }
  /* as Settings' own reset buttons (`back`) */
  .back {
    margin-block: calc((var(--row) - var(--control)) / 2);
  }
  .back.same {
    visibility: hidden;
  }
  /* a built-in shader: its picture, running, over its name */
  .tile {
    --pad: 2px;
    flex-direction: column;
    gap: 3px;
    padding: var(--pad) var(--pad) 3px;
  }
  .tile canvas {
    width: 144px;
    height: 89px;
    border-radius: calc(var(--r-control) - var(--pad));
  }
  .effect label {
    flex: 0 0 144px;
  }
  .name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  pre {
    margin: 0;
    max-height: 144px;
    overflow: auto;
    white-space: pre-wrap;
    font-size: var(--t-s);
    user-select: text;
  }
</style>
