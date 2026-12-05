<script lang="ts">
  // Calendar event: time column, calendar-coloured bar, title, when / where, Join.
  import { store, t } from '../../lib/state.svelte';
  import { fmtClock } from '../../lib/format';
  import { fmtDuration } from '../../lib/i18n';
  import type { CalEvent } from '../../lib/types';
  import Icon from '../../ui/Icon.svelte';

  interface Props {
    ev: CalEvent;
  }

  let { ev }: Props = $props();

  const now = $derived(store.now);
  const live = $derived(!ev.allDay && ev.start <= now && ev.end > now);
  const past = $derived(ev.end <= now);
  const soon = $derived(!ev.allDay && !live && !past && ev.start - now <= store.settings.calendarLeadMinutes * 60_000);
  const join = $derived(
    store.settings.joinButton &&
      !!ev.joinUrl &&
      now >= ev.start - store.settings.joinLeadMinutes * 60_000 &&
      now < ev.end,
  );

  const when = $derived.by(() => {
    if (ev.allDay) return t('cal.allDay');
    const span = `${fmtClock(ev.start)}–${fmtClock(ev.end)}`;
    if (past) return `${t('cal.ended')} · ${span}`;
    if (live) return `${t('cal.now')} · ${span}`;
    if (ev.start - now < 3 * 3600_000) return t('cal.startsIn', { d: fmtDuration(store.lang, ev.start - now) });
    return span;
  });

  function open() {
    if (ev.link) store.openUrl(ev.link);
  }
</script>

<div class="ev" class:live class:soon class:past>
  <button type="button" class="hit" disabled={!ev.link} onclick={open}>
    <span class="time num">{ev.allDay ? '•' : fmtClock(ev.start)}</span>
    <span class="bar" style:background={ev.color ?? undefined}></span>
    <span class="main">
      <span class="ttl ellipsis">{ev.title}</span>
      <span class="meta ellipsis">
        {when}{#if ev.location && !ev.joinUrl}<span class="loc"><Icon name="pin" size={10} stroke={2.4} />{ev.location}</span>{/if}
      </span>
    </span>
  </button>
  {#if join && ev.joinUrl}
    <button type="button" class="join" onclick={() => ev.joinUrl && store.joinMeeting(ev.joinUrl)}>
      <Icon name="video" size={12} stroke={2.2} />{t('cal.join')}
    </button>
  {/if}
</div>

<style>
  .ev {
    display: flex;
    align-items: center;
    gap: 6px;
    border-radius: 12px;
    transition: background 0.16s;
  }
  .ev:hover {
    background: #121215;
  }
  .ev.past {
    opacity: 0.5;
  }
  .hit {
    display: flex;
    align-items: center;
    gap: 9px;
    flex: 1;
    min-width: 0;
    height: 40px;
    padding: 0 6px 0 2px;
    text-align: left;
  }
  .hit:disabled {
    cursor: default;
  }
  .time {
    flex: none;
    width: 38px;
    text-align: right;
    font: 600 12px/1 var(--font);
    color: var(--txt2);
  }
  .bar {
    flex: none;
    width: 3px;
    height: 26px;
    border-radius: 2px;
    background: #2a2a30;
  }
  .main {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-width: 0;
  }
  .ttl {
    font: 600 12.5px/1.2 var(--font);
    color: var(--txt);
  }
  .past .ttl {
    text-decoration: line-through;
  }
  .meta {
    display: block;
    margin-top: 2px;
    font: 400 11.5px/1.2 var(--font);
    color: var(--muted);
  }
  .soon .meta {
    color: var(--blue-rim);
  }
  .live .meta {
    color: #4ade80;
  }
  .loc {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    margin-left: 6px;
    color: var(--dim);
  }
  .join {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    flex: none;
    height: 24px;
    margin-right: 6px;
    padding: 0 10px 0 8px;
    border-radius: 12px;
    background: var(--green-hi);
    color: #fff;
    font: 600 11.5px/1 var(--font);
  }
  .join:hover {
    background: var(--green);
  }
</style>
