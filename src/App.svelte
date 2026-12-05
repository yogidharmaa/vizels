<script lang="ts">
  import { onMount } from 'svelte';
  import { store } from './lib/state.svelte';
  import Notch from './shell/Notch.svelte';

  onMount(() => {
    void store.boot();
    const noMenu = (e: MouseEvent) => e.preventDefault();
    document.addEventListener('contextmenu', noMenu);
    return () => document.removeEventListener('contextmenu', noMenu);
  });

  $effect(() => {
    document.documentElement.lang = store.lang;
  });

  $effect(() => {
    document.documentElement.classList.toggle('calm', store.settings.reduceMotion);
  });

  // Browser shortcuts make no sense inside a widget (reload, print, find…).
  const BLOCKED = new Set(['F3', 'F5', 'F7', 'F12']);

  const typing = (t: EventTarget | null) =>
    t instanceof HTMLElement && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.isContentEditable);

  function onKey(e: KeyboardEvent) {
    if (e.defaultPrevented) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      store.back();
      return;
    }
    if (store.view === 'confirm' && e.key === 'Enter') {
      e.preventDefault();
      store.confirmChoose('primary');
      return;
    }
    if (store.view === 'expanded' && !typing(e.target) && (e.key === 'ArrowLeft' || e.key === 'ArrowRight')) {
      e.preventDefault();
      store.stepPage(e.key === 'ArrowLeft' ? -1 : 1);
      return;
    }
    if (import.meta.env.PROD) {
      const k = e.key.toLowerCase();
      if (BLOCKED.has(e.key) || (e.ctrlKey && ['r', 'p', 'f', 'g', 'u', 'j', 's'].includes(k))) {
        e.preventDefault();
      }
    }
  }
</script>

<svelte:window onkeydown={onKey} onblur={() => store.onBlur()} />

<Notch />
