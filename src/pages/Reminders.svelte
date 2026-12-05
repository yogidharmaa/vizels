<script lang="ts">
  // Pengingat: every active reminder (scrolls past ~5), green "+ Tambah".
  import { flip } from 'svelte/animate';
  import { fade } from 'svelte/transition';
  import { store, t } from '../lib/state.svelte';
  import { dayDiff } from '../lib/format';
  import { fmtDate, fmtDayLabel } from '../lib/i18n';
  import type { Reminder } from '../lib/types';
  import Icon from '../ui/Icon.svelte';
  import ReminderRow from '../modules/reminders/ReminderRow.svelte';

  // One section per day (overdue days share "Terlambat"): easier to scan than one long list.
  const groups = $derived.by(() => {
    const now = store.now;
    const map = new Map<number, { at: number; items: Reminder[] }>();
    for (const r of store.reminders) {
      const at = r.snoozedUntil ?? r.dueAt;
      const key = Math.max(-1, dayDiff(at, now));
      const g = map.get(key);
      if (g) g.items.push(r);
      else map.set(key, { at, items: [r] });
    }
    return [...map.entries()]
      .sort((a, b) => a[0] - b[0])
      .map(([key, g]) => ({
        key,
        label: key < 0 ? t('rem.late') : fmtDayLabel(store.lang, g.at, now),
        sub: key >= 0 && key <= 1 ? fmtDate(store.lang, g.at) : '',
        items: g.items,
      }));
  });
</script>

<div class="page">
  <header class="ph">
    <span class="pt">{t('page.reminders')} <span class="cnt">{t('rem.active', { n: store.reminders.length })}</span></span>
    {#if store.reminders.length}
      <!-- One add button only: the empty state has its own, bigger one. -->
      <button
        type="button"
        class="add"
        title={t('rem.addTip', { key: store.quickKey })}
        onclick={() => store.openForm()}
      >
        <Icon name="plus" size={13} stroke={2.8} />{t('rem.addBtn')}
      </button>
    {/if}
  </header>

  {#if store.reminders.length}
    <div class="scroll list">
      {#each groups as g (g.key)}
        <div class="sec" class:late={g.key < 0}>
          <span class="tag">{g.label}</span>
          {#if g.sub}<span class="subtag">{g.sub}</span>{/if}
          <span class="cnt2">{g.items.length}</span>
        </div>
        {#each g.items as r (r.id)}
          <div animate:flip={{ duration: 260 }} in:fade={{ duration: 180 }} out:fade={{ duration: 140 }}>
            <ReminderRow {r} />
          </div>
        {/each}
      {/each}
    </div>
  {:else}
    <div class="empty-box">
      <span class="empty-ic"><Icon name="bell" size={17} /></span>
      <div class="t-body-b">{t('rem.empty')}</div>
      <div class="t-small hint">{t('rem.emptyHint', { key: store.quickKey })}</div>
      <div class="t-small hint">{t('rem.dropHint')}</div>
      <button type="button" class="add big" onclick={() => store.openForm()}>
        <Icon name="plus" size={14} stroke={2.8} />{t('rem.addBtn')}
      </button>
    </div>
  {/if}
</div>

<style>
  .cnt {
    margin-left: 6px;
    font: 400 12px/1 var(--font);
    color: var(--muted);
  }
  .add {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 30px;
    padding: 0 14px 0 11px;
    border-radius: 15px;
    background: var(--green-hi);
    color: #fff;
    font: 600 12.5px/1 var(--font);
    transition:
      background 0.16s,
      transform 0.16s cubic-bezier(0.3, 0.7, 0.4, 1.4);
  }
  .add:hover {
    background: var(--green);
  }
  .add:active {
    transform: scale(0.96);
  }
  .add.big {
    height: 34px;
    margin-top: 6px;
    padding: 0 18px 0 14px;
    border-radius: 17px;
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 4px;
    flex: 0 1 auto;
    min-height: 0;
    padding-right: 2px;
  }
  .sec {
    display: flex;
    align-items: baseline;
    gap: 8px;
    padding: 10px 4px 3px;
  }
  .sec:first-child {
    padding-top: 2px;
  }
  .sec.late .tag {
    color: var(--yel);
  }
  .subtag {
    font: 400 11px/1 var(--font);
    color: var(--dim);
  }
  .cnt2 {
    margin-left: auto;
    font: 600 10.5px/1 var(--font);
    color: var(--dim);
  }
  .empty-box {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 5px;
    padding: 10px 0 6px;
    text-align: center;
  }
  .hint {
    color: var(--dim);
  }
</style>
