<script lang="ts">
  // Beranda: big clock + date + weather, what's next (reminders + events,
  // Join for meetings), recent notifications, the running timer and a mini
  // player — like a phone's lock screen.
  import { store, t } from '../lib/state.svelte';
  import { fmtClock, fmtTimer } from '../lib/format';
  import { fmtDue, fmtDuration, fmtLongDate, fmtWhen } from '../lib/i18n';
  import type { IconName } from '../lib/icons';
  import { weatherIcon, weatherLabel } from '../lib/weather';
  import Icon from '../ui/Icon.svelte';
  import IconButton from '../ui/IconButton.svelte';

  const long = $derived(fmtLongDate(store.lang, store.now));
  const items = $derived(store.nextItems.slice(0, 2));
  const m = $derived(store.media);
  const md = $derived(store.mediaData);
  const timer = $derived(store.timer);
  const w = $derived(store.weather);
  const notices = $derived(store.notices.slice(0, 3));

  const NOTICE_ICON: Record<string, IconName> = {
    reminder: 'bell',
    calendar: 'calendar',
    tasks: 'task',
    timer: 'timer',
    speed: 'bolt',
    google: 'google',
    media: 'music',
  };

  function ago(at: number): string {
    const d = store.now - at;
    if (d < 60_000) return t('notif.justNow');
    if (d < 3_600_000) return t('notif.minAgo', { n: Math.floor(d / 60_000) });
    if (d < 86_400_000) return t('notif.hourAgo', { n: Math.floor(d / 3_600_000) });
    return fmtWhen(store.lang, at, store.now);
  }

  function meta(i: (typeof items)[number]): string {
    const now = store.now;
    if (i.kind === 'reminder') return `${t('home.reminder')} · ${fmtDue(store.lang, i.at, now)}`;
    const span = `${fmtClock(i.at)}–${fmtClock(i.end ?? i.at)}`;
    if (i.at <= now) return `${t('home.event')} · ${t('cal.now')} · ${span}`;
    const left = i.at - now;
    const rel = left < 6 * 3_600_000 ? ` · ${t('rem.in', { d: fmtDuration(store.lang, left) })}` : '';
    return `${t('home.event')} · ${left < 6 * 3_600_000 ? span : fmtWhen(store.lang, i.at, now)}${rel}`;
  }

  /** Join shows from a few minutes before until the end. */
  const canJoin = (i: (typeof items)[number]) =>
    !!i.joinUrl && store.now >= i.at - store.settings.joinLeadMinutes * 60_000 && store.now < (i.end ?? i.at);
</script>

