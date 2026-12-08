<script lang="ts">
  // "Up next": the running / soonest event of today with a countdown ring and Join.
  import { store, t } from '../../lib/state.svelte';
  import { fmtSpan } from '../../lib/format';
  import { eventEnd } from '../../lib/agenda';
  import { evVars } from '../../lib/evcolor';
  import type { CalEvent } from '../../lib/types';
  import Icon from '../../ui/Icon.svelte';

  interface Props {
    ev: CalEvent;
  }

  let { ev }: Props = $props();

  const R = 21;
  const C = 2 * Math.PI * R;

  const now = $derived(store.now);
  const endAt = $derived(eventEnd(ev));
  const live = $derived(ev.start <= now);
  const left = $derived(Math.max(0, ev.start - now));
  const mins = $derived(Math.max(1, Math.ceil(left / 60_000)));
  // Ring = what is left of the hour before the start, or of the event itself while it runs.
  const frac = $derived(
    live
      ? ev.end > ev.start
        ? Math.max(0, Math.min(1, (ev.end - now) / (ev.end - ev.start)))
        : 0
      : Math.min(1, left / 3_600_000),
  );
  const big = $derived(live ? '' : mins < 60 ? String(mins) : String(Math.round(mins / 60)));
  const unit = $derived(live ? t('cal.now') : mins < 60 ? t('cal.unitMin') : t('cal.unitHour'));
  const join = $derived(
    store.settings.joinButton &&
      !!ev.joinUrl &&
      now >= ev.start - store.settings.joinLeadMinutes * 60_000 &&
      now < endAt,
  );
</script>

<div class="next" style={evVars(ev.color)}>
  <div class="ring" aria-hidden="true">
    <svg width="52" height="52" viewBox="0 0 52 52">
      <circle cx="26" cy="26" r={R} class="track" />
      <circle cx="26" cy="26" r={R} class="arc" stroke-dasharray="{C * frac} {C}" />
    </svg>
    <span class="lbl">
      {#if big}<b class="num">{big}</b>{/if}<small>{unit}</small>
    </span>
  </div>
  <button type="button" class="main" disabled={!ev.link} onclick={() => ev.link && store.openUrl(ev.link)}>
    <span class="tag up">{t('cal.upNext')}</span>
    <span class="ttl ellipsis">{ev.title}</span>
    <span class="meta ellipsis num">
      {fmtSpan(ev.start, ev.end)}{#if ev.location && !ev.joinUrl}<span class="loc"><Icon name="pin" size={10} stroke={2.4} />{ev.location}</span>{:else if ev.category && !ev.joinUrl}<span class="cat">· {ev.category}</span>{/if}
    </span>
  </button>
  {#if join && ev.joinUrl}
    <button type="button" class="btn-grad join" onclick={() => ev.joinUrl && store.joinMeeting(ev.joinUrl)}>
      <Icon name="video" size={13} stroke={2.3} />{t('cal.join')}
    </button>
  {/if}
</div>

<style>
  .next {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px 10px 10px;
    border-radius: 18px;
    background: linear-gradient(
      135deg,
      color-mix(in srgb, var(--ev, #2dd4bf) 16%, transparent),
      color-mix(in srgb, var(--ev, #38bdf8) 6%, transparent)
    );
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--ev, #2dd4bf) 32%, transparent);
  }
  .ring {
    position: relative;
    flex: none;
    width: 52px;
    height: 52px;
  }
  svg {
    display: block;
    transform: rotate(-90deg);
  }
  .track {
    fill: none;
    stroke: rgba(255, 255, 255, 0.1);
    stroke-width: 4.5;
  }
  .arc {
    fill: none;
    stroke: var(--ev, var(--teal));
    stroke-width: 4.5;
    stroke-linecap: round;
  }
  .lbl {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    line-height: 1;
  }
  .lbl b {
    font: 700 16px/1 var(--font);
    color: var(--txt);
  }
  .lbl small {
    margin-top: 2px;
    font: 600 9.5px/1 var(--font);
    color: var(--txt2);
  }
  .main {
    display: flex;
    flex-direction: column;
    gap: 3px;
    flex: 1;
    min-width: 0;
    text-align: left;
  }
  .main:disabled {
    cursor: default;
  }
  .up {
    color: var(--ev-fg, #5eead4);
  }
  .ttl {
    font: 700 14px/1.2 var(--font);
    color: var(--txt);
  }
  .meta {
    font: 400 11.5px/1.2 var(--font);
    color: var(--txt2);
  }
  .loc {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    margin-left: 6px;
    color: var(--muted);
  }
  .cat {
    margin-left: 5px;
    color: var(--muted);
  }
  .join {
    height: 30px;
    padding: 0 13px 0 11px;
    border-radius: 15px;
    font-size: 12.5px;
  }
</style>
