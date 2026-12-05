<script lang="ts">
  // "Add link": URL field with automatic detection (Google Meet, Zoom, Docs…).
  import { onMount } from 'svelte';
  import { store, t } from '../../lib/state.svelte';
  import { linkLabel, linkName, normalizeUrl } from '../../lib/attach';
  import Icon from '../../ui/Icon.svelte';

  let value = $state('');
  let input: HTMLInputElement | undefined = $state();
  let tried = $state(false);

  const url = $derived(normalizeUrl(value));
  const label = $derived(url ? linkLabel(url) : '');

  onMount(() => {
    const id = setTimeout(() => input?.focus(), 60);
    return () => clearTimeout(id);
  });

  function add() {
    tried = true;
    if (!url) return;
    store.formAddLink(url, linkName(url));
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Enter') {
      e.preventDefault();
      add();
    }
  }
</script>

<div class="pop">
  <div class="hd">
    <span class="hi"><Icon name="link" size={14} stroke={2.2} /></span>
    <span class="t-body-b">{t('link.title')}</span>
  </div>
  <input
    bind:this={input}
    bind:value
    class="inp"
    class:bad={tried && !url}
    type="url"
    spellcheck="false"
    autocomplete="off"
    placeholder={t('link.placeholder')}
    aria-label={t('link.title')}
    onkeydown={onKey}
  />
  {#if url}
    <div class="det">
      <span class="badge">URL</span>
      <span class="dt">
        <span class="dl">{label}</span>
        <span class="ds">{t('link.detected')}</span>
      </span>
    </div>
  {:else if tried}
    <div class="bad-msg">{t('link.invalid')}</div>
  {/if}
  <div class="row">
    <button type="button" class="btn" onclick={() => (store.rf.pop = null)}>{t('form.cancel')}</button>
    <button type="button" class="btn primary" disabled={!url} onclick={add}>{t('link.add')}</button>
  </div>
</div>

<style>
  .pop {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px;
    border-radius: 18px;
    background: #0c0c0f;
    box-shadow: inset 0 0 0 1px #2a2a31;
  }
  .hd {
    display: flex;
    align-items: center;
    gap: 9px;
  }
  .hi {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 8px;
    background: #0b2233;
    color: var(--blue-rim);
  }
  .inp {
    height: 38px;
    padding: 0 12px;
    border: none;
    border-radius: 11px;
    background: #0e0e11;
    box-shadow: inset 0 0 0 1.5px var(--blue-rim);
    font: 400 13px/1 var(--font);
    color: var(--txt);
    outline: none;
  }
  .inp.bad {
    box-shadow: inset 0 0 0 1.5px var(--red-soft);
  }
  .det {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    border-radius: 11px;
    background: #111115;
    box-shadow: inset 0 0 0 1px #1f1f25;
  }
  .badge {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 7px;
    background: #0284c7;
    color: #fff;
    font: 700 9px/1 var(--font);
  }
  .dt {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .dl {
    font: 500 12.5px/1.2 var(--font);
  }
  .ds {
    font: 400 11px/1.2 var(--font);
    color: var(--muted);
  }
  .bad-msg {
    font: 400 11.5px/1.2 var(--font);
    color: var(--red-soft);
  }
  .row {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
