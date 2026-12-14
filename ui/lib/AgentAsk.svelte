<script lang="ts">
  // "Ask first" (src/agent_guard.rs): an assistant or script waits for a yes before it acts. The
  // question says who it calls itself, where it would act, and all of what it would do.
  import { _ } from "./i18n.svelte";
  import { onDestroy } from "svelte";
  import { AGENT_DOES, type AgentAnswer, type AgentQuestion } from "./api";
  import Modal from "./Modal.svelte";

  let { q, onanswer }: { q: AgentQuestion; onanswer: (a: AgentAnswer) => void } = $props();

  // The question can come up under someone's typing, so it takes no key at first, and typing on
  // starts that wait again: only after a second without a key does it listen. Then Deny has the
  // keyboard, and the buttons that say yes are more than one Tab away from it, as a Tab and an
  // Enter may be the end of a command.
  let ready = $state(false);
  let deny = $state<HTMLButtonElement>();
  let timer = 0;
  function calm() {
    ready = false;
    clearTimeout(timer);
    timer = setTimeout(() => (ready = true), 1000);
  }
  calm();
  const OURS = ["Tab", "Shift", "Enter", " ", "Escape", "ArrowUp", "ArrowDown", "PageUp", "PageDown", "Home", "End"];
  function key(e: KeyboardEvent) {
    if (ready && OURS.includes(e.key)) return;
    // Copying what it would do is no typing.
    if (ready && (e.ctrlKey || e.metaKey)) return;
    e.preventDefault();
    e.stopPropagation();
    deny?.focus();
    calm();
  }

  let left = $state(0);
  const count = () => (left = Math.max(0, Math.round((q.until - Date.now()) / 1000)));
  count();
  const clock = setInterval(count, 1000);
  onDestroy(() => (clearInterval(clock), clearTimeout(timer)));

  const lines = $derived(q.what.split("\n").length);
</script>

<svelte:window onkeydowncapture={key} />

<Modal title={_("Allow this?")} width={610} onclose={() => ready && onanswer("deny")}>
  {#snippet foot()}
    <button class="primary" disabled={!ready} onclick={() => onanswer("once")}>{_("Allow once")}</button>
    {#if q.tab}<button disabled={!ready} onclick={() => onanswer("tab")}>{q.targets.length > 1 ? _("Allow for these tabs until they close") : _("Allow for this tab until it closes")}</button>{/if}
    <button bind:this={deny} data-enter {@attach (el) => el.focus()} onclick={() => onanswer("deny")}>{_("Deny")}</button>
    <span class="weak left">{_("Denied by itself in {n} s", { n: left })}</span>
  {/snippet}
  <div class="form">
    <span>{_("Who")}</span><b>{_(q.who)}</b>
    <span>{_("Where")}</span>
    <div class="col">
      {#each q.targets as t, i (i)}
        <span>{#if t.name || !t.host}<b>{t.name || _("xtermium itself")}</b>{/if} {#if t.host && t.host !== t.name}<code>{t.host}</code>{/if}</span>
      {/each}
    </div>
    <span>{_("Wants to")}</span><b>{AGENT_DOES[q.tool] ? _(AGENT_DOES[q.tool]) : q.tool}</b>
  </div>
  {#if q.what}
    <!-- Left to right, character by character as it runs: letters of right-to-left scripts would
         otherwise change places with what's around them. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex (it scrolls by the keyboard) -->
    <pre tabindex="0">{q.what}</pre>
    {#if lines > 10}<p class="warn">{_("{n} lines: scroll to read them all.", { n: lines })}</p>{/if}
  {/if}
  <p class="weak">{_("The name is what it calls itself: xtermium can't check it. Settings › MCP and each session's own rule say what asks.")}</p>
</Modal>

<style>
  p {
    margin: 0;
  }
  .col {
    display: flex;
    flex-direction: column;
    gap: 2px;
    max-height: calc(var(--row) * 6);
    overflow-y: auto;
    overflow-wrap: anywhere;
    user-select: text;
  }
  b {
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  pre {
    flex-shrink: 0;
    margin: 0;
    padding: 8px 13px;
    max-height: calc(var(--row) * 11);
    overflow: auto;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    direction: ltr;
    unicode-bidi: bidi-override;
    text-align: left;
    font-family: var(--mono);
    font-size: var(--t-s);
    border-radius: var(--r-control);
    background: rgba(var(--deep-rgb), 1);
    user-select: text;
  }
  .left {
    margin-inline-start: auto;
    font-variant-numeric: tabular-nums;
  }
</style>
