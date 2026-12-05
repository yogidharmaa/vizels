<script lang="ts">
  // Short confirmation in the notch. Resting the cursor on it opens its page (J2).
  import { store } from '../lib/state.svelte';
  import { inkOn } from '../lib/evcolor';
  import Icon from '../ui/Icon.svelte';

  const d = $derived(store.toastData);
  const colors = $derived(
    d.color
      ? { halo: `color-mix(in srgb, ${d.color} 28%, #000)`, core: d.color }
      : d.kind === 'success'
        ? { halo: '#0f2e2b', core: '#0d9488' }
        : d.kind === 'info'
          ? { halo: '#0c2533', core: '#0284c7' }
          : { halo: '#3b2e08', core: '#eab308' },
  );
</script>

<div class="toast">
  <span class="disc" style:--halo={colors.halo} style:--core={colors.core} style:--glyph={d.color ? inkOn(d.color) : undefined}>
    {#if d.kind === 'success'}
      <span class="draw"><Icon name="check" size={15} stroke={2.6} /></span>
    {:else if d.kind === 'info'}
      <Icon name="eye" size={14} stroke={2.2} />
    {:else}
      <Icon name="warn" size={15} stroke={2.6} />
    {/if}
  </span>
  <div class="txt">
    <div class="t-body-b ellipsis">{d.title}</div>
    {#if d.sub}<div class="t-small ellipsis">{d.sub}</div>{/if}
  </div>
  {#if d.page}<span class="go"><Icon name="chevron" size={12} stroke={2.4} /></span>{/if}
</div>

<style>
  .toast {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    gap: 11px;
    padding: 0 16px 0 9px;
  }
  .toast .disc {
    width: 34px;
    height: 34px;
  }
  .txt {
    min-width: 0;
    flex: 1;
  }
  .go {
    flex: none;
    color: var(--dim);
  }
  .draw :global(path) {
    stroke-dasharray: 22;
    stroke-dashoffset: 22;
    animation: draw 0.45s 0.12s var(--ease-out) forwards;
  }
  @keyframes draw {
    to {
      stroke-dashoffset: 0;
    }
  }
</style>
