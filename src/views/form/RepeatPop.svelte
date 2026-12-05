<script lang="ts">
  // Repeat menu: once / every day / weekdays / every week, each with when it rings.
  import { store, t } from '../../lib/state.svelte';
  import { fmtClock } from '../../lib/format';
  import { fmtDate, weekdayLong } from '../../lib/i18n';
  import type { Repeat } from '../../lib/types';
  import Icon from '../../ui/Icon.svelte';

  const due = $derived(store.formDue());
  const cur = $derived(store.formRepeat());
  const time = $derived(fmtClock(due));
  const options = $derived<{ id: Repeat; title: string; sub: string }[]>([
    { id: 'none', title: t('repm.none'), sub: t('repm.noneSub', { date: fmtDate(store.lang, due), time }) },
    { id: 'daily', title: t('repm.daily'), sub: t('repm.dailySub', { time }) },
    { id: 'weekdays', title: t('repm.weekdays'), sub: t('repm.weekdaysSub', { time }) },
    {
      id: 'weekly',
      title: t('repm.weekly'),
      sub: t('repm.weeklySub', { day: weekdayLong(store.lang, new Date(due).getDay()), time }),
    },
  ]);

  function choose(r: Repeat) {
    store.formSetRepeat(r);
    store.rf.pop = null;
  }
</script>

<div class="pop" role="listbox">
  {#each options as o (o.id)}
    <button type="button" class="op" class:on={cur === o.id} role="option" aria-selected={cur === o.id} onclick={() => choose(o.id)}>
      <span class="tx"><span class="ti">{o.title}</span><span class="su">{o.sub}</span></span>
      <span class="ck"><Icon name="check" size={11} stroke={3} /></span>
    </button>
  {/each}
</div>

<style>
  .pop {
    display: flex;
    flex-direction: column;
    gap: 2px;
    width: 264px;
    padding: 5px;
    border-radius: 16px;
    background: #0c0c0f;
    box-shadow: inset 0 0 0 1px #2a2a31;
  }
  .op {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    border-radius: 11px;
    text-align: left;
  }
  .op:hover {
    background: #141418;
  }
  .op.on {
    background: #1a1530;
  }
  .tx {
    display: flex;
    flex-direction: column;
    gap: 2px;
    flex: 1;
  }
  .ti {
    font: 600 12.5px/1.2 var(--font);
    color: var(--txt);
  }
  .su {
    font: 400 11px/1.2 var(--font);
    color: var(--muted);
  }
  .ck {
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    border-radius: 50%;
    color: transparent;
  }
  .op.on .ck {
    background: #a78bfa;
    color: #1a1530;
  }
</style>
