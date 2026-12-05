<script lang="ts">
  // A date chip that opens a month grid (no presets). `value` is a local midnight, or null
  // for "no date" when `optional`.
  import { store, t } from '../../lib/state.svelte';
  import { startOfDay } from '../../lib/format';
  import { fmtDayLabel, monthLong } from '../../lib/i18n';
  import { addMonths, monthGrid } from '../../lib/agenda';
  import Icon from '../../ui/Icon.svelte';
  import DayPicker from './DayPicker.svelte';

  interface Props {
    value: number | null;
    optional?: boolean;
    onchange: (v: number | null) => void;
  }

  let { value, optional = false, onchange }: Props = $props();

  const today = $derived(startOfDay(store.now));
  let open = $state(false);
  let anchor = $state(startOfDay(Date.now()));
  const days = $derived(monthGrid(anchor));
  const none = new Map();

  function toggle() {
    if (!open) anchor = value ?? today;
    open = !open;
  }
  function pick(d: number) {
    onchange(d);
    open = false;
  }
  const a = $derived(new Date(anchor));
</script>

<div class="df">
  <span class="chips">
    <button type="button" class="chip" class:on={open} onclick={toggle}>
      <Icon name="calendar" size={13} stroke={2.2} />
      {value == null ? t('cmp.noDate') : fmtDayLabel(store.lang, value, store.now)}
    </button>
    {#if optional && value != null}
      <button type="button" class="x" title={t('cmp.noDate')} aria-label={t('cmp.noDate')} onclick={() => onchange(null)}>
        <Icon name="close" size={10} stroke={2.8} />
      </button>
    {/if}
  </span>
  {#if open}
    <div class="grid">
      <div class="nav">
        <button type="button" class="arrow flip" aria-label={t('cal.navPrev')} onclick={() => (anchor = addMonths(anchor, -1))}>
          <Icon name="chevron" size={12} stroke={2.6} />
        </button>
        <span class="lbl">{monthLong(store.lang, a.getMonth())} {a.getFullYear()}</span>
        <button type="button" class="arrow" aria-label={t('cal.navNext')} onclick={() => (anchor = addMonths(anchor, 1))}>
          <Icon name="chevron" size={12} stroke={2.6} />
        </button>
      </div>
      <DayPicker {days} month={true} sel={value ?? -1} {today} {anchor} index={none} onpick={pick} />
    </div>
  {/if}
</div>

<style>
  .df {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .chips {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 30px;
    padding: 0 11px;
    border-radius: 15px;
    background: var(--surface);
    box-shadow: inset 0 0 0 1px #26262d;
    font: 600 12px/1 var(--font);
    color: var(--txt);
  }
  .chip :global(svg) {
    color: var(--blue-rim);
  }
  .chip.on {
    box-shadow: inset 0 0 0 1.5px var(--blue-rim);
  }
  .x {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    color: var(--dim);
  }
  .x:hover {
    background: var(--surface-hi);
    color: var(--txt);
  }
  .grid {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 8px;
    border-radius: 14px;
    background: #09090b;
    box-shadow: inset 0 0 0 1px #1d1d22;
  }
  .nav {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .lbl {
    font: 700 12px/1 var(--font);
    color: var(--txt);
  }
  .arrow {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 50%;
    color: var(--txt2);
  }
  .arrow:hover {
    background: var(--btn-hi);
    color: var(--txt);
  }
  .flip {
    transform: scaleX(-1);
  }
</style>
