<script lang="ts">
  // Day picker of the Agenda: a 7-day strip that grows into a month grid.
  // Pure presentation: the page owns the selection and the data.
  import { store, t } from '../../lib/state.svelte';
  import { weekdayShort } from '../../lib/i18n';
  import { dayKey, sameMonth } from '../../lib/agenda';
  import type { CalEvent } from '../../lib/types';

  interface Props {
    /** 7 days (strip) or 42 days (month grid), local midnights. */
    days: number[];
    month: boolean;
    sel: number;
    today: number;
    /** Month shown (grid dims days outside it). */
    anchor: number;
    index: Map<string, CalEvent[]>;
    onpick: (day: number) => void;
  }

  let { days, month, sel, today, anchor, index, onpick }: Props = $props();

  interface Cell {
    ms: number;
    num: number;
    dow: string;
    sel: boolean;
    today: boolean;
    off: boolean;
    holiday: boolean;
    dots: string[];
    label: string;
  }

  const cells = $derived.by((): Cell[] =>
    days.map((ms) => {
      const d = new Date(ms);
      const list = index.get(dayKey(ms)) ?? [];
      const real = list.filter((e) => !e.holiday);
      return {
        ms,
        num: d.getDate(),
        dow: weekdayShort(store.lang, d.getDay()),
        sel: ms === sel,
        today: ms === today,
        off: month && !sameMonth(ms, anchor),
        holiday: list.some((e) => e.holiday),
        dots: real.slice(0, 3).map((e) => e.color ?? 'var(--blue-rim)'),
        label: `${weekdayShort(store.lang, d.getDay())} ${d.getDate()}` + (real.length ? `, ${t('cal.eventsN', { n: real.length })}` : ''),
      };
    }),
  );
</script>

{#if month}
  <div class="dows" aria-hidden="true">
    {#each cells.slice(0, 7) as c (c.ms)}<span class="tag">{c.dow}</span>{/each}
  </div>
{/if}
<div class="picker" class:month role="group">
  {#each cells as c (c.ms)}
    <button
      type="button"
      class="cell"
      class:sel={c.sel}
      class:today={c.today}
      class:off={c.off}
      class:holiday={c.holiday}
      aria-label={c.label}
      aria-pressed={c.sel}
      onclick={() => onpick(c.ms)}
    >
      {#if !month}<span class="dow tag">{c.dow}</span>{/if}
      <span class="num">{c.num}</span>
      <span class="dots" aria-hidden="true">
        {#each c.dots as col, i (i)}<i style:background={col}></i>{/each}
      </span>
    </button>
  {/each}
</div>

<style>
  .picker {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: 5px;
  }
  .picker.month {
    gap: 2px 3px;
  }
  .dows {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: 3px;
    margin-bottom: -6px;
    text-align: center;
  }
  .cell {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 2px;
    height: 56px;
    border-radius: 14px;
    background: var(--surface);
    color: var(--txt);
    transition:
      background 0.16s,
      transform 0.16s cubic-bezier(0.3, 0.7, 0.4, 1.4);
  }
  .month .cell {
    height: 29px;
    border-radius: 10px;
    background: none;
  }
  .cell:hover {
    background: var(--surface-hi);
  }
  .cell:active {
    transform: scale(0.95);
  }
  .dow {
    font-size: 9.5px;
  }
  .num {
    font: 700 16px/1 var(--font);
  }
  .month .num {
    font: 600 12.5px/1 var(--font);
  }
  .dots {
    display: flex;
    gap: 3px;
    height: 4px;
  }
  .month .dots {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 3px;
    justify-content: center;
    gap: 2px;
  }
  .dots i {
    width: 4px;
    height: 4px;
    border-radius: 50%;
  }
  .month .dots i {
    width: 3px;
    height: 3px;
  }
  .holiday .num {
    color: var(--holiday);
  }
  .off {
    opacity: 0.38;
  }
  .today {
    box-shadow: inset 0 0 0 1.5px var(--teal);
  }
  /* Selected day: blue. `.cell.sel` out-ranks `.month .cell` (which clears the background). */
  .cell.sel {
    background: linear-gradient(135deg, #38bdf8, #0ea5e9);
    color: var(--on-grad);
    box-shadow: none;
  }
  .cell.sel:hover {
    filter: brightness(1.08);
  }
  .sel .num,
  .sel .dow {
    color: var(--on-grad);
  }
  /* The picked day keeps each event's colour: a white ring lifts the dots off the blue. */
  .sel .dots {
    gap: 5px;
  }
  .sel .dots i {
    box-shadow: 0 0 0 1.5px #fff;
  }
  .month .sel .dots {
    gap: 4px;
  }
  .month .sel .dots i {
    box-shadow: 0 0 0 1px #fff;
  }
</style>
