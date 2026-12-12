<script lang="ts">
  // The resting notch: clock + what's next by default, or whatever currently
  // owns it — a due reminder, a countdown peeking in (ring + wiggling bell in
  // the last minute), the running timer, or the song (with an optional lyric line).
  import { store, t } from '../lib/state.svelte';
  import { fmtClock, speedParts, fmtTotal } from '../lib/format';
  import { fmtDateTiny, fmtWhen } from '../lib/i18n';
  import { evVars, normHex } from '../lib/evcolor';
  import { contentIn, contentOut, lineIn, slotIn, slotOut, trackIn, trackOut } from '../lib/transitions';
  import { weatherIcon } from '../lib/weather';
  import Icon from '../ui/Icon.svelte';
  import Equalizer from '../ui/Equalizer.svelte';
  import Marquee from '../ui/Marquee.svelte';

  const kind = $derived(store.compactKind);
  const bmin = $derived(store.browserDodged);
  const minimized = $derived(kind === 'tucked' || bmin);
  const p = $derived(store.primary);
  const s = $derived(store.settings);
  const next = $derived(store.faceNext);
  const nextIdx = $derived(store.faceNextIdx);
  const nextTotal = $derived(store.faceNextDay.length);
  /** Snapshot for keyed `{#each}` so an outgoing event keeps its own title & index during `slotOut`. */
  const nextSnap = $derived(next ? { item: next, idx: nextIdx, total: nextTotal } : null);
  // "Sat Dec 5" → weekday + the rest, so the two can be styled apart in the clock widget.
  const dateParts = $derived.by(() => {
    const t = fmtDateTiny(store.lang, store.now);
    const i = t.indexOf(' ');
    return { wd: t.slice(0, i), rest: t.slice(i + 1) };
  });

  const left = $derived(p?.startsAt != null ? p.startsAt - store.now : 0);
  const lastMinute = $derived(kind === 'countdown' && left > 0 && left <= 60_000);
  const R = 10;
  const C = 2 * Math.PI * R;
  const ringOffset = $derived(C * (1 - Math.max(0, Math.min(1, left / 60_000))));
  const wiggle = $derived(`${(0.45 + (left / 60_000) * 0.9).toFixed(2)}s`);
  const urgent = $derived(
    kind === 'due' || (p?.source === 'calendar' && (p.startsAt ?? 0) <= store.now),
  );
  /** A calendar event wears its own colour (icon, time label), as chosen when it was added. */
  const evStyle = $derived(
    p?.source === 'calendar' ? evVars(normHex(typeof p.data?.color === 'string' ? p.data.color : null)) : '',
  );

  const down = $derived(speedParts(store.tick.down));
  const up = $derived(speedParts(store.tick.up));
  const lyric = $derived(kind === 'media' ? store.compactLyric() : null);
  const lyricKey = $derived(lyric === null ? '' : `${store.lyricIndex()}`);
  const lyricMs = $derived(lyric === null ? 0 : store.compactLyricDurationMs());
  const animate = $derived(store.info.visible && !s.reduceMotion);
  const dueMore = $derived(kind === 'due' ? Math.max(0, store.dueList.length - 1) : 0);
  const trackKey = $derived(store.mediaData?.trackKey ?? '');
  /** Which widget the resting notch shows while a song plays without a lyric line. */
  const slot = $derived(kind === 'media' ? store.ambientSlot : 'song');
  const wx = $derived(store.weather);
  // The newest pane is as wide as the notch will be (the others keep the width they had), so while
  // the notch springs to its new width the text is revealed / clipped instead of squeezed.
  let paneEl: HTMLSpanElement | undefined = $state();
  $effect(() => {
    if (paneEl) paneEl.style.width = `${Math.max(0, store.size.w - 52)}px`; // padding 14+16, gap 8, equalizer 14
  });

  $effect(() => {
    if (kind !== 'media' || !s.lyricsEnabled || !s.lyricsInNotch) return;
    return store.useFineClock();
  });

  const timerIcon = $derived(
    store.timer.phase === 'focus' ? 'focus' : store.timer.phase === 'break' || store.timer.phase === 'long' ? 'coffee' : 'timer',
  );
</script>

