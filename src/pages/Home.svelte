<script lang="ts">
  // Beranda: big clock + date + weather, what's next (reminders + events,
  // Join for meetings), recent notifications, the running timer and a mini
  // player — like a phone's lock screen.
  import { store, t } from '../lib/state.svelte';
  import { fmtClock, fmtSpan, fmtTimer, startOfDay } from '../lib/format';
  import { addDays, eventEnd, nextEvent } from '../lib/agenda';
  import { evVars } from '../lib/evcolor';
  import {
    FULL_ASPECT,
    HEADER_ASPECT,
    autoContrast,
    freezeFirstFrame,
    sampleImageLuma,
  } from '../lib/homebg';
  import { fmtDue, fmtDuration, fmtLongDate, fmtWhen, googleErrorText } from '../lib/i18n';
  import type { IconName } from '../lib/icons';
  import { weatherIcon, weatherLabel } from '../lib/weather';
  import Icon from '../ui/Icon.svelte';
  import GCal from '../ui/GCal.svelte';
  import GoogleG from '../ui/GoogleG.svelte';
  import IconButton from '../ui/IconButton.svelte';
  import { fade } from 'svelte/transition';
  import { noticeOut } from '../lib/transitions';

  const long = $derived(fmtLongDate(store.lang, store.now));
  const m = $derived(store.media);
  const md = $derived(store.mediaData);
  const timer = $derived(store.timer);
  const w = $derived(store.weather);
  const notices = $derived(store.notices.slice(0, 8));
  // "Clear all" lets the rows leave one after another, top to bottom; a single ✕ leaves at once.
  const STAGGER = 55;
  let clearing = $state(false);
  let clearCount = $state(0);
  function clearAll() {
    clearCount = notices.length;
    clearing = true;
    store.clearNotices();
    setTimeout(() => (clearing = false), STAGGER * 9 + 500);
  }
  // Up next + notifications share ONE scroll area in the middle. Header, clock, timer and
  // player never shrink, so however much is going on, nothing gets pushed out of the notch.
  const NEXT_CAP = 3;
  const items = $derived(store.nextItems);
  let showAllNext = $state(false);
  const shownItems = $derived(showAllNext ? items : items.slice(0, NEXT_CAP));
  const hiddenNext = $derived(Math.max(0, items.length - NEXT_CAP));

  // Agenda quick access, merged into the date: what is left of today, one tap to the Agenda page.
  const hasAgenda = $derived(store.google.connected || store.hasIcal);
  const agendaOn = $derived(hasAgenda && store.settings.calendarEnabled);
  const todayEvents = $derived.by(() => {
    const end = addDays(startOfDay(store.now), 1);
    return store.allEvents.filter((e) => !e.holiday && eventEnd(e) > store.now && e.start < end);
  });
  const upNext = $derived(nextEvent(todayEvents, store.now));
  const agendaText = $derived.by(() => {
    if (!todayEvents.length) return t('home.agendaNone');
    const n = t('cal.eventsN', { n: todayEvents.length });
    if (!upNext) return n;
    return `${n} · ${upNext.start <= store.now ? t('home.agendaNow') : t('home.agendaNext', { t: fmtClock(upNext.start) })}`;
  });
  const agendaDots = $derived(todayEvents.slice(0, 3).map((e) => e.color ?? 'var(--blue-rim)'));

  // System notification quick pill right under the agenda pill: 1 tap to the Notifications page.
  const notifOn = $derived(store.settings.sysNotifEnabled);
  const snAllowed = $derived(store.sysnotif.access === 'allowed');
  const snCount = $derived(snAllowed ? store.sysnotif.items.length : 0);
  const snImpCount = $derived(snAllowed ? store.sysnotif.items.filter((i) => i.important).length : 0);
  const notifText = $derived(
    !snAllowed ? t('home.notifLocked') : snCount === 0 ? t('home.notifNone') : t('home.notifN', { n: snCount }),
  );

  /** Straight into the Google sign-in; without a client ID (own build) Settings explains. */
  function connectFromHome() {
    if (store.google.configured) void store.connectGoogle();
    else store.enterSettings('general');
  }

  const NOTICE_ICON: Record<string, IconName> = {
    reminder: 'bell',
    calendar: 'calendar',
    tasks: 'task',
    timer: 'timer',
    speed: 'bolt',
    google: 'google',
    media: 'music',
    sysnotif: 'inbox',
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
    const span = fmtSpan(i.at, i.end ?? i.at);
    if (i.at <= now) return `${t('home.event')} · ${t('cal.now')} · ${span}`;
    const left = i.at - now;
    const rel = left < 6 * 3_600_000 ? ` · ${t('rem.in', { d: fmtDuration(store.lang, left) })}` : '';
    return `${t('home.event')} · ${left < 6 * 3_600_000 ? span : fmtWhen(store.lang, i.at, now)}${rel}`;
  }

  /** Join shows from a few minutes before until the end. */
  const canJoin = (i: (typeof items)[number]) =>
    !!i.joinUrl &&
    store.now >= i.at - store.settings.joinLeadMinutes * 60_000 &&
    store.now < Math.max(i.end ?? i.at, i.at + 60_000);

  // Optional Home background photo / animated GIF (Settings → Look) with automatic contrast.
  const bg = $derived(store.homeBg);
  const bgScope = $derived(store.settings.homeBgScope);
  const hasBanner = $derived(!!bg && bgScope === 'header');
  const hasFull = $derived(!!bg && bgScope === 'full');
  const bgX = $derived(store.settings.homeBgX);
  const bgY = $derived(store.settings.homeBgY);
  const bgZoom = $derived(store.settings.homeBgZoom);
  let bgLuma = $state(0.45);
  let frozenGif = $state<string | null>(null);
  let frozenFor = '';
  let bgImg: HTMLImageElement | undefined = $state();
  const ac = $derived(autoContrast(bgLuma));
  const bgSrc = $derived(
    bg && bg.mime === 'image/gif' && store.settings.reduceMotion && frozenGif && frozenFor === bg.dataUrl
      ? frozenGif
      : (bg?.dataUrl ?? ''),
  );

  function updateBgMetrics() {
    const el = bgImg;
    if (!bg || !el || !el.complete || !el.naturalWidth) return;
    bgLuma = sampleImageLuma(el, bgX, bgY, bgZoom, bgScope === 'full' ? FULL_ASPECT : HEADER_ASPECT);
    if (bg.mime === 'image/gif' && store.settings.reduceMotion && frozenFor !== bg.dataUrl) {
      frozenGif = freezeFirstFrame(el);
      frozenFor = bg.dataUrl;
    }
  }

  $effect(() => {
    const cur = bg;
    void bgScope;
    void bgX;
    void bgY;
    void bgZoom;
    if (!cur) {
      frozenGif = null;
      frozenFor = '';
      return;
    }
    if (!store.settings.reduceMotion) {
      frozenGif = null;
      frozenFor = '';
    }
    updateBgMetrics();
  });
