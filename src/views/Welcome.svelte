<script lang="ts">
  // First start: "What will you use Vizels for?" — picks the pages and the
  // resting face. Everything can be changed later in Settings.
  import { store, t } from '../lib/state.svelte';
  import type { IconName } from '../lib/icons';
  import Icon from '../ui/Icon.svelte';

  type Use = 'agenda' | 'music' | 'focus' | 'speed';
  const OPTIONS: { id: Use; icon: IconName; label: 'wel.agenda' | 'wel.music' | 'wel.focus' | 'wel.speed' }[] = [
    { id: 'agenda', icon: 'bell', label: 'wel.agenda' },
    { id: 'music', icon: 'music', label: 'wel.music' },
    { id: 'focus', icon: 'timer', label: 'wel.focus' },
    { id: 'speed', icon: 'bolt', label: 'wel.speed' },
  ];

  let pick = $state<Record<Use, boolean>>({ agenda: true, music: true, focus: true, speed: false });
  let busy = $state(false);

  async function start() {
    if (busy) return;
    busy = true;
    await store.finishWelcome({ ...pick });
    busy = false;
  }
</script>

<div class="wel">
  <div class="head">
    <span class="logo" aria-hidden="true">
      <svg width="22" height="22" viewBox="0 0 120 120">
        <defs>
          <linearGradient id="wel-v" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0" stop-color="#2DD4BF" />
            <stop offset="1" stop-color="#8B5CF6" />
          </linearGradient>
        </defs>
        <path d="M31 36 L60 90 L89 36" fill="none" stroke="url(#wel-v)" stroke-width="17" stroke-linecap="round" stroke-linejoin="round" />
      </svg>
    </span>
    <div>
      <div class="t-title">{t('wel.title')}</div>
      <div class="t-small">{t('wel.sub')}</div>
    </div>
  </div>

  <div class="grid">
    {#each OPTIONS as o (o.id)}
      <button
        type="button"
        class="opt"
        class:on={pick[o.id]}
        aria-pressed={pick[o.id]}
        onclick={() => (pick[o.id] = !pick[o.id])}
      >
        <span class="oi"><Icon name={o.icon} size={14} stroke={2.2} /></span>
        <span class="ol">{t(o.label)}</span>
        <span class="ck"><Icon name="check" size={11} stroke={3} /></span>
      </button>
    {/each}
  </div>

  <div class="foot">
    <span class="t-small tag-line">{t('app.tagline')}</span>
    <button type="button" class="btn big go" disabled={busy} onclick={start}>{t('wel.start')}</button>
  </div>
</div>

<style>
  .wel {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 16px 16px 14px;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .logo {
    display: grid;
    place-items: center;
    flex: none;
    width: 38px;
    height: 38px;
    border-radius: 11px;
    background: #111114;
    box-shadow: inset 0 0 0 1px #26262c;
  }
  .grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
  }
  .opt {
    display: flex;
    align-items: center;
    gap: 9px;
    height: 40px;
    padding: 0 10px 0 8px;
    border-radius: 12px;
    background: #0e0e11;
    box-shadow: inset 0 0 0 1px #22222a;
    text-align: left;
    color: var(--txt2);
    transition:
      background 0.16s,
      box-shadow 0.16s,
      color 0.16s;
  }
  .opt.on {
    background: var(--teal-fill);
    box-shadow: inset 0 0 0 1px #1e4a44;
    color: var(--txt);
  }
  .oi {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    border-radius: 8px;
    background: #18181c;
    color: var(--txt2);
  }
  .opt.on .oi {
    background: #0d3b36;
    color: var(--teal);
  }
  .ol {
    flex: 1;
    font: 600 12.5px/1.2 var(--font);
  }
  .ck {
    display: grid;
    place-items: center;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    color: transparent;
    box-shadow: inset 0 0 0 1.5px #3f3f46;
  }
  .opt.on .ck {
    background: var(--teal);
    color: #042f2a;
    box-shadow: none;
  }
  .foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }
  .tag-line {
    color: var(--dim);
    font-size: 11.5px;
  }
  .go {
    background: var(--green-hi);
    box-shadow: none;
    min-width: 96px;
  }
  .go:hover {
    background: var(--green);
  }
</style>
