<script lang="ts">
  // Date picker: just the month (Monday first, weekend in red, past days
  // dimmed, today ringed, chosen day filled teal). Picking a day applies it
  // and closes the picker; no extra buttons.
  import { store, t } from '../../lib/state.svelte';
  import { monthLong, weekdayShort } from '../../lib/i18n';
  import { startOfDay } from '../../lib/format';
  import Icon from '../../ui/Icon.svelte';

  const due = $derived(store.formDue());
  let year = $state(new Date(store.formDue()).getFullYear());
  let month = $state(new Date(store.formDue()).getMonth());

  const today0 = $derived(startOfDay(store.now));
  const heads = $derived([1, 2, 3, 4, 5, 6, 0].map((d) => ({ d, label: weekdayShort(store.lang, d) })));

  const cells = $derived.by(() => {
    const first = new Date(year, month, 1);
    const lead = (first.getDay() + 6) % 7; // Monday first
    const daysIn = new Date(year, month + 1, 0).getDate();
    const total = Math.ceil((lead + daysIn) / 7) * 7;
    const out: { ms: number; n: number; out: boolean; past: boolean; today: boolean; sel: boolean; weekend: boolean }[] = [];
    for (let i = 0; i < total; i++) {
      const d = new Date(year, month, 1 - lead + i);
      const ms = d.getTime();
      out.push({
        ms,
        n: d.getDate(),
        out: d.getMonth() !== month,
        past: ms < today0,
        today: ms === today0,
        sel: startOfDay(due) === ms,
        weekend: d.getDay() === 0 || d.getDay() === 6,
      });
    }
    return out;
  });

  function setDay(ms: number) {
    const d = new Date(ms);
    const cur = new Date(store.formDue());
    d.setHours(cur.getHours(), cur.getMinutes(), cur.getSeconds(), 0);
    store.formSetDue(d.getTime());
    store.rf.pop = null;
  }

  function shift(m: number) {
    const d = new Date(year, month + m, 1);
    year = d.getFullYear();
    month = d.getMonth();
  }
</script>

<div class="pop">
  <div class="mh">
    <button type="button" class="mb" aria-label={t('date.prevMonth')} onclick={() => shift(-1)}><Icon name="back" size={13} stroke={2.4} /></button>
    <span class="mt">{monthLong(store.lang, month)} {year}</span>
    <button type="button" class="mb" aria-label={t('date.nextMonth')} onclick={() => shift(1)}><Icon name="chevron" size={13} stroke={2.4} /></button>
  </div>
  <div class="grid">
    {#each heads as h (h.d)}
      <span class="wd" class:we={h.d === 0 || h.d === 6}>{h.label}</span>
    {/each}
    {#each cells as c (c.ms)}
      <button
        type="button"
        class="day num"
        class:out={c.out}
        class:past={c.past}
        class:today={c.today}
        class:sel={c.sel}
        class:we={c.weekend}
        disabled={c.past}
        onclick={() => setDay(c.ms)}>{c.n}</button
      >
    {/each}
  </div>
</div>

<style>
  .pop {
    display: flex;
    flex-direction: column;
    gap: 6px;
    width: 300px;
    padding: 12px;
    border-radius: 18px;
    background: #0c0c0f;
    box-shadow: inset 0 0 0 1px #2a2a31;
  }
  .mh {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .mb {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    border-radius: 50%;
    color: var(--txt2);
  }
  .mb:hover {
    background: #18181c;
  }
  .mt {
    font: 600 13px/1 var(--font);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: 2px;
    text-align: center;
  }
  .wd {
    height: 20px;
    line-height: 20px;
    font: 600 10.5px/20px var(--font);
    color: var(--muted);
  }
  .wd.we {
    color: var(--red-soft);
  }
  .day {
    height: 26px;
    border-radius: 9px;
    font: 400 12.5px/1 var(--font);
    color: #e4e4e7;
  }
  .day:hover:not(:disabled):not(.sel) {
    background: #18181c;
  }
  .day.we {
    color: #fca5a5;
  }
  .day.out {
    color: #3f3f46;
  }
  .day.past {
    color: #52525b;
    cursor: default;
  }
  .day.today {
    box-shadow: inset 0 0 0 1.5px #3f3f46;
    font-weight: 700;
  }
  .day.sel {
    background: var(--teal);
    color: #042f2a;
    font-weight: 700;
  }
</style>
