<script lang="ts">
  // "Continue with Google" — official Sign in with Google button, Light theme,
  // pill shape (fill #FFFFFF, 1px #747775 stroke inside, #1F1F1F text, 4-colour G).
  import { t } from '../lib/state.svelte';

  interface Props {
    onclick: () => void;
    busy?: boolean;
    disabled?: boolean;
  }

  let { onclick, busy = false, disabled = false }: Props = $props();
</script>

<button type="button" class="gsi" disabled={disabled || busy} class:busy {onclick}>
  <span class="g" aria-hidden="true">
    <svg width="20" height="20" viewBox="0 0 48 48">
      <path
        fill="#EA4335"
        d="M24 9.5c3.54 0 6.71 1.22 9.21 3.6l6.85-6.85C35.9 2.38 30.47 0 24 0 14.62 0 6.51 5.38 2.56 13.22l7.98 6.19C12.43 13.72 17.74 9.5 24 9.5z"
      />
      <path
        fill="#4285F4"
        d="M46.98 24.55c0-1.57-.15-3.09-.38-4.55H24v9.02h12.94c-.58 2.96-2.26 5.48-4.78 7.18l7.73 6c4.51-4.18 7.09-10.36 7.09-17.65z"
      />
      <path
        fill="#FBBC05"
        d="M10.53 28.59c-.48-1.45-.76-2.99-.76-4.59s.27-3.14.76-4.59l-7.98-6.19C.92 16.46 0 20.12 0 24c0 3.88.92 7.54 2.56 10.78l7.97-6.19z"
      />
      <path
        fill="#34A853"
        d="M24 48c6.48 0 11.93-2.13 15.89-5.81l-7.73-6c-2.15 1.45-4.92 2.3-8.16 2.3-6.26 0-11.57-4.22-13.47-9.91l-7.98 6.19C6.51 42.62 14.62 48 24 48z"
      />
      <path fill="none" d="M0 0h48v48H0z" />
    </svg>
  </span>
  {#if busy}
    <span class="spin" aria-hidden="true"></span>
  {:else}
    <span class="txt">{t('g.continue')}</span>
  {/if}
</button>

<style>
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
