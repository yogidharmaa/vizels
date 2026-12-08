<script module lang="ts">
  // Events read on demand (other weeks / months). They live at module level so
  // leaving and reopening the page costs no request until they go stale.
  import type { CalEvent } from '../lib/types';

  const TTL_MS = 5 * 60_000;
  const MAX_ENTRIES = 8;
  const cache = new Map<string, { at: number; events: CalEvent[] }>();
  let cacheTag = '';

  // Where the user was. A toast (after saving) or a fold-away unmounts the page; coming back
  // within a minute lands on the same day / tab instead of resetting to today.
  const MEMO_MS = 60_000;
  const memo = { at: 0, sel: 0, anchor: 0, expanded: false, tab: 'events' as 'events' | 'tasks' };
  const memoOf = <T,>(key: 'sel' | 'anchor' | 'expanded' | 'tab', fallback: T): T =>
    Date.now() - memo.at < MEMO_MS && memo.sel ? (memo[key] as unknown as T) : fallback;

  const flatten = (): CalEvent[] => [...cache.values()].flatMap((c) => c.events);
</script>

<script lang="ts">
  // Agenda: a 7-day strip that grows into a month grid, the selected day's
  // events (Up next card, holidays, Join), then the tasks due that day.
  import { untrack } from 'svelte';
  import { api } from '../lib/ipc';
  import { store, t } from '../lib/state.svelte';
  import { fmtClock, startOfDay } from '../lib/format';
  import { fmtDayLabel, monthLong, monthShort } from '../lib/i18n';
  import {
    addDays,
    addMonths,
    dayKey,
    eventEnd,
    indexByDay,
    inSyncWindow,
    mergeEvents,
    monthGrid,
    nextEvent,
    rangeOf,
    sameMonth,
    weekDays,
    weekStart,
  } from '../lib/agenda';
  import Icon from '../ui/Icon.svelte';
  import IconButton from '../ui/IconButton.svelte';
  import Connect from '../modules/calendar/Connect.svelte';
  import EventRow from '../modules/calendar/EventRow.svelte';
  import TaskRow from '../modules/calendar/TaskRow.svelte';
  import DayPicker from '../modules/calendar/DayPicker.svelte';
  import NextCard from '../modules/calendar/NextCard.svelte';
  import Composer, { composeResume } from '../modules/calendar/Composer.svelte';
  import GTasks from '../ui/GTasks.svelte';
  import GCal from '../ui/GCal.svelte';
  import type { TaskItem } from '../lib/types';

  /** Rows shown per day before "+N more". */
  const CAP = 4;

  const today = $derived(startOfDay(store.now));
  let expanded = $state(untrack(() => memoOf('expanded', false)));
  let anchor = $state(untrack(() => memoOf('anchor', startOfDay(store.now))));
  let sel = $state(untrack(() => memoOf('sel', startOfDay(store.now))));
  let showAll = $state(false);
  let extra = $state.raw<CalEvent[]>([]);
  let loading = $state(false);
  let nonce = $state(0);

  const hasAgenda = $derived(store.google.connected || store.hasIcal);
  const calOn = $derived(store.settings.calendarEnabled);
  const days = $derived(expanded ? monthGrid(anchor) : weekDays(anchor));
  const range = $derived(rangeOf(days));
  const index = $derived(indexByDay(calOn ? mergeEvents(store.allEvents, extra) : []));

  // ---------------------------------------------------------- data on demand

  $effect(() => {
    const [from, to] = range;
    void nonce;
    const tag = `${store.settings.calendarIds.join(',')}|${store.settings.showHolidays}|${store.settings.calendarEnabled}`;
    if (tag !== cacheTag) {
      cacheTag = tag;
      cache.clear();
      extra = [];
    }
    if (!store.google.connected || !store.settings.calendarEnabled) return;
    // Inside the minute-by-minute sync window there is nothing more to ask.
    if (inSyncWindow(from, to, untrack(() => store.now))) {
      loading = false;
      return;
    }
    const key = `${from}-${to}`;
    const hit = cache.get(key);
    if (hit && Date.now() - hit.at < TTL_MS) {
      extra = flatten();
      loading = false;
      return;
    }
    let stale = false;
    loading = true;
    api
      .googleEventsRange(from, to)
      .then((list) => {
        cache.delete(key);
        cache.set(key, { at: Date.now(), events: list });
        while (cache.size > MAX_ENTRIES) cache.delete(cache.keys().next().value as string);
        if (!stale) extra = flatten();
      })
      .catch(() => {})
      .finally(() => {
        if (!stale) loading = false;
      });
    return () => {
      stale = true;
    };
  });

  function refresh() {
    cache.clear();
    extra = [];
    nonce++;
    store.syncAgenda();
  }

  // ---------------------------------------------------------- navigation

  let bodyEl: HTMLDivElement | undefined = $state();
  let tabsEl: HTMLDivElement | undefined = $state();

  function pick(d: number) {
    sel = d;
    showAll = false;
    if (expanded && !sameMonth(d, anchor)) anchor = d;
    // Month view: bring the picked day's agenda into sight (the grid is tall).
    if (expanded) {
      requestAnimationFrame(() => {
        if (bodyEl && tabsEl) bodyEl.scrollTo({ top: tabsEl.offsetTop - 6, behavior: 'smooth' });
      });
    }
  }

  function shift(dir: 1 | -1) {
    anchor = expanded ? addMonths(anchor, dir) : addDays(anchor, 7 * dir);
    const vis = expanded ? monthGrid(anchor) : weekDays(anchor);
    if (!vis.includes(sel) || (expanded && !sameMonth(sel, anchor))) {
      sel = vis.includes(today) && (!expanded || sameMonth(today, anchor)) ? today : expanded ? anchor : vis[0];
      showAll = false;
    }
  }

  function toggleMonth() {
    expanded = !expanded;
    anchor = sel;
  }

  function goToday() {
    anchor = today;
    sel = today;
    showAll = false;
  }

  const label = $derived.by(() => {
    const a = new Date(anchor);
    if (expanded) return `${monthLong(store.lang, a.getMonth())} ${a.getFullYear()}`;
    const ws = weekStart(anchor);
    const th = weekStart(today);
    if (ws === th) return t('cal.thisWeek');
    if (ws === addDays(th, 7)) return t('cal.nextWeek');
    const x = new Date(days[0]);
    const y = new Date(days[6]);
    return `${x.getDate()} ${monthShort(store.lang, x.getMonth())} – ${y.getDate()} ${monthShort(store.lang, y.getMonth())}`;
  });
  const awayFromToday = $derived(sel !== today || !days.includes(today));

  // ---------------------------------------------------------- selected day

  const isToday = $derived(sel === today);
  const dayEvents = $derived.by(() => {
    const list = index.get(dayKey(sel)) ?? [];
    // Today hides what already ended unless "show past events" is on.
    return isToday && !store.settings.showPastEvents ? list.filter((e) => eventEnd(e) > store.now) : list;
  });
  const holidays = $derived(dayEvents.filter((e) => e.holiday));
  const hero = $derived(isToday ? nextEvent(dayEvents, store.now) : null);
  const rows = $derived(dayEvents.filter((e) => !e.holiday && e !== hero));
  const shown = $derived(showAll ? rows : rows.slice(0, CAP));
  const hidden = $derived(rows.length - shown.length);

  // Tasks: filtered by list; dated ones follow the selected day, undated + done sit under "today".
  let listFilter = $state('');
  const tasksOn = $derived(store.google.connected && store.settings.tasksEnabled);
  const allTasks = $derived(tasksOn ? store.gdata.tasks.filter((x) => !listFilter || x.listId === listFilter) : []);
  const tasks = $derived.by(() => {
    const dated = allTasks.filter((x) => x.due);
    if (!calOn) return dated;
    const k = dayKey(sel);
    // Today also carries what is overdue and what is due tomorrow (the old list).
    const tomorrow = dayKey(addDays(today, 1));
    return dated.filter((x) => x.due === k || (isToday && (x.overdue || x.due === tomorrow)));
  });
  const undated = $derived(!calOn || isToday ? allTasks.filter((x) => !x.due) : []);

  // One list at a time (Events | Tasks) so each gets the whole panel and nothing hides below the fold.
  let tab = $state<'events' | 'tasks'>(untrack(() => memoOf('tab', 'events')));
  // Leaving counts from now, however long the page was open.
  $effect(() => () => {
    memo.at = Date.now();
  });
  $effect(() => {
    memo.at = Date.now();
    memo.sel = sel;
    memo.anchor = anchor;
    memo.expanded = expanded;
    memo.tab = tab;
  });
  const view = $derived<'events' | 'tasks'>(tasksOn && (!calOn || tab === 'tasks') ? 'tasks' : 'events');
  const eventCount = $derived(rows.length + (hero ? 1 : 0));
  const taskCount = $derived(tasks.length + undated.length);

  // Finished tasks (last 14 days), read only when the section is opened.
  let doneOpen = $state(false);
  let doneList = $state.raw<TaskItem[] | null>(null);
  async function toggleDone() {
    doneOpen = !doneOpen;
    if (doneOpen) doneList = (await store.loadDoneTasks()) ?? [];
  }
  function undone(task: TaskItem) {
    doneList = (doneList ?? []).filter((x) => x.id !== task.id);
  }

  // Composer (new event / task) replaces the Agenda while it is open.
  let composing = $state<'event' | 'task' | null>(untrack(() => composeResume()));
  function openCompose(kind: 'event' | 'task') {
    composing = kind;
  }
  /** After saving: jump to the day and list where the new item lives, so it is seen at once. */
  function saved(kind: 'event' | 'task', date: number | null) {
    composing = null;
    tab = kind === 'event' ? 'events' : 'tasks';
    listFilter = '';
    if (date != null) {
      sel = date;
      anchor = date;
      showAll = false;
    }
    if (kind === 'event') refresh();
  }
  const canCompose = $derived(store.google.connected && (calOn || tasksOn));