<div class="page">
  <header class="ph">
    <span class="pt">{t('page.home')}</span>
    <span class="hbtns">
      <IconButton icon="gear" title={t('btn.settings')} size={26} onclick={() => store.enterSettings()} />
      <!-- Quit sits in plain sight (also in the tray and Settings). -->
      <IconButton icon="power" title={t('set.quit')} size={26} danger onclick={() => store.askQuit()} />
    </span>
  </header>

  <div class="clock">
    <span class="big num">{fmtClock(store.now)}</span>
    <span class="date">
      {long.weekday}<br />{long.date}
      {#if w}
        <span
          class="wx"
          title={`${weatherLabel(w.code, store.lang)} · ${w.max}° / ${w.min}° · ${t('wx.rain', { n: w.rain })} · ${t(`wx.src.${w.source}`)}`}
        >
          <Icon name={weatherIcon(w.code, w.day)} size={14} stroke={2} />
          <b class="num">{w.temp}°</b>
          <span class="ellipsis"
            >{weatherLabel(w.code, store.lang)} · {w.place || t('wx.here')}{w.source === 'city' ? '' : ` · ${t('wx.auto')}`}</span
          >
        </span>
      {/if}
    </span>
  </div>

  <div class="sec">
    <span class="tag">{t('home.next')}</span>
    {#each items as i (i.key)}
      <div class="item">
        <button
          type="button"
          class="row"
          onclick={() => store.goPage(i.kind === 'reminder' ? 'reminders' : 'calendar')}
        >
          <span
            class="bar"
            style:background={i.kind === 'reminder' ? 'var(--yel)' : (i.color ?? 'var(--blue-rim)')}
          ></span>
          <span class="main">
            <span class="ttl ellipsis">{i.title}</span>
            <span class="meta ellipsis" class:ev={i.kind === 'event'}>{meta(i)}</span>
          </span>
          {#if i.files}
            <span class="files"><Icon name="clip" size={11} stroke={2.4} />{i.files}</span>
          {/if}
        </button>
        {#if canJoin(i) && i.joinUrl}
          <button type="button" class="join" onclick={() => i.joinUrl && store.joinMeeting(i.joinUrl)}>
            <Icon name="video" size={12} stroke={2.2} />{t('cal.join')}
          </button>
        {/if}
      </div>
    {:else}
      <div class="none t-small">{t('home.nothing')}</div>
    {/each}
  </div>

  {#if notices.length}
    <div class="sec">
      <span class="sh">
        <span class="tag">{t('notif.title')}</span>
        <button type="button" class="clear" onclick={() => store.clearNotices()}>{t('notif.clear')}</button>
      </span>
      {#each notices as n (n.id)}
        <div class="item">
          <button type="button" class="row nrow" onclick={() => store.openNotice(n)}>
            <span class="ni {n.source}"><Icon name={NOTICE_ICON[n.source] ?? 'bell'} size={12} stroke={2.2} /></span>
            <span class="ttl ellipsis">{n.title}</span>
            <span class="when">{ago(n.at)}</span>
            {#if n.link}<Icon name="ext" size={11} stroke={2.2} />{/if}
          </button>
          <button
            type="button"
            class="nx"
            title={t('notif.dismiss')}
            aria-label={t('notif.dismiss')}
            onclick={() => store.dismissNotice(n.id)}><Icon name="close" size={10} stroke={2.6} /></button
          >
        </div>
      {/each}
    </div>
  {/if}

  {#if timer.active}
    <button type="button" class="mini" onclick={() => store.goPage('timer')}>
      <span class="mi tm"><Icon name={timer.phase === 'focus' ? 'focus' : timer.phase === 'timer' ? 'timer' : 'coffee'} size={14} stroke={2.2} /></span>
      <span class="main">
        <span class="ttl">{store.timerLabel()}</span>
        <span class="meta">{timer.running ? '' : t('timer.paused')}</span>
      </span>
      <span class="tv num">{fmtTimer(store.timerLeft())}</span>
    </button>
  {/if}

  {#if m && md}
    <div class="mini player">
      <button type="button" class="art" aria-label={t('page.media')} onclick={() => store.goPage('media')}>
        {#if store.mediaArtUrl}
          <img src={store.mediaArtUrl} alt="" draggable="false" />
        {:else}
          <Icon name="music" size={14} />
        {/if}
      </button>
      <button type="button" class="main as-btn" onclick={() => store.goPage('media')}>
        <span class="ttl ellipsis">{m.title}</span>
        <span class="meta ellipsis">{m.subtitle ?? ''}{m.subtitle && md.app ? ' · ' : ''}{md.app}</span>
      </button>
      <button
        type="button"
        class="pp"
        title={t('media.toggle')}
        aria-label={t('media.toggle')}
        onclick={() => store.mediaControl('toggle')}
      >
        <Icon name={md.playing ? 'pause' : 'play'} size={13} />
      </button>
    </div>
  {/if}
</div>

<style>
  .clock {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    padding: 0 2px;
  }
  .big {
    font: 700 42px/1 var(--font-display);
    letter-spacing: -0.02em;
    color: var(--txt);
  }
  .date {
    padding-bottom: 3px;
    text-align: right;
    font: 400 12.5px/1.35 var(--font);
    color: var(--txt2);
  }
  .sec {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }
  .sec .tag {
    padding: 2px 2px 0;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 6px;
    border-radius: 12px;
    background: #111115;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 10px;
    flex: 1;
    min-width: 0;
    padding: 8px 10px;
    text-align: left;
    border-radius: 12px;
  }
  .row:hover {
    background: #16161a;
  }
  .bar {
    flex: none;
    width: 3px;
    height: 26px;
    border-radius: 2px;
  }
  .main {
    display: flex;
    flex-direction: column;
    gap: 1px;
    flex: 1;
    min-width: 0;
    text-align: left;
  }
  .ttl {
    font: 600 13px/1.25 var(--font);
    color: var(--txt);
  }
  .meta {
    font: 400 11.5px/1.25 var(--font);
    color: var(--txt2);
  }
  .meta.ev {
    color: var(--blue-rim);
  }
  .files {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    flex: none;
    font: 600 11.5px/1 var(--font);
    color: var(--txt2);
  }
  .join {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    flex: none;
    height: 26px;
    margin-right: 8px;
    padding: 0 10px 0 8px;
    border-radius: 13px;
    background: var(--green-hi);
    color: #fff;
    font: 600 12px/1 var(--font);
  }
  .join:hover {
    background: var(--green);
  }
  .none {
    padding: 6px 2px 2px;
    color: var(--dim);
  }
  .mini {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 8px;
    border-radius: 12px;
    background: #111115;
    text-align: left;
  }
  button.mini:hover {
    background: #16161a;
  }
  .mi {
    display: grid;
    place-items: center;
    flex: none;
    width: 30px;
    height: 30px;
    border-radius: 8px;
  }
  .mi.tm {
    background: var(--teal-fill);
    color: var(--teal);
  }
  .tv {
    flex: none;
    font: 600 14px/1 var(--font);
    color: var(--teal);
    padding-right: 4px;
  }
  .art {
    display: grid;
    place-items: center;
    flex: none;
    width: 30px;
    height: 30px;
    border-radius: 7px;
    overflow: hidden;
    background: linear-gradient(135deg, #0f2a27, #221632);
    color: var(--txt2);
  }
  .art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .as-btn {
    cursor: pointer;
  }
  .pp {
    display: grid;
    place-items: center;
    flex: none;
    width: 30px;
    height: 30px;
    border-radius: 50%;
    background: var(--txt);
    color: #000;
  }
  .pp:hover {
    background: #fff;
  }
  .hbtns {
    display: flex;
    align-items: center;
    gap: 2px;
  }
  .wx {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 5px;
    max-width: 250px;
    margin-top: 4px;
    color: var(--txt2);
    font: 400 11.5px/1.2 var(--font);
  }
  .wx b {
    font-weight: 700;
    color: var(--txt);
  }
  .sh {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .clear {
    padding: 2px 4px;
    font: 500 11px/1 var(--font);
    color: var(--dim);
  }
  .clear:hover {
    color: var(--txt2);
  }
  .nrow {
    align-items: center;
    gap: 9px;
    padding: 6px 10px;
  }
  .ni {
    display: grid;
    place-items: center;
    flex: none;
    width: 22px;
    height: 22px;
    border-radius: 7px;
    background: #17171c;
    color: var(--txt2);
  }
  .ni.reminder {
    background: #2a2208;
    color: var(--yel);
  }
  .ni.calendar,
  .ni.tasks {
    background: #0b2233;
    color: var(--blue-rim);
  }
  .ni.timer {
    background: var(--teal-fill);
    color: var(--teal);
  }
  .nrow .ttl {
    flex: 1;
    min-width: 0;
  }
  .when {
    flex: none;
    font: 400 11px/1 var(--font);
    color: var(--dim);
  }
  .nx {
    display: grid;
    place-items: center;
    flex: none;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    color: var(--dim);
  }
  .nx:hover {
    background: #1c1c21;
    color: var(--txt);
  }
</style>