</script>

<div
  class="page"
  class:has-bg={!!bg}
  class:has-full={hasFull}
  style:--bg-dim={ac.dim}
  style:--bg-top={ac.top}
  style:--card-a={ac.card}
>
  {#if hasFull && bg}
    <div class="bg-layer full" aria-hidden="true">
      <img
        bind:this={bgImg}
        src={bgSrc}
        alt=""
        draggable="false"
        style:object-position="{bgX}% {bgY}%"
        style:transform="scale({bgZoom})"
        style:transform-origin="{bgX}% {bgY}%"
        onload={updateBgMetrics}
      />
      <span class="bg-scrim full"></span>
    </div>
  {/if}

  <div class="hero" class:themed={hasBanner}>
    {#if hasBanner && bg}
      <div class="bg-layer" aria-hidden="true">
        <img
          bind:this={bgImg}
          src={bgSrc}
          alt=""
          draggable="false"
          style:object-position="{bgX}% {bgY}%"
          style:transform="scale({bgZoom})"
          style:transform-origin="{bgX}% {bgY}%"
          onload={updateBgMetrics}
        />
        <span class="bg-scrim"></span>
      </div>
    {/if}

    <header class="ph">
      <span class="pt">{t('page.home')}</span>
      <span class="hbtns">
        <IconButton icon="sync" title={t('home.refresh')} size={26} spin={store.refreshing} onclick={() => store.refreshAll()} />
        <IconButton icon="gear" title={t('btn.settings')} size={26} onclick={() => store.enterSettings()} />
        <!-- Quit sits in plain sight (also in the tray and Settings). -->
        <IconButton icon="power" title={t('set.quit')} size={26} danger onclick={() => store.askQuit()} />
      </span>
    </header>

    <div class="clock">
      <span class="big num">{fmtClock(store.now)}</span>
      <span class="date">
        {long.weekday}<br />{long.date}
        {#if agendaOn}
          <button type="button" class="agp" title={t('home.agendaOpen')} aria-label="{t('home.agendaOpen')}: {agendaText}" onclick={() => store.goPage('calendar')}>
            {#if store.google.connected}<GCal size={12} />{:else}<Icon name="calendar" size={12} stroke={2.3} />{/if}
            <span class="num">{agendaText}</span>
            {#if agendaDots.length}
              <span class="agd" aria-hidden="true">{#each agendaDots as c, i (i)}<i style:background={c}></i>{/each}</span>
            {/if}
            <Icon name="chevron" size={10} stroke={2.6} />
          </button>
        {:else if !store.google.connected && (store.settings.calendarEnabled || store.settings.tasksEnabled)}
          <!-- Not signed in (new user): the way in is right here, no need to dig through Settings. -->
          <span class="cnrow">
            <button
              type="button"
              class="agp cn"
              disabled={store.google.connecting}
              title={store.google.error ? googleErrorText(store.lang, store.google.error) : t('home.connectHint')}
              aria-label={t('home.connectHint')}
              onclick={connectFromHome}
            >
              <span class="gplate" aria-hidden="true"><GoogleG size={11} /></span>
              <span>{store.google.connecting ? t('set.connecting') : t('home.connect')}</span>
              {#if !store.google.connecting}<Icon name="chevron" size={10} stroke={2.6} />{/if}
            </button>
            {#if store.google.connecting}
              <button type="button" class="agp cn x" onclick={() => store.cancelConnectGoogle()}>{t('g.cancel')}</button>
            {/if}
          </span>
        {/if}
        {#if notifOn}
          <button
            type="button"
            class="agp np"
            class:has={snCount > 0 && snImpCount === 0}
            class:imp={snImpCount > 0}
            title={t('home.notifOpen')}
            aria-label="{t('home.notifOpen')}: {notifText}{snImpCount > 0 ? ` · ★ ${snImpCount}` : ''}"
            onclick={() => store.goPage('notifications')}
          >
            <Icon name="inbox" size={11} stroke={2.3} />
            <span class="num">{notifText}</span>
            {#if snImpCount > 0}
              <span class="npstar num">· <Icon name="starFill" size={9} />{snImpCount}</span>
            {/if}
            <Icon name="chevron" size={10} stroke={2.6} />
          </button>
        {/if}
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
  </div>

  <div class="mid scroll">
  <div class="sec">
    <span class="sh">
      <span class="tag">{t('home.next')}{#if hiddenNext > 0} · <span class="num">{items.length}</span>{/if}</span>
      {#if hiddenNext > 0 && showAllNext}
        <button type="button" class="clear more-top" onclick={() => (showAllNext = false)}>
          {t('cal.less')}
        </button>
      {/if}
    </span>
    {#each shownItems as i (i.key)}
      <div class="item">
        <button
          type="button"
          class="row"
          onclick={() => store.goPage(i.kind === 'reminder' ? 'reminders' : 'calendar')}
        >
          <span
            class="dot"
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
          <button type="button" class="btn-grad join" onclick={() => i.joinUrl && store.joinMeeting(i.joinUrl)}>
            <Icon name="video" size={12} stroke={2.2} />{t('cal.join')}
          </button>
        {/if}
      </div>
    {:else}
      <div class="none t-small">{t('home.nothing')}</div>
    {/each}
    {#if hiddenNext > 0 && !showAllNext}
      <button type="button" class="more-pill" onclick={() => (showAllNext = true)}>
        {t('cal.more', { n: hiddenNext })}
      </button>
    {/if}
  </div>

  {#if notices.length}
    <div class="sec">
      <span class="sh" out:fade|global={{ duration: 160, delay: clearing ? Math.max(0, clearCount - 1) * STAGGER + 260 : 0 }}>
        <span class="tag">{t('notif.title')}</span>
        <span class="sh-acts">
          {#if notifOn}
            <button type="button" class="clear seeall" onclick={() => store.goPage('notifications')}>
              {t('home.notifAll')}<Icon name="chevron" size={9} stroke={2.6} />
            </button>
          {/if}
          <button type="button" class="clear" onclick={clearAll}>{t('notif.clear')}</button>
        </span>
      </span>
      {#each notices as n, i (n.id)}
        <div class="item" out:noticeOut|global={{ delay: clearing ? i * STAGGER : 0 }}>
          <button type="button" class="row nrow" onclick={() => store.openNotice(n)}>
            <span class="ni {n.source}" style={n.source === 'calendar' ? evVars(n.color) : ''}><Icon name={NOTICE_ICON[n.source] ?? 'bell'} size={12} stroke={2.2} /></span>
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
  </div>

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
  .hero {
    display: flex;
    flex-direction: column;
    gap: 12px;
    flex: none;
  }
  .hero.themed {
    position: relative;
    overflow: hidden;
    margin: -16px -22px -10px;
    padding: 16px 22px 26px;
  }
  .hero.themed > :not(.bg-layer),
  .page.has-full > :not(.bg-layer) {
    position: relative;
    z-index: 1;
  }
  .page.has-full {
    position: relative;
    overflow: hidden;
  }
  .bg-layer {
    position: absolute;
    inset: 0;
    z-index: 0;
    overflow: hidden;
    pointer-events: none;
  }
  .bg-layer img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .bg-scrim {
    position: absolute;
    inset: 0;
    background: linear-gradient(
      to bottom,
      rgba(0, 0, 0, var(--bg-top, 0.5)) 0%,
      rgba(0, 0, 0, var(--bg-dim, 0.4)) 44%,
      rgba(0, 0, 0, min(0.96, calc(var(--bg-dim, 0.4) + 0.26))) 76%,
      #000 100%
    );
  }
  .bg-scrim.full {
    background: linear-gradient(
      to bottom,
      rgba(0, 0, 0, var(--bg-top, 0.5)) 0%,
      rgba(0, 0, 0, var(--bg-dim, 0.4)) 32%,
      rgba(0, 0, 0, min(0.9, calc(var(--bg-dim, 0.4) + 0.16))) 72%,
      rgba(0, 0, 0, 0.94) 94%,
      #000 100%
    );
  }

  /* Automatic readability lift whenever a custom Home photo / GIF is active. */
  .has-bg .pt {
    color: rgba(255, 255, 255, 0.9);
    text-shadow: 0 1px 8px rgba(0, 0, 0, 0.88);
  }
  .has-bg .big {
    color: #fff;
    text-shadow:
      0 2px 14px rgba(0, 0, 0, 0.82),
      0 1px 2px rgba(0, 0, 0, 0.9);
  }
  .has-bg .date,
  .has-bg .wx {
    color: rgba(244, 244, 245, 0.9);
    text-shadow: 0 1px 9px rgba(0, 0, 0, 0.92);
  }
  .has-bg .hbtns :global(button:not(.danger)) {
    background: rgba(8, 8, 12, 0.48);
    backdrop-filter: blur(8px);
  }
  .has-bg .hbtns :global(button:not(.danger):hover) {
    background: rgba(24, 24, 30, 0.72);
  }
  .has-bg .hbtns :global(button.danger) {
    background: rgba(64, 14, 18, 0.62);
    backdrop-filter: blur(8px);
  }
  .has-bg .agp {
    background: rgba(6, 32, 29, 0.66);
    box-shadow:
      inset 0 0 0 1px rgba(45, 212, 191, 0.44),
      0 2px 10px rgba(0, 0, 0, 0.36);
    backdrop-filter: blur(10px);
  }
  .has-bg .agp:hover {
    background: rgba(10, 48, 43, 0.78);
  }
  .has-bg .agp.cn {
    background: rgba(12, 26, 54, 0.7);
    box-shadow:
      inset 0 0 0 1px rgba(96, 165, 250, 0.46),
      0 2px 10px rgba(0, 0, 0, 0.36);
  }
  .has-bg .agp.np {
    background: rgba(10, 10, 14, 0.62);
    box-shadow:
      inset 0 0 0 1px rgba(255, 255, 255, 0.2),
      0 2px 10px rgba(0, 0, 0, 0.36);
    color: rgba(244, 244, 245, 0.9);
  }
  .has-bg .agp.np.has {
    background: rgba(8, 28, 42, 0.68);
    box-shadow:
      inset 0 0 0 1px rgba(56, 189, 248, 0.44),
      0 2px 10px rgba(0, 0, 0, 0.36);
    color: #e0f2fe;
  }
  .has-bg .agp.np.imp {
    background: rgba(34, 26, 6, 0.72);
    box-shadow:
      inset 0 0 0 1px rgba(250, 204, 21, 0.46),
      0 2px 10px rgba(0, 0, 0, 0.36);
    color: #fef08a;
  }

  /* Frosted glass cards for Full Home background mode. */
  .has-full .item,
  .has-full .mini,
  .has-full .more-pill {
    background: rgba(10, 10, 14, var(--card-a, 0.72));
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.1);
    backdrop-filter: blur(12px);
  }
  .has-full .row:hover,
  .has-full button.mini:hover,
  .has-full .more-pill:hover {
    background: rgba(24, 24, 32, min(0.92, calc(var(--card-a, 0.72) + 0.12)));
  }
  .has-full .tag,
  .has-full .clear,
  .has-full .none {
    color: rgba(244, 244, 245, 0.74);
    text-shadow: 0 1px 6px rgba(0, 0, 0, 0.92);
  }
  .has-full .seeall {
    color: #5eead4;
  }
  .has-full .nx:hover {
    background: rgba(255, 255, 255, 0.14);
  }

  .clock {
    display: flex;
    align-items: center;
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
  .agp {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 24px;
    margin: 5px 0 0 auto;
    padding: 0 8px 0 9px;
    border-radius: 12px;
    background: rgba(45, 212, 191, 0.12);
    box-shadow: inset 0 0 0 1px rgba(45, 212, 191, 0.28);
    color: #99f6e4;
    font: 600 11.5px/1 var(--font);
    white-space: nowrap;
    transition:
      background 0.16s,
      transform 0.16s cubic-bezier(0.3, 0.7, 0.4, 1.4);
  }
  .cnrow {
    display: flex;
    justify-content: flex-end;
    gap: 6px;
    margin-top: 5px;
  }
  .cnrow .agp {
    margin: 0;
  }
  .gplate {
    display: grid;
    place-items: center;
    flex: none;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: #fff;
  }
  .agp.cn.x {
    padding: 0 10px;
    background: transparent;
    color: var(--txt2);
  }
  .agp.cn {
    background: rgba(66, 133, 244, 0.14);
    box-shadow: inset 0 0 0 1px rgba(66, 133, 244, 0.34);
    color: #bfd4ff;
  }
  .agp.cn:hover:not(:disabled) {
    background: rgba(66, 133, 244, 0.24);
  }
  .agp.cn:disabled {
    opacity: 0.75;
    cursor: default;
  }
  .agp.np {
    margin-top: 4px;
    background: rgba(255, 255, 255, 0.055);
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.12);
    color: var(--txt2);
  }
  .agp.np:hover {
    background: rgba(255, 255, 255, 0.11);
    color: var(--txt);
  }
  .agp.np.has {
    background: rgba(56, 189, 248, 0.12);
    box-shadow: inset 0 0 0 1px rgba(56, 189, 248, 0.28);
    color: #bae6fd;
  }
  .agp.np.has:hover {
    background: rgba(56, 189, 248, 0.21);
  }
  .agp.np.imp {
    background: rgba(250, 204, 21, 0.13);
    box-shadow: inset 0 0 0 1px rgba(250, 204, 21, 0.34);
    color: #fde68a;
  }
  .agp.np.imp:hover {
    background: rgba(250, 204, 21, 0.22);
  }
  .npstar {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    color: var(--yel);
  }
  .agp:hover {
    background: rgba(45, 212, 191, 0.2);
  }
  .agp:active {
    transform: scale(0.97);
  }
  .agp > :global(svg:last-child) {
    color: var(--muted);
  }
  .agd {
    display: flex;
    gap: 3px;
  }
  .agd i {
    width: 5px;
    height: 5px;
    border-radius: 50%;
  }
  .sec {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }
  .sec .tag {
    padding: 2px 2px 0;
  }
  /* As tall as its content; when the notch is full it shrinks (and scrolls) instead of
     leaving empty space behind after notifications are cleared. */
  .mid {
    display: flex;
    flex-direction: column;
    gap: 12px;
    flex: 0 1 auto;
    min-height: 0;
    padding-right: 3px;
    /* Cleared rows slide out to the right: no sideways scrollbar while they do. */
    overflow-x: hidden;
  }
  .mid .item {
    flex: none;
  }
  .clock,
  .ph,
  .mini {
    flex: none;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 6px;
    border-radius: 13px;
    background: var(--surface);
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
    background: var(--surface-hi);
  }
  .dot {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: 50%;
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
    margin-right: 8px;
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
    border-radius: 13px;
    background: var(--surface);
    text-align: left;
  }
  button.mini:hover {
    background: var(--surface-hi);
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
  .sh-acts {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }
  .clear {
    padding: 2px 4px;
    font: 500 11px/1 var(--font);
    color: var(--dim);
  }
  .clear:hover {
    color: var(--txt2);
  }
  .seeall {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    color: var(--teal);
  }
  .seeall:hover {
    color: #99f6e4;
  }
  .more-top {
    color: var(--txt2);
  }
  .more-top:hover {
    color: var(--txt);
  }
  .more-pill {
    align-self: flex-start;
    height: 22px;
    margin-top: 1px;
    padding: 0 10px;
    border-radius: 11px;
    background: var(--surface);
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.08);
    font: 600 11px/1 var(--font);
    color: var(--txt2);
    transition:
      background 0.14s,
      color 0.14s;
  }
  .more-pill:hover {
    background: var(--surface-hi);
    color: var(--txt);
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
    background: var(--ev-halo, #0b2233);
    color: var(--ev-fg, var(--blue-rim));
  }
  .ni.timer,
  .ni.sysnotif {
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
