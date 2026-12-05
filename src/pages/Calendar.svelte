<script lang="ts">
  // Agenda: the next 7 days grouped per day (Join for meetings), then tasks due.
  import { store, t } from '../lib/state.svelte';
  import { dayDiff, fmtClock } from '../lib/format';
  import { fmtDayLabel } from '../lib/i18n';
  import type { CalEvent } from '../lib/types';
  import Icon from '../ui/Icon.svelte';
  import IconButton from '../ui/IconButton.svelte';
  import Connect from '../modules/calendar/Connect.svelte';
  import EventRow from '../modules/calendar/EventRow.svelte';
  import TaskRow from '../modules/calendar/TaskRow.svelte';

  const startOfToday = $derived(new Date(new Date(store.now).setHours(0, 0, 0, 0)).getTime());

  const upcoming = $derived(
    store.settings.calendarEnabled
      ? store.gdata.events
          .filter((e) => e.end > store.now || (store.settings.showPastEvents && e.start >= startOfToday))
          .sort((a, b) => a.start - b.start)
      : [],
  );
  // Ongoing events count for today; everything else by its start day.
  const days = $derived.by(() => {
    const groups: { key: number; label: string; events: CalEvent[] }[] = [];
    for (const e of upcoming) {
      const at = e.end > store.now ? Math.max(e.start, store.now) : e.start;
      const key = dayDiff(at, store.now);
      let g = groups.find((x) => x.key === key);
      if (!g) {
        g = { key, label: fmtDayLabel(store.lang, at, store.now), events: [] };
        groups.push(g);
      }
      g.events.push(e);
    }
    return groups;
  });
  const tasks = $derived(store.settings.tasksEnabled ? store.gdata.tasks : []);
</script>

<div class="page">
  <header class="ph">
    <span class="pt">
      {t('cal.title')}
      {#if store.google.connected}
        <span class="sub num">
          {store.google.lastSync ? t('cal.synced', { t: fmtClock(store.google.lastSync) }) : t('cal.never')}
        </span>
      {/if}
    </span>
    {#if store.google.connected}
      <span class="acts">
        <!-- Open the full apps in the browser (agenda items open their own event). -->
        <button
          type="button"
          class="app"
          title={t('cal.openCalendar')}
          onclick={() => store.openUrl('https://calendar.google.com/calendar/')}
        >
          <Icon name="calendar" size={12} stroke={2.2} />{t('cal.appCalendar')}<Icon name="ext" size={10} stroke={2.4} />
        </button>
        {#if store.settings.tasksEnabled}
          <button type="button" class="app" title={t('cal.openTasks')} onclick={() => store.openUrl('https://tasks.google.com/')}>
            <Icon name="task" size={12} stroke={2.2} />{t('cal.appTasks')}<Icon name="ext" size={10} stroke={2.4} />
          </button>
        {/if}
        <IconButton icon="sync" title={t('cal.sync')} size={26} spin={store.syncing} onclick={() => store.syncGoogle()} />
      </span>
    {/if}
  </header>

  {#if !store.google.connected}
    <Connect />
  {:else}
    <div class="scroll list">
      {#if store.settings.calendarEnabled}
        {#each days as d (d.key)}
          <div class="sec tag">{d.label}</div>
          {#each d.events as ev (ev.id)}
            <EventRow {ev} />
          {/each}
        {:else}
          <div class="sec tag">{t('cal.today')}</div>
          <div class="none t-small">{t('cal.noEvents')}</div>
        {/each}
      {/if}
      {#if store.settings.tasksEnabled}
        <div class="sec tag">{t('cal.tasks')}</div>
        {#each tasks as task (task.id)}
          <TaskRow {task} />
        {:else}
          <div class="none t-small">{t('cal.noTasks')}</div>
        {/each}
      {/if}
    </div>
  {/if}
</div>

<style>
  .sub {
    margin-left: 6px;
    font: 400 11.5px/1 var(--font);
    color: var(--muted);
  }
  .list {
    flex: 0 1 auto;
    min-height: 0;
    padding-right: 2px;
  }
  .sec {
    padding: 10px 6px 5px;
  }
  .sec:first-child {
    padding-top: 2px;
  }
  .none {
    padding: 2px 6px 6px;
    color: var(--dim);
  }
  .acts {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .app {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 26px;
    padding: 0 10px;
    border-radius: 13px;
    background: #0e1f33;
    box-shadow: inset 0 0 0 1px #1e3a5f;
    color: #8ab4f8;
    font: 600 11.5px/1 var(--font);
  }
  .app:hover {
    background: #13294a;
    color: #aecbfa;
  }
</style>