{#key minimized ? 'mini' : kind === 'idle' ? kind : `${kind}:${p?.id ?? ''}`}
  <div class="cmp {minimized ? 'tucked' : kind}" style={evStyle} in:contentIn={{ delay: 40, duration: 220 }} out:contentOut>
    {#if minimized}
      <span class="tuck-bar" class:hot={bmin && store.pointerInside}></span>
    {:else if kind === 'idle'}
      <span class="side l">
        {#if s.faceLeft === 'clockDate'}
          <b class="num">{fmtClock(store.now)}</b><span class="dim">· {fmtDateTiny(store.lang, store.now)}</span>
        {:else if s.faceLeft === 'clock'}
          <b class="num">{fmtClock(store.now)}</b>
        {:else if s.faceLeft === 'speed'}
          <span class="spd down num">↓ {down[0]} {down[1]}</span><span class="spd up num">↑ {up[0]} {up[1]}</span>
        {:else}
          <span class="num">{t('face.today', { v: fmtTotal(store.tick.todayRecv + store.tick.todaySent) })}</span>
        {/if}
      </span>
      {#if s.faceRight === 'next' && nextSnap}
        <span class="rslot">
          {#each [nextSnap] as cur (cur.item.key)}
            <span class="rpane" in:slotIn={{ delay: 90, duration: 320 }} out:slotOut={{ duration: 200 }}>
              <i
                class="dot"
                style:background={cur.item.kind === 'reminder' ? 'var(--yel)' : (cur.item.color ?? 'var(--blue-rim)')}
              ></i>
              <span class="ellipsis nt">{cur.item.title}</span>
              <span class="num when">{fmtWhen(store.lang, cur.item.at, store.now)}</span>
              {#if cur.total > 1}
                <span class="evidx num">{cur.idx + 1}/{cur.total}</span>
              {/if}
            </span>
          {/each}
        </span>
      {:else if s.faceRight === 'speed'}
        <span class="side r"><span class="spd down num">↓ {down[0]} {down[1]}</span><span class="spd up num">↑ {up[0]} {up[1]}</span></span>
      {:else if s.faceRight === 'today'}
        <span class="side r dim num">{t('face.today', { v: fmtTotal(store.tick.todayRecv + store.tick.todaySent) })}</span>
      {/if}
    {:else if (kind === 'due' || kind === 'countdown') && p}
      <span class="ico {p.source}" class:urgent class:last={lastMinute}>
        {#if lastMinute}
          <svg class="ring" width="26" height="26" viewBox="0 0 26 26" aria-hidden="true">
            <circle cx="13" cy="13" r={R} fill="none" stroke="#3a2f0b" stroke-width="2.4" />
            <circle
              cx="13"
              cy="13"
              r={R}
              fill="none"
              stroke="var(--yel)"
              stroke-width="2.4"
              stroke-linecap="round"
              stroke-dasharray={C}
              stroke-dashoffset={ringOffset}
              transform="rotate(-90 13 13)"
              class="prog"
            />
          </svg>
        {/if}
        <span class="glyph" class:wiggle={lastMinute && animate} style:--wiggle={wiggle}>
          <Icon name={p.source === 'calendar' ? 'calendar' : 'bell'} size={12} stroke={2.2} />
        </span>
      </span>
      <span class="ttl ellipsis">{p.title}</span>
      {#if dueMore}<span class="more num" title={t('rem.moreDue', { n: dueMore })}>+{dueMore}</span>{/if}
      <span class="lbl num {p.source}" class:urgent class:last={lastMinute}>{store.compactLabel(p)}</span>
      {#if p.actions.includes('join')}
        <button type="button" class="join" onclick={() => store.act(p, 'join')}>{t('cal.join')}</button>
      {/if}
    {:else if kind === 'timer' && p}
      <span class="ico timer"><Icon name={timerIcon} size={12} stroke={2.2} /></span>
      <span class="ttl ellipsis">{store.timerLabel()}</span>
      <span class="lbl num tm">{store.compactLabel(p)}</span>
    {:else if kind === 'media' && store.media}
      <!-- The song, or — every so often, when no lyric line is playing — another widget; the
           equalizer stays put so the music is always visible. -->
      <span class="mslot">
        {#key slot}
          <span class="mpane" bind:this={paneEl} in:slotIn out:slotOut>
            {#if slot === 'song'}
              <span class="art">
                {#key trackKey}
                  <span class="art-in" in:trackIn out:trackOut>
                    {#if store.mediaArtUrl}
                      <img src={store.mediaArtUrl} alt="" draggable="false" />
                    {:else}
                      <Icon name="music" size={11} />
                    {/if}
                  </span>
                {/key}
              </span>
              {#if lyric !== null}
                {#key lyricKey}
                  <span class="ttl lyric" in:lineIn>
                    <Marquee text={lyric} active={animate} once durationMs={lyricMs} />
                  </span>
                {/key}
              {:else}
                <!-- A new song slides the old title up and out. -->
                <span class="ttl swap">
                  {#key trackKey}
                    <span class="sw" in:trackIn out:trackOut>
                      <Marquee text={store.media.title} active={store.pointerInside && animate} />
                    </span>
                  {/key}
                </span>
              {/if}
            {:else if slot === 'clock'}
              <span class="ttl ellipsis clk"><b class="num big">{fmtClock(store.now)}</b><i class="sep"></i><span class="wd">{dateParts.wd}</span><span class="dt">{dateParts.rest}</span></span>
            {:else if slot === 'weather' && wx}
              <span class="gl"><Icon name={weatherIcon(wx.code, wx.day)} size={14} stroke={2} /></span>
              <span class="ttl ellipsis">{store.ambientText('weather')}</span>
            {:else if slot === 'agenda' && next}
              <i class="dot" style:background={next.kind === 'reminder' ? 'var(--yel)' : (next.color ?? 'var(--blue-rim)')}></i>
              <span class="ttl ellipsis">{store.ambientText('agenda')}</span>
              {#if nextTotal > 1}
                <span class="evidx num">{nextIdx + 1}/{nextTotal}</span>
              {/if}
            {:else if slot === 'speed'}
              <span class="ttl ellipsis"><span class="spd down num">↓ {down[0]} {down[1]}</span><span class="spd up num">↑ {up[0]} {up[1]}</span></span>
            {:else if slot === 'today'}
              <span class="gl"><Icon name="data" size={13} stroke={2} /></span>
              <span class="ttl ellipsis num">{store.ambientText('today')}</span>
            {/if}
          </span>
        {/key}
      </span>
      {#if store.mediaData?.playing}
        <Equalizer playing={animate} />
      {:else}
        <span class="paused"><Icon name="pause" size={10} /></span>
      {/if}
    {/if}
  </div>
{/key}

<style>
  .cmp {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 0 14px;
    font: 600 12.5px/1 var(--font);
    color: var(--txt);
    white-space: nowrap;
  }
  /* Bottom corners are round (r 14), so content keeps clear of them: 14 px on the left, 16 px on the
     right (the equalizer's bars are narrower than their box). Widths in state.svelte.ts add up from these. */
  .cmp.due,
  .cmp.countdown,
  .cmp.timer {
    padding: 0 14px 0 6px;
    gap: 8px;
  }
  .cmp.media {
    padding: 0 16px 0 14px;
    gap: 8px;
  }
  .cmp.tucked {
    padding: 0;
    justify-content: center;
  }
  .tuck-bar {
    width: 34px;
    height: 2.5px;
    border-radius: 99px;
    background: linear-gradient(90deg, #2dd4bf, #38bdf8);
    opacity: 0.82;
    box-shadow: 0 0 8px rgba(45, 212, 191, 0.55);
    transition:
      width 0.16s var(--ease-out),
      opacity 0.16s,
      box-shadow 0.16s;
  }
  .tuck-bar.hot {
    width: 46px;
    opacity: 1;
    box-shadow: 0 0 10px rgba(56, 189, 248, 0.8);
  }
  .side {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    min-width: 0;
  }
  .side.l {
    flex: none;
  }
  .side.r {
    flex: 0 1 auto;
    justify-content: flex-end;
    overflow: hidden;
  }
  .rslot {
    position: relative;
    flex: 1 1 auto;
    align-self: stretch;
    min-width: 0;
    overflow: hidden;
  }
  .rpane {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 6px;
    min-width: 0;
  }
  .dim {
    color: var(--muted);
    font-weight: 500;
  }
  .dot {
    flex: none;
    width: 6px;
    height: 6px;
    border-radius: 50%;
  }
  .nt {
    flex: 0 1 auto;
    min-width: 0;
    max-width: 150px;
    line-height: 1.4;
  }
  .when {
    flex: none;
    color: var(--txt2);
  }
  .evidx {
    flex: none;
    height: 15px;
    padding: 0 5px;
    border-radius: 7.5px;
    background: rgba(255, 255, 255, 0.09);
    color: var(--txt2);
    font: 600 10px/15px var(--font);
  }
  .spd {
    margin-right: 8px;
  }
  .spd:last-child {
    margin-right: 0;
  }
  .spd.down {
    color: var(--teal);
  }
  .spd.up {
    color: var(--purp);
  }
  .ico {
    position: relative;
    display: grid;
    place-items: center;
    flex: none;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    background: #1b1b20;
    color: var(--txt2);
  }
  .ico.reminder {
    background: var(--yel-fill);
    color: var(--yel);
  }
  .ico.calendar {
    background: var(--ev-halo, #0c2533);
    color: var(--ev-fg, var(--blue-rim));
  }
  .ico.timer {
    background: var(--teal-fill);
    color: var(--teal);
  }
  .ico.urgent {
    animation: ring 1.4s ease-out infinite;
  }
  .ico.reminder.urgent {
    background: var(--yel);
    color: #1c1400;
  }
  .ico.calendar.urgent {
    background: var(--ev, var(--green-hi));
    color: var(--ev-ink, #fff);
    animation: none;
  }
  .ico.last {
    background: transparent;
  }
  .ring {
    position: absolute;
    left: -2px;
    top: -2px;
  }
  .glyph {
    display: grid;
    place-items: center;
  }
  .glyph.wiggle {
    animation: wiggle var(--wiggle) ease-in-out infinite;
    transform-origin: 50% 15%;
  }
  .ttl {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    line-height: 1.4; /* line-height 1 would shave the descenders off in this overflow-hidden box */
  }
  .ttl.swap {
    position: relative;
    align-self: stretch;
  }
  .sw {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
  }
  .more {
    flex: none;
    height: 16px;
    padding: 0 5px;
    border-radius: 8px;
    background: #3b2e08;
    color: var(--yel);
    font: 700 10.5px/16px var(--font);
  }
  /* Ticks once a second: a 1 s linear transition makes the ring glide. */
  .prog {
    transition: stroke-dashoffset 1s linear;
  }
  .lyric {
    color: #e9e9ee;
    font-weight: 500;
  }
  .lbl {
    flex: none;
    color: var(--txt2);
  }
  .lbl.reminder.urgent,
  .lbl.last {
    color: var(--yel);
  }
  .lbl.calendar {
    color: var(--ev-fg, var(--blue-rim));
  }
  .lbl.calendar.urgent {
    color: var(--ev-fg, #4ade80);
  }
  .lbl.tm {
    color: var(--teal);
  }
  .join {
    flex: none;
    height: 20px;
    padding: 0 9px;
    border-radius: 10px;
    background: var(--green-hi);
    color: #fff;
    font: 600 11px/1 var(--font);
  }
  .join:hover {
    background: #15803d;
  }
  /* The part of the media notch that swaps (song / other widgets); the equalizer stays. */
  .mslot {
    position: relative;
    flex: 1;
    align-self: stretch;
    min-width: 0;
    overflow: hidden;
  }
  .mpane {
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    /* The base line-height of 1 clips descenders (g, j, p, y) in the overflow-hidden title boxes. */
    line-height: 1.4;
  }
  /* Clock widget: big tabular time, hairline divider, weekday in teal caps, date in soft grey. */
  .clk {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .clk .big {
    font: 700 14.5px/1.3 var(--font);
    letter-spacing: 0.01em;
  }
  .clk .sep {
    flex: none;
    width: 1px;
    height: 13px;
    border-radius: 1px;
    background: linear-gradient(180deg, transparent, var(--teal), transparent);
    opacity: 0.7;
  }
  .clk .wd {
    flex: none;
    color: var(--teal);
    font: 700 10px/1.3 var(--font);
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  .clk .dt {
    margin-left: -3px;
    color: var(--txt2);
    font: 500 12px/1.3 var(--font);
  }
  .gl {
    display: grid;
    place-items: center;
    flex: none;
    width: 18px;
    color: var(--txt2);
  }
  .art {
    display: grid;
    place-items: center;
    flex: none;
    width: 18px;
    height: 18px;
    border-radius: 5px;
    overflow: hidden;
    background: linear-gradient(135deg, #0f2a27, #221632);
    color: var(--txt2);
  }
  .art {
    position: relative;
  }
  .art-in {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
  }
  .art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .paused {
    flex: none;
    color: var(--muted);
  }
  @keyframes wiggle {
    0%,
    100% {
      transform: rotate(0deg);
    }
    20% {
      transform: rotate(-16deg);
    }
    40% {
      transform: rotate(13deg);
    }
    60% {
      transform: rotate(-9deg);
    }
    80% {
      transform: rotate(5deg);
    }
  }
</style>
