<script module lang="ts">
  // What the open sheet holds, kept while the notch shows something else (an alert, a toast…):
  // the Agenda page is unmounted then, and coming back must not cost the user their input.
  interface Resume {
    kind: 'event' | 'task';
    ev: { title: string; date: number | null; notes: string; showNotes: boolean };
    tk: { title: string; date: number | null; notes: string; showNotes: boolean };
    allDay: boolean;
    startMin: number;
    endMin: number;
    place: string;
    calId: string | null;
    listId: string | null;
    color: string | null;
    custom: number[] | null;
  }
  let resume: Resume | null = null;
  /** The tab of an unsaved sheet that was interrupted (null = none): the Agenda reopens it. */
  export const composeResume = (): 'event' | 'task' | null => resume?.kind ?? null;
</script>

<script lang="ts">
  // New Calendar event or Google task, in one sheet that replaces the Agenda while open.
  import { onMount, untrack } from 'svelte';
  import { store, t } from '../../lib/state.svelte';
  import { startOfDay } from '../../lib/format';
  import { addDays, dayKey } from '../../lib/agenda';
  import { EVENT_COLORS, EVENT_COLORS_ROW1, colorName, inkOn } from '../../lib/evcolor';
  import {
    LEAD_UNITS,
    MAX_REMINDERS,
    addLead,
    normalizeLeads,
    removeLead,
    splitLead,
    toMinutes,
    type LeadUnit,
  } from '../../lib/remind';
  import Icon from '../../ui/Icon.svelte';
  import GTasks from '../../ui/GTasks.svelte';
  import GCal from '../../ui/GCal.svelte';
  import DiscardPrompt from '../../ui/DiscardPrompt.svelte';
  import DateField from './DateField.svelte';
  import TimeField from './TimeField.svelte';

  type Kind = 'event' | 'task';
  interface Props {
    kind: Kind;
    /** Day selected in the Agenda (local midnight). */
    day: number;
    onclose: () => void;
    onsaved: (kind: Kind, date: number | null) => void;
  }

  let { kind: startKind, day, onclose, onsaved }: Props = $props();

  const eventsOn = $derived(store.settings.calendarEnabled);
  const tasksOn = $derived(store.settings.tasksEnabled);
  const calendars = $derived(store.gdata.calendars.filter((c) => c.writable && !c.holiday));
  const lists = $derived(store.gdata.taskLists);

  // Initial values only: the sheet keeps its own state while open.
  let kind = $state<Kind>(untrack(() => startKind));
  // Event and task keep separate drafts: switching tabs never carries text across, nor loses it.
  const blank = () => ({ title: '', date: untrack(() => day) as number | null, notes: '', showNotes: false });
  let ev = $state(blank());
  let tk = $state(blank());
  const cur = $derived(kind === 'event' ? ev : tk);
  let allDay = $state(false);
  const nextHour = () => {
    const d = new Date();
    return Math.min(23, d.getHours() + 1) * 60;
  };
  const START0 = untrack(() => (day === startOfDay(Date.now()) ? nextHour() : 9 * 60));
  const END0 = Math.min(23 * 60 + 59, START0 + 60);
  let startMin = $state(START0);
  let endMin = $state(END0);
  let place = $state('');
  let calId = $state<string | null>(null);
  let listId = $state<string | null>(null);
  let saving = $state(false);
  let input: HTMLInputElement | undefined = $state();
  /** Picked colour (`#RRGGBB`); null = the calendar's own. */
  let color = $state<string | null>(null);
  let showColors = $state(false);
  /** Reminders the user set (minutes before); null = the calendar's defaults, untouched. */
  let custom = $state<number[] | null>(null);
  let adding = $state(false);
  let remN = $state('30');
  let remUnit = $state<LeadUnit>('min');

  // Unsaved changes: closing asks first (like the Reminders form).
  const snap = () =>
    JSON.stringify([
      [ev.title.trim(), ev.date, ev.notes.trim()],
      [tk.title.trim(), tk.date, tk.notes.trim()],
      allDay,
      startMin,
      endMin,
      place.trim(),
      calId,
      listId,
      color,
      custom,
    ]);
  const base = untrack(snap);
  const dirty = $derived(snap() !== base);
  {
    // Back after an interruption: pick up exactly where the user was.
    const r = resume;
    if (r) {
      kind = r.kind;
      ev = r.ev;
      tk = r.tk;
      allDay = r.allDay;
      startMin = r.startMin;
      endMin = r.endMin;
      place = r.place;
      calId = r.calId;
      listId = r.listId;
      color = r.color;
      custom = r.custom;
    }
  }
  // Mirror the unsaved input outside the component. Not cleared when the sheet is torn down by
  // something else; only finish() (saved / discarded / closed clean) forgets it.
  $effect(() => {
    resume = dirty
      ? $state.snapshot({ kind, ev, tk, allDay, startMin, endMin, place, calId, listId, color, custom })
      : null;
  });
  // Unsaved input keeps the notch open (cursor away, another window in front) and holds
  // alerts back, exactly like a dirty Reminders form.
  $effect(() => {
    if (!dirty) return;
    store.draft(true);
    return () => store.draft(false);
  });
  let askDiscard = $state(false);
  /** The tab whose draft was left unsaved while the other one was saved (null = no such question). */
  let alsoKind = $state<Kind | null>(null);
  /** What was saved from this sheet already; shown as one toast when the sheet closes. */
  let done: { kind: Kind; date: number | null; name: string; color: string | null }[] = [];

  function finish() {
    resume = null;
    const last = done[done.length - 1];
    if (!last) {
      onclose();
      return;
    }
    onsaved(last.kind, last.date); // lands the Agenda where the item lives, before the toast replaces the panel
    if (done.length > 1) store.toast(t('cmp.bothSaved'), done.map((d) => d.name).join(' · '), 'success', 2600, 'calendar', null);
    else store.toast(t(last.kind === 'event' ? 'cmp.eventSaved' : 'cmp.taskSaved'), last.name, 'success', 2600, 'calendar', last.color);
  }
  function requestClose() {
    if (alsoKind) {
      alsoKind = null; // Esc on that question = go and edit it
      return;
    }
    if (askDiscard) {
      askDiscard = false; // Esc on the warning = keep editing
      return;
    }
    if (dirty) askDiscard = true;
    else finish();
  }
  /** A draft counts once it has a title or notes (a date alone is only the default). */
  const filled = (d: { title: string; notes: string }) => !!d.title.trim() || !!d.notes.trim();

  const calChoice = $derived(calId ?? calendars.find((c) => c.primary)?.id ?? calendars[0]?.id ?? null);
  const listChoice = $derived(listId ?? lists[0]?.id ?? null);
  const calendar = $derived(calendars.find((c) => c.id === calChoice) ?? null);
  /** What the event will look like: the picked colour, else its calendar's. */
  const shown = $derived(color ?? calendar?.color ?? null);

  // What a new event starts with: the calendar's default pop-ups (or the notch's lead from Settings).
  const defaultLeads = $derived(
    normalizeLeads(calendar?.defaultReminders?.length ? calendar.defaultReminders : [store.settings.calendarLeadMinutes]),
  );
  const leads = $derived(custom ?? defaultLeads);
  const remMin = $derived(toMinutes(Number(remN), remUnit));
  const tooFar = $derived(!!remN && !remMin);

  function leadText(m: number): string {
    const { n, unit } = splitLead(m);
    return t(`cmp.before.${unit}`, { n });
  }
  function openAdder() {
    adding = true;
    remN = '30';
    remUnit = 'min';
  }
  function commitLead() {
    if (!remMin) return;
    custom = addLead(leads, remMin);
    adding = false;
  }
  function dropLead(m: number) {
    custom = removeLead(leads, m);
  }
  function onAdder(e: KeyboardEvent) {
    if (e.key === 'Enter') {
      e.preventDefault();
      e.stopPropagation();
      commitLead();
    } else if (e.key === 'Escape') {
      e.stopPropagation();
      adding = false;
    }
  }
  const badTime = $derived(kind === 'event' && !allDay && endMin <= startMin);
  const canSave = $derived(!!cur.title.trim() && !saving && !badTime && (kind === 'task' || cur.date != null));

  onMount(() => {
    store.hold(true);
    const id = setTimeout(() => input?.focus(), 60);
    return () => {
      clearTimeout(id);
      store.hold(false);
    };
  });

  /** Focuses and selects the amount field when the reminder editor opens. */
  function focusOnMount(node: HTMLInputElement) {
    const id = setTimeout(() => {
      node.focus();
      node.select();
    }, 30);
    return { destroy: () => clearTimeout(id) };
  }

  function switchTo(k: Kind) {
    if (kind === k) return;
    kind = k;
    showColors = false;
    adding = false;
    setTimeout(() => input?.focus(), 30);
  }

  function setStart(v: number) {
    // Keep the length of the event when the start moves.
    const len = endMin - startMin;
    startMin = v;
    if (len > 0) endMin = Math.min(23 * 60 + 59, v + len);
  }

  const at = (d: number, min: number) => {
    const x = new Date(d);
    x.setHours(Math.floor(min / 60), min % 60, 0, 0);
    return x.getTime();
  };

  async function save() {
    if (!canSave) return;
    saving = true;
    let ok = false;
    const { title, date, notes } = cur;
    const name = title.trim();
    if (kind === 'event' && date != null) {
      const s = allDay ? date : at(date, startMin);
      const e = allDay ? addDays(date, 1) : at(date, endMin);
      ok = await store.addEvent(
        calChoice,
        name,
        s,
        e,
        allDay,
        place.trim() || null,
        notes.trim() || null,
        color,
        allDay ? null : custom,
      );
    } else {
      ok = await store.addTask(name, date != null ? dayKey(date) : null, listChoice, notes.trim() || null);
    }
    saving = false;
    if (!ok) return;
    done.push({ kind, date, name, color: kind === 'event' ? shown : null });
    const other: Kind = kind === 'event' ? 'task' : 'event';
    const pending = other === 'event' ? ev : tk;
    if (!filled(pending) || !(other === 'event' ? eventsOn : tasksOn)) {
      finish();
      return;
    }
    // The other tab holds a draft of its own: it was not saved, so ask instead of dropping it.
    resetDone(kind);
    alsoKind = other;
  }

  /** The tab that was just saved starts over, so closing later only asks about what is really left. */
  function resetDone(k: Kind) {
    if (k === 'event') {
      ev = blank();
      allDay = false;
      startMin = START0;
      endMin = END0;
      place = '';
      calId = null;
      color = null;
      custom = null;
      showColors = false;
      adding = false;
    } else {
      tk = blank();
      listId = null;
    }
  }

  /** "Save it too": the other tab is saved right away. */
  function saveOther() {
    const k = alsoKind;
    if (!k) return;
    alsoKind = null;
    kind = k;
    void save();
  }
  /** "Edit first": the sheet stays open on the other tab. */
  function editOther() {
    const k = alsoKind;
    alsoKind = null;
    if (k) switchTo(k);
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.stopPropagation();
      requestClose();
    } else if (e.key === 'Enter' && (askDiscard || alsoKind)) {
      e.preventDefault();
    } else if (e.key === 'Enter' && !e.isComposing && (e.target as HTMLElement).tagName === 'INPUT') {
      e.preventDefault();
      void save();
    }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="cmp" onkeydown={onKey}>
  <div class="top">
    {#if eventsOn && tasksOn}
      <div class="seg" role="tablist">
        <button type="button" role="tab" aria-selected={kind === 'event'} class:on={kind === 'event'} onclick={() => switchTo('event')}>
          <GCal size={11} plate={kind === 'event'} />{t('cmp.event')}
        </button>
        <button type="button" role="tab" aria-selected={kind === 'task'} class="gt" class:on={kind === 'task'} onclick={() => switchTo('task')}>
          <GTasks size={12} plate={kind === 'task'} />{t('cmp.task')}
        </button>
      </div>
    {:else}
      <span class="tag">{t(kind === 'event' ? 'cmp.newEvent' : 'cmp.newTask')}</span>
    {/if}
    <button type="button" class="close" title={t('cmp.cancel')} aria-label={t('cmp.cancel')} onclick={requestClose}>
      <Icon name="close" size={12} stroke={2.6} />
    </button>
  </div>

  <div class="ttl">
    <input
      bind:this={input}
      bind:value={cur.title}
      type="text"
      maxlength="200"
      autocomplete="off"
      spellcheck="false"
      placeholder={t(kind === 'event' ? 'cmp.titleEvent' : 'cmp.titleTask')}
    />
    <i></i>
  </div>

  <div class="row">
    <DateField value={cur.date} optional={kind === 'task'} onchange={(v) => (cur.date = v)} />
  </div>

  {#if kind === 'event'}
    <div class="row">
      <button type="button" class="chip" class:on={allDay} role="switch" aria-checked={allDay} onclick={() => (allDay = !allDay)}>{t('cmp.allDay')}</button>
      {#if !allDay}
        <span class="lab">{t('cmp.from')}</span><TimeField value={startMin} label={t('cmp.from')} onchange={setStart} />
        <span class="lab">{t('cmp.to')}</span><TimeField value={endMin} label={t('cmp.to')} onchange={(v) => (endMin = v)} />
      {/if}
    </div>
    {#if badTime}<div class="warn">{t('cmp.badTime')}</div>{/if}
    <div class="row">
      <span class="place"><Icon name="pin" size={13} stroke={2} /><input type="text" maxlength="300" placeholder={t('cmp.location')} bind:value={place} /></span>
    </div>
    {#if calendars.length > 1}
      <div class="row pills" aria-label={t('cmp.calendar')}>
        {#each calendars as c (c.id)}
          <button type="button" class="chip" class:on={calChoice === c.id} onclick={() => (calId = c.id)}>
            <i class="sw" style:background={c.color ?? 'var(--blue-rim)'}></i>{c.title}
          </button>
        {/each}
      </div>
    {/if}

    <!-- Colour: the same swatches as Google Calendar; it tints the dot, list row, notch and pop-up. -->
    <div class="row">
      <button
        type="button"
        class="chip cbtn"
        class:on={showColors}
        aria-expanded={showColors}
        aria-label={t('cmp.color')}
        onclick={() => (showColors = !showColors)}
      >
        <i class="sw big" style:background={shown ?? 'var(--blue-rim)'}></i>
        {color ? (colorName(color) ?? color) : t('cmp.colorDefault')}
        <span class="chev" class:open={showColors}><Icon name="chevron" size={10} stroke={2.6} /></span>
      </button>
    </div>
    {#if showColors}
      <div class="swatches" role="radiogroup" aria-label={t('cmp.color')}>
        {#each EVENT_COLORS as c, i (c.hex)}
          <button
            type="button"
            role="radio"
            aria-checked={color === c.hex}
            class="swatch"
            class:on={color === c.hex}
            class:br={i === EVENT_COLORS_ROW1}
            style:--c={c.hex}
            style:--ink={inkOn(c.hex)}
            title={c.name}
            aria-label={c.name}
            onclick={() => {
              color = c.hex;
              showColors = false;
            }}
          >
            {#if color === c.hex}<Icon name="check" size={11} stroke={3.4} />{/if}
          </button>
        {/each}
        <button
          type="button"
          role="radio"
          aria-checked={color === null}
          class="swatch dflt"
          class:on={color === null}
          style:--c={calendar?.color ?? 'var(--blue-rim)'}
          title={t('cmp.colorDefaultTip')}
          aria-label={t('cmp.colorDefaultTip')}
          onclick={() => {
            color = null;
            showColors = false;
          }}
        >
          {#if color === null}<Icon name="check" size={11} stroke={3.4} />{/if}
        </button>
      </div>
    {/if}

    {#if !allDay}
      <div class="rem">
        <span class="lab rl"><Icon name="bell" size={12} stroke={2.2} />{t('cmp.reminders')}</span>
        <div class="row">
          {#each leads as m (m)}
            <span class="chip rc">
              {leadText(m)}
              <button type="button" class="rx" title={t('cmp.remRemove')} aria-label="{t('cmp.remRemove')}: {leadText(m)}" onclick={() => dropLead(m)}>
                <Icon name="close" size={9} stroke={3} />
              </button>
            </span>
          {/each}
          {#if !adding && leads.length < MAX_REMINDERS}
            <button type="button" class="pill add" onclick={openAdder}><Icon name="plus" size={11} stroke={2.8} />{t('cmp.remAdd')}</button>
          {/if}
          {#if !leads.length && !adding}<span class="t-small none">{t('cmp.remNone')}</span>{/if}
        </div>
        {#if adding}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div class="adder" onkeydown={onAdder}>
            <input
              class="amt num"
              type="text"
              inputmode="numeric"
              maxlength="4"
              aria-label={t('cmp.remAmount')}
              value={remN}
              oninput={(e) => (remN = e.currentTarget.value.replace(/\D/g, ''))}
              onfocus={(e) => e.currentTarget.select()}
              use:focusOnMount
            />
            <div class="units" role="radiogroup" aria-label={t('cmp.remAmount')}>
              {#each LEAD_UNITS as u (u)}
                <button type="button" role="radio" aria-checked={remUnit === u} class:on={remUnit === u} onclick={() => (remUnit = u)}>{t(`cmp.u.${u}`)}</button>
              {/each}
            </div>
            <button type="button" class="btn-grad ok" disabled={!remMin} onclick={commitLead}>{t('cmp.remOk')}</button>
            <button type="button" class="ghost x" aria-label={t('cmp.cancel')} onclick={() => (adding = false)}>
              <Icon name="close" size={11} stroke={2.6} />
            </button>
          </div>
          {#if tooFar}<div class="warn">{t('cmp.remTooFar')}</div>{/if}
        {/if}
        {#if leads.length >= MAX_REMINDERS && !adding}<div class="t-small hint">{t('cmp.remFull')}</div>{/if}
        {#if !store.settings.followGoogleReminders}
          <div class="t-small hint">{t('cmp.remOffNote', { n: store.settings.calendarLeadMinutes })}</div>
        {/if}
      </div>
    {/if}
  {:else if lists.length > 1}
    <div class="row pills" aria-label={t('cmp.list')}>
      {#each lists as l (l.id)}
        <button type="button" class="chip" class:on={listChoice === l.id} onclick={() => (listId = l.id)}>{l.title}</button>
      {/each}
    </div>
  {/if}

  {#if cur.showNotes || cur.notes}
    <textarea class="notes" rows="2" maxlength="2000" placeholder={t('cmp.notes')} bind:value={cur.notes}></textarea>
  {:else}
    <button type="button" class="pill add" onclick={() => (cur.showNotes = true)}><Icon name="plus" size={11} stroke={2.8} />{t('cmp.notes')}</button>
  {/if}

  {#if store.taskScopeMissing}
    <div class="scope">
      <span class="t-small">{t('task.needScope')}</span>
      <button type="button" class="btn-grad" onclick={() => store.reconnectGoogle()}>{t('task.reconnect')}</button>
    </div>
  {/if}

  <div class="foot">
    <button type="button" class="ghost" onclick={requestClose}>{t('cmp.cancel')}</button>
    <button type="button" class={kind === 'task' ? 'btn-gt save' : 'btn-grad save'} disabled={!canSave} onclick={save}>{t('cmp.save')}</button>
  </div>
  {#if askDiscard}
    <DiscardPrompt onkeep={() => (askDiscard = false)} ondiscard={finish} />
  {:else if alsoKind}
    <DiscardPrompt
      primary
      title={t(alsoKind === 'event' ? 'cmp.alsoEvent' : 'cmp.alsoTask')}
      msg={t('cmp.alsoMsg', { title: ((alsoKind === 'event' ? ev : tk).title.trim() || (alsoKind === 'event' ? ev : tk).notes.trim()).slice(0, 60) })}
      keepLabel={t('cmp.alsoKeep')}
      goLabel={t('cmp.alsoSave')}
      onkeep={editOther}
      ondiscard={saveOther}
    />
  {/if}
</div>

<style>
  .cmp {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-height: 0;
  }
  .cmp > :global(*) {
    flex: none;
  }
  .top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .seg {
    display: inline-flex;
    gap: 3px;
    padding: 3px;
    border-radius: 14px;
    background: var(--surface);
  }
  .seg button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 26px;
    padding: 0 12px;
    border-radius: 11px;
    font: 600 12px/1 var(--font);
    color: var(--txt2);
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
  .close {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    border-radius: 50%;
    background: #17171a;
    color: var(--txt2);
  }
  .close:hover {
    color: var(--txt);
    background: #1f1f24;
  }
  .ttl {
    padding: 2px 2px 0;
  }
  .ttl input {
    width: 100%;
    padding: 0;
    border: 0;
    background: none;
    font: 600 17px/1.3 var(--font);
    color: var(--txt);
    outline: none;
  }
  .ttl input::placeholder {
    color: #4a4a53;
  }
  .ttl i {
    display: block;
    height: 2px;
    margin-top: 6px;
    border-radius: 2px;
    background: var(--grad);
    opacity: 0.85;
  }
  .row {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
  }
  .lab {
    font: 500 11.5px/1 var(--font);
    color: var(--muted);
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 28px;
    padding: 0 11px;
    border-radius: 14px;
    background: var(--surface);
    box-shadow: inset 0 0 0 1px #26262d;
    font: 600 12px/1 var(--font);
    color: var(--txt2);
    white-space: nowrap;
  }
  .chip.on {
    background: rgba(56, 189, 248, 0.14);
    box-shadow: inset 0 0 0 1.5px var(--blue-rim);
    color: #bae6fd;
  }
  .sw {
    width: 8px;
    height: 8px;
    border-radius: 50%;
  }
  .sw.big {
    width: 12px;
    height: 12px;
    box-shadow: 0 0 0 1.5px rgba(255, 255, 255, 0.16);
  }
  .cbtn .chev {
    display: inline-grid;
    color: var(--muted);
    transition: transform 0.18s;
  }
  .cbtn .chev.open {
    transform: rotate(90deg);
  }
  /* Google Calendar's 24 swatches: 13 on the first row, 11 on the second (+ "calendar colour"). */
  .swatches {
    display: grid;
    grid-template-columns: repeat(13, 1fr);
    gap: 6px 5px;
    padding: 9px 10px;
    border-radius: 14px;
    background: var(--surface);
    box-shadow: inset 0 0 0 1px #26262d;
  }
  .swatch {
    display: grid;
    place-items: center;
    aspect-ratio: 1;
    border-radius: 50%;
    background: var(--c);
    color: var(--ink);
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.1);
    transition: transform 0.12s;
  }
  .swatch:hover {
    transform: scale(1.14);
  }
  .swatch.on {
    outline: 2px solid #fff;
    outline-offset: 2px;
  }
  .swatch.dflt {
    background: color-mix(in srgb, var(--c) 28%, transparent);
    box-shadow: inset 0 0 0 2px var(--c);
    color: #fff;
  }
  .rem {
    display: flex;
    flex-direction: column;
    gap: 7px;
  }
  .rl {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .rc {
    gap: 4px;
    padding-right: 5px;
  }
  .rx {
    display: grid;
    place-items: center;
    width: 17px;
    height: 17px;
    border-radius: 50%;
    color: var(--muted);
  }
  .rx:hover {
    background: #2a1416;
    color: var(--red-soft);
  }
  .none,
  .hint {
    color: var(--dim);
  }
  .adder {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
  }
  .amt {
    width: 56px;
    height: 30px;
    padding: 0 8px;
    border: 0;
    border-radius: 15px;
    background: var(--surface);
    box-shadow: inset 0 0 0 1px #26262d;
    text-align: center;
    font: 600 13px/1 var(--font);
    color: var(--txt);
    outline: none;
  }
  .amt:focus {
    box-shadow: inset 0 0 0 1.5px var(--blue-rim);
  }
  .units {
    display: inline-flex;
    gap: 2px;
    padding: 3px;
    border-radius: 15px;
    background: var(--surface);
  }
  .units button {
    height: 24px;
    padding: 0 9px;
    border-radius: 12px;
    font: 600 11.5px/1 var(--font);
    color: var(--txt2);
  }
  .units button.on {
    background: var(--grad);
    color: var(--on-grad);
  }
  .adder .ok {
    height: 30px;
    padding: 0 14px;
    border-radius: 15px;
  }
  .adder .ok:disabled {
    opacity: 0.45;
    pointer-events: none;
  }
  .adder .x {
    display: grid;
    place-items: center;
    width: 30px;
    padding: 0;
  }
  .pills {
    max-height: 66px;
    overflow-y: auto;
  }
  .place {
    display: flex;
    align-items: center;
    gap: 8px;
    flex: 1;
    height: 30px;
    padding: 0 11px;
    border-radius: 15px;
    background: var(--surface);
    box-shadow: inset 0 0 0 1px #26262d;
    color: var(--muted);
  }
  .place input {
    flex: 1;
    min-width: 0;
    border: 0;
    background: none;
    font: 500 12.5px/1 var(--font);
    color: var(--txt);
    outline: none;
  }
  .place:focus-within {
    box-shadow: inset 0 0 0 1.5px var(--blue-rim);
  }
  .notes {
    width: 100%;
    padding: 8px 11px;
    resize: none;
    border: 0;
    border-radius: 12px;
    background: var(--surface);
    box-shadow: inset 0 0 0 1px #26262d;
    font: 400 12.5px/1.35 var(--font);
    color: var(--txt);
    outline: none;
  }
  .notes:focus {
    box-shadow: inset 0 0 0 1.5px var(--blue-rim);
  }
  .add {
    align-self: flex-start;
  }
  .warn {
    font: 400 11.5px/1.2 var(--font);
    color: var(--red-soft);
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
  .foot {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    padding-top: 2px;
  }
  .ghost {
    height: 32px;
    padding: 0 14px;
    border-radius: 16px;
    font: 600 12.5px/1 var(--font);
    color: var(--txt2);
  }
  .ghost:hover {
    background: var(--surface-hi);
    color: var(--txt);
  }
  .save {
    height: 32px;
    padding: 0 20px;
    border-radius: 16px;
  }
  .save:disabled {
    opacity: 0.45;
    pointer-events: none;
  }
</style>
