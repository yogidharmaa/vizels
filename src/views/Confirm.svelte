<script lang="ts">
  // Yes / no question inside the notch. `keys`: minimal keycap style
  // ("Lanjut mengisi [Esc]" / "Buang [Enter ↵]") for discarding a reminder.
  import { store } from '../lib/state.svelte';
  import Icon from '../ui/Icon.svelte';
  import Keycap from '../ui/Keycap.svelte';

  const c = $derived(store.confirmData);
</script>

{#if c}
  <div class="confirm">
    <span class="disc" style:--halo="#3b2e08" style:--core={c.keys ? '#2a2208' : '#eab308'} style:--glyph={c.keys ? 'var(--yel)' : '#fff'}>
      <Icon name="warn" size={17} stroke={2.6} />
    </span>
    <div class="t-title ttl">{c.title}</div>
    {#if c.msg}<div class="t-body msg">{c.msg}</div>{/if}
    <div class="row">
      <button type="button" class="btn big" class:tall={c.keys} onclick={() => store.confirmChoose('secondary')}>
        {c.secondary}{#if c.keys}<Keycap label="Esc" flat />{/if}
      </button>
      <button
        type="button"
        class="btn big"
        class:tall={c.keys}
        class:danger={c.danger}
        class:primary={!c.danger}
        onclick={() => store.confirmChoose('primary')}
      >
        {c.primary}{#if c.keys}<Keycap label="Enter ↵" flat tone="light" />{/if}
      </button>
    </div>
  </div>
{/if}

<style>
  .confirm {
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 16px 18px 16px;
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
