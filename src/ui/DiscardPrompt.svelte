<script lang="ts">
  // "Discard changes?" for the Agenda (event / task forms): looks and keys like the Reminders
  // one — a full-notch card, Esc keeps editing, Enter discards. It covers the notch, so
  // nothing underneath can be touched while it is up, yet the form behind keeps its state.
  import { onMount } from 'svelte';
  import { store, t } from '../lib/state.svelte';
  import { contentIn, contentOut, veilIn, veilOut } from '../lib/transitions';
  import { VIEW_SIZES } from '../lib/sizes';
  import Icon from './Icon.svelte';
  import Keycap from './Keycap.svelte';

  interface Props {
    onkeep: () => void;
    ondiscard: () => void;
    /** Other wording (e.g. "save the other draft too?"); defaults to "Discard changes?". */
    title?: string;
    msg?: string;
    keepLabel?: string;
    /** Label of the Enter button. */
    goLabel?: string;
    /** Enter button is a plain action (blue) rather than a red discard. */
    primary?: boolean;
  }
  let { onkeep, ondiscard, title, msg, keepLabel, goLabel, primary = false }: Props = $props();

  const CARD = VIEW_SIZES.confirm;
  let keepBtn: HTMLButtonElement | undefined = $state();
  // Keys work wherever the focus was; the card takes it so they cannot reach the page below,
  // and hands it back on the way out (a lost focus made the next Esc fold the whole notch).
  let before: HTMLElement | null = null;
  let up = false;
  /** Called once: when the card starts to leave (its fade-out lingers while the notch regrows). */
  function release() {
    if (!up) return;
    up = false;
    store.setAsk(false);
    if (before?.isConnected) before.focus();
  }
  onMount(() => {
    before = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    up = true;
    store.setAsk(true);
    keepBtn?.focus();
    return release;
  });

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      onkeep();
    } else if (e.key === 'Enter') {
      e.preventDefault();
      e.stopPropagation();
      ondiscard();
    }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="veil" role="alertdialog" tabindex="-1" aria-label={title ?? t('cmp.discardTitle')} in:veilIn out:veilOut onoutrostart={release} onkeydown={onKey} onpointerdown={(e) => e.stopPropagation()}>
  <!-- Fixed size, pinned to the top like the Reminders card: the notch shrinks around it
       instead of squeezing it, and it fades in once the notch has mostly arrived. -->
  <div class="card" style:width="{CARD.w}px" style:height="{CARD.h}px" style:margin-left="{-CARD.w / 2}px" in:contentIn out:contentOut>
    <span class="disc" style:--halo="#3b2e08" style:--core="#2a2208" style:--glyph="var(--yel)">
      <Icon name="warn" size={17} stroke={2.6} />
    </span>
    <div class="t-title ttl">{title ?? t('cmp.discardTitle')}</div>
    <div class="t-body msg">{msg ?? t('cmp.discardMsg')}</div>
    <div class="row">
      <button type="button" class="btn big tall" bind:this={keepBtn} onclick={onkeep}>
        {keepLabel ?? t('discard.keep')}<Keycap label="Esc" flat />
      </button>
      <button type="button" class="btn big tall {primary ? 'primary' : 'danger'}" onclick={ondiscard}>
        {goLabel ?? t('discard.discard')}<Keycap label="Enter ↵" flat tone="light" />
      </button>
    </div>
  </div>
</div>

<style>
  /* The notch clips and contains fixed boxes, so this fills exactly the notch. */
  .veil {
    position: fixed;
    inset: 0;
    z-index: 50;
    background: #000;
  }
  .card {
    position: absolute;
    top: 0;
    left: 50%;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 16px 18px;
    text-align: center;
  }
  .ttl {
    margin-top: 8px;
    font-size: 15.5px;
  }
  .msg {
    margin-top: 4px;
    max-width: 300px;
    color: var(--txt2);
    font-size: 12.5px;
    line-height: 1.45;
  }
  .row {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
    width: 100%;
    margin-top: 14px;
  }
  .btn.tall {
    height: 40px;
    border-radius: 20px;
    gap: 8px;
  }
</style>
