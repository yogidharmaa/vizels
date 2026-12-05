<script lang="ts">
  // "Continue with Google" — official Sign in with Google button, Light theme,
  // pill shape (fill #FFFFFF, 1px #747775 stroke inside, #1F1F1F text, 4-colour G).
  import { t } from '../lib/state.svelte';
  import GoogleG from './GoogleG.svelte';

  interface Props {
    onclick: () => void;
    busy?: boolean;
    disabled?: boolean;
    /** While waiting for the browser: lets the user stop waiting (tab closed, changed mind). */
    oncancel?: () => void;
  }

  let { onclick, busy = false, disabled = false, oncancel }: Props = $props();
</script>

<span class="gwrap">
<button type="button" class="gsi" disabled={disabled || busy} class:busy {onclick}>
  <span class="g" aria-hidden="true"><GoogleG size={20} /></span>
  {#if busy}
    <span class="spin" aria-hidden="true"></span>
  {:else}
    <span class="txt">{t('g.continue')}</span>
  {/if}
</button>
{#if busy && oncancel}
  <button type="button" class="gcancel" onclick={oncancel}>{t('g.cancel')}</button>
{/if}
</span>

<style>
  .gwrap {
    display: inline-flex;
    align-items: center;
    gap: 10px;
  }
  .gcancel {
    padding: 6px 8px;
    border-radius: 12px;
    color: var(--txt2);
    font: 600 12px/1 var(--font);
  }
  .gcancel:hover {
    background: var(--surface-hi);
    color: var(--txt);
  }
  .gsi {
    position: relative;
    display: inline-flex;
    align-items: center;
    gap: 10px;
    height: 40px;
    padding: 0 16px 0 12px;
    border-radius: 20px;
    background: #ffffff;
    box-shadow: inset 0 0 0 1px #747775;
    color: #1f1f1f;
    font: 500 14px/20px 'Google Sans', Roboto, 'Segoe UI Variable Text', 'Segoe UI', Arial, sans-serif;
    letter-spacing: 0.25px;
    white-space: nowrap;
    transition: background 0.16s;
  }
  .gsi:hover:not(:disabled) {
    background: #f2f2f2;
  }
  .gsi:active:not(:disabled) {
    background: #e8e8e8;
  }
  .gsi:disabled {
    opacity: 0.6;
    cursor: default;
  }
  .g {
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
  }
  .spin {
    width: 16px;
    height: 16px;
    margin: 0 40px;
    border-radius: 50%;
    border: 2px solid #c7c7c7;
    border-top-color: #4285f4;
    animation: spin 0.8s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