</script>

<div class="page">
  <header class="ph">
    <span class="pt">
      {t('cal.title')}
      {#if hasAgenda}
        <span class="sub num">
          {store.calLastSync ? t('cal.synced', { t: fmtClock(store.calLastSync) }) : t('cal.never')}
        </span>
      {/if}
    </span>
    {#if hasAgenda}
      <span class="acts">
        {#if store.google.connected}
          <!-- Open the full apps in the browser (agenda items open their own event). -->
          <button type="button" class="pill" title={t('cal.openCalendar')} onclick={() => store.openUrl('https://calendar.google.com/calendar/')}>
            <GCal size={12} />{t('cal.appCalendar')}<Icon name="ext" size={10} stroke={2.4} />
          </button>
          {#if store.settings.tasksEnabled}
            <button type="button" class="pill" title={t('cal.openTasks')} onclick={() => store.openUrl('https://tasks.google.com/')}>
              <GTasks size={13} />{t('cal.appTasks')}<Icon name="ext" size={10} stroke={2.4} />
            </button>
          {/if}
          {#if canCompose}
            <IconButton icon="plus" title={t('cal.add')} size={26} onclick={() => openCompose(view === 'tasks' ? 'task' : 'event')} />
          {/if}
        {:else}
          <button type="button" class="pill" onclick={() => store.enterSettings('calendar')}>
            <Icon name="gear" size={11} stroke={2.3} />{t('cal.manageIcal')}
          </button>
        {/if}
        <IconButton icon="sync" title={t('cal.sync')} size={26} spin={store.syncing || loading} onclick={refresh} />
      </span>
    {/if}
  </header>

  {#if !hasAgenda}
    <Connect />
  {:else if composing && store.google.connected}
    <div class="scroll list">
      <Composer kind={composing} day={sel} onclose={() => (composing = null)} onsaved={saved} />
    </div>
  {:else}
    {#if calOn}
      <div class="nav">
        <button type="button" class="arrow" title={t('cal.navPrev')} aria-label={t('cal.navPrev')} onclick={() => shift(-1)}>
          <span class="flip"><Icon name="chevron" size={13} stroke={2.6} /></span>
        </button>
        <button type="button" class="label" title={t('cal.monthView')} aria-expanded={expanded} onclick={toggleMonth}>
          {label}<span class="caret" class:open={expanded}><Icon name="chevron" size={11} stroke={2.8} /></span>
        </button>
        <button type="button" class="arrow" title={t('cal.navNext')} aria-label={t('cal.navNext')} onclick={() => shift(1)}>
          <Icon name="chevron" size={13} stroke={2.6} />
        </button>
        <span class="sp"></span>
        {#if awayFromToday}
          <button type="button" class="pill" onclick={goToday}>{t('cal.today')}</button>
        {/if}
      </div>
    {/if}

    <!-- Week view: strip, tabs and list stack as before. Month view: they scroll together, so the
         agenda under the grid is always reachable instead of being squeezed out. -->
    <div class="body" class:month={calOn && expanded} bind:this={bodyEl}>
    {#if calOn}
      <DayPicker {days} month={expanded} {sel} {today} {anchor} {index} onpick={pick} />
    {/if}

    <!-- Events | Tasks of the selected day, with the add button of the active list. -->
    <div class="tabs" bind:this={tabsEl}>
      {#if calOn && tasksOn}
        <div class="seg" role="tablist">
          <button type="button" role="tab" aria-selected={view === 'events'} class:on={view === 'events'} onclick={() => (tab = 'events')}>
            <GCal size={11} plate={view === 'events'} />{t('cmp.event')}<b class="cnt num">{eventCount}</b>
          </button>
          <button type="button" role="tab" aria-selected={view === 'tasks'} class="gt" class:on={view === 'tasks'} onclick={() => (tab = 'tasks')}>
            <GTasks size={12} plate={view === 'tasks'} />{t('cmp.task')}<b class="cnt num">{taskCount}</b>
          </button>
        </div>
      {:else}
        <span class="tag">{t(view === 'tasks' ? 'cal.tasks' : 'cmp.event')}</span>
      {/if}
      <span class="sp"></span>
      {#if store.google.connected}
        {#if view === 'tasks'}
          <button type="button" class="btn-gt" onclick={() => openCompose('task')}><Icon name="plus" size={12} stroke={3} />{t('task.add')}</button>
        {:else}
          <button type="button" class="btn-grad addev" onclick={() => openCompose('event')}><Icon name="plus" size={12} stroke={3} />{t('cal.addEvent')}</button>
        {/if}
      {/if}
    </div>

    <div class="scroll list">
      {#if view === 'events'}
        <div class="sec tag">{fmtDayLabel(store.lang, sel, store.now)}</div>
        {#each holidays as h (h.id + h.start)}
          <div class="hol"><span class="hd"></span><b>{t('cal.holiday')}</b><span class="ellipsis">{h.title}</span></div>
        {/each}
        {#if hero}<NextCard ev={hero} />{/if}
        {#each shown as ev (ev.id + '@' + ev.start)}
          <EventRow {ev} />
        {/each}
        {#if hidden > 0}
          <button type="button" class="pill more" onclick={() => (showAll = true)}>{t('cal.more', { n: hidden })}</button>
        {:else if showAll && rows.length > CAP}
          <button type="button" class="pill more" onclick={() => (showAll = false)}>{t('cal.less')}</button>
        {/if}
        {#if !hero && !holidays.length && !rows.length}
          <div class="none t-small">{isToday ? t('cal.noEvents') : t('cal.freeDay')}</div>
        {/if}
      {:else}
        {#if calOn}<div class="sec tag">{fmtDayLabel(store.lang, sel, store.now)}</div>{/if}
        {#if store.taskScopeMissing}
          <div class="scope">
            <span class="t-small">{t('task.needScope')}</span>
            <button type="button" class="btn-grad" onclick={() => store.reconnectGoogle()}>{t('task.reconnect')}</button>
          </div>
        {/if}
        {#if store.gdata.taskLists.length > 1}
          <div class="lists">
            <button type="button" class="pill" class:on={!listFilter} onclick={() => (listFilter = '')}>{t('task.all')}</button>
            {#each store.gdata.taskLists as l (l.id)}
              <button type="button" class="pill" class:on={listFilter === l.id} onclick={() => (listFilter = listFilter === l.id ? '' : l.id)}>{l.title}</button>
            {/each}
          </div>
        {/if}
        {#each tasks as task (task.id)}
          <TaskRow {task} />
        {:else}
          {#if !undated.length}<div class="none t-small">{t('cal.allClear')}</div>{/if}
        {/each}
        {#if undated.length}
          <div class="sub2 tag">{t('task.noDateSec')}</div>
          {#each undated as task (task.id)}
            <TaskRow {task} />
          {/each}
        {/if}
        {#if !calOn || isToday}
          <button type="button" class="pill donebtn" class:on={doneOpen} aria-expanded={doneOpen} onclick={toggleDone}>
            <Icon name="check" size={11} stroke={2.8} />{t('task.doneHist')}
          </button>
          {#if doneOpen}
            {#each doneList ?? [] as task (task.id)}
              <TaskRow {task} done onundone={undone} />
            {:else}
              <div class="none t-small">{doneList ? t('task.doneNone') : t('cal.loading')}</div>
            {/each}
          {/if}
        {/if}
      {/if}
    </div>
    </div>
  {/if}
</div>

<style>
  .sub {
    margin-left: 6px;
    font: 400 11.5px/1 var(--font);
    color: var(--muted);
  }
  .acts {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .nav {
    display: flex;
    align-items: center;
    gap: 2px;
    flex: none;
    min-height: 26px;
  }
  .arrow {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    border-radius: 50%;
    color: var(--txt2);
    transition: background 0.16s;
  }
  .arrow:hover {
    background: var(--btn-hi);
    color: var(--txt);
  }
  .flip {
    display: grid;
    transform: scaleX(-1);
  }
  .label {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 26px;
    padding: 0 8px;
    border-radius: 13px;
    font: 700 13px/1 var(--font);
    color: var(--txt);
    transition: background 0.16s;
  }
  .label:hover {
    background: var(--surface-hi);
  }
  .caret {
    display: grid;
    color: var(--teal);
    transform: rotate(90deg);
    transition: transform 0.2s var(--ease-out);
  }
  .caret.open {
    transform: rotate(-90deg);
  }
  .sp {
    flex: 1;
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 4px;
    flex: 0 1 auto;
    min-height: 0;
    padding-right: 2px;
  }
  .body {
    display: contents;
  }
  .body.month {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 12px;
    flex: 0 1 auto;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-width: thin;
    scrollbar-color: #2a2a30 transparent;
    padding-right: 3px;
  }
  .body.month > :global(*) {
    flex: none;
  }
  /* The whole month body scrolls; the list inside just grows. */
  .body.month .list {
    overflow: visible;
    min-height: 120px;
  }
  .sec {
    padding: 4px 4px 2px;
  }
  .sec:not(:first-child) {
    padding-top: 10px;
  }
  .none {
    padding: 2px 4px 6px;
    color: var(--dim);
  }
  .hol {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 32px;
    padding: 0 12px;
    border-radius: 13px;
    background: rgba(248, 113, 113, 0.1);
    box-shadow: inset 0 0 0 1px rgba(248, 113, 113, 0.22);
    font: 500 12.5px/1.2 var(--font);
    color: #fecaca;
  }
  .hol b {
    flex: none;
    font: 700 10px/1 var(--font);
    letter-spacing: 0.09em;
    text-transform: uppercase;
    color: var(--holiday);
  }
  .hd {
    flex: none;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--holiday);
  }
  .tabs {
    display: flex;
    align-items: center;
    gap: 8px;
    flex: none;
  }
  .seg {
    display: inline-flex;
    gap: 3px;
    padding: 3px;
    border-radius: 15px;
    background: var(--surface);
  }
  .seg button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 26px;
    padding: 0 11px 0 10px;
    border-radius: 12px;
    font: 600 12px/1 var(--font);
    color: var(--txt2);
    transition:
      background 0.16s,
      color 0.16s;
  }
  .seg button:hover:not(.on) {
    background: var(--surface-hi);
  }
  .seg button.on {
    background: var(--grad);
    color: var(--on-grad);
    font-weight: 700;
  }
  .seg button.gt.on {
    background: linear-gradient(135deg, #4a9bff, #2684fc);
    color: #fff;
  }
  .cnt {
    min-width: 16px;
    padding: 2px 5px;
    border-radius: 8px;
    background: rgba(255, 255, 255, 0.1);
    font: 700 10.5px/1 var(--font);
    text-align: center;
  }
  .on .cnt {
    background: rgba(0, 0, 0, 0.2);
  }
  .addev {
    height: 26px;
    padding: 0 12px 0 9px;
  }
  .lists {
    display: flex;
    gap: 5px;
    padding: 0 2px 2px;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .lists .pill {
    flex: none;
  }
  .lists .pill.on,
  .donebtn.on {
    background: rgba(38, 132, 252, 0.16);
    box-shadow: inset 0 0 0 1.5px #2684fc;
    color: #cfe2ff;
  }
  .sub2 {
    padding: 8px 4px 2px;
  }
  .donebtn {
    align-self: flex-start;
    margin: 8px 0 2px 4px;
  }
  .scope {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 8px 12px;
    border-radius: 13px;
    background: rgba(250, 204, 21, 0.08);
    box-shadow: inset 0 0 0 1px rgba(250, 204, 21, 0.22);
    color: #fde68a;
  }
  .more {
    align-self: flex-start;
    margin: 2px 0 0 4px;
  }
</style>
