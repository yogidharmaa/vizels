<script lang="ts">
  // Kecepatan: live download / upload cards, session & today totals, report.
  import { store, t } from '../lib/state.svelte';
  import { fmtTotal } from '../lib/format';
  import IconButton from '../ui/IconButton.svelte';
  import SpeedCards from '../modules/speed/SpeedExpanded.svelte';

  const sessionTotal = $derived(store.tick.sessionRecv + store.tick.sessionSent);
  const todayTotal = $derived(store.tick.todayRecv + store.tick.todaySent);
</script>

<div class="page">
  <header class="ph">
    <span class="pt">{t('speed.title')}</span>
    <span class="acts">
      <IconButton icon="chart" title={t('speed.report')} size={26} onclick={() => store.openFull()} />
      <IconButton icon="reset" title={t('speed.reset')} size={26} onclick={() => store.askResetSession()} />
    </span>
  </header>
  <div class="cards"><SpeedCards /></div>
  <div class="stats">
    <div class="stat">
      <span class="tag">{t('speed.session')}</span>
      <span class="v num">{fmtTotal(sessionTotal)}</span>
    </div>
    <div class="stat">
      <span class="tag">{t('speed.today')}</span>
      <span class="v num dim">{fmtTotal(todayTotal)}</span>
    </div>
  </div>
</div>

<style>
  .acts {
    display: flex;
    gap: 6px;
  }
  .cards {
    height: 112px;
  }
  .stats {
    display: flex;
    gap: 24px;
    padding: 0 4px 2px;
  }
  .stat {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }
  .v {
    font: 600 13px/1 var(--font);
    color: var(--txt);
  }
  .v.dim {
    color: var(--txt2);
  }
</style>
