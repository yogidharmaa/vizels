<script lang="ts">
  // Now playing, compact: 64 px art; title, artist · app and the seek bar next
  // to it; controls centred with a small volume on the right; optional lyrics.
  import { onDestroy } from 'svelte';
  import { store, t } from '../lib/state.svelte';
  import { fmtMinSec } from '../lib/format';
  import { lineIn } from '../lib/transitions';
  import Icon from '../ui/Icon.svelte';
  import Marquee from '../ui/Marquee.svelte';

  const m = $derived(store.media);
  const d = $derived(store.mediaData);
  const s = $derived(store.settings);
  const ly = $derived(store.lyrics);
  const showLyrics = $derived(s.lyricsEnabled && !!d);
  const synced = $derived(store.lyricLines.length > 0);

  let hover = $state(false);

  // ---- seek
  let seekEl: HTMLDivElement | undefined = $state();
  let dragPos = $state<number | null>(null);
  let dragging = false;
  const pos = $derived(dragPos ?? store.mediaPos(synced && showLyrics ? store.fine : store.now));
  const pct = $derived(d && d.durationMs ? (pos / d.durationMs) * 100 : 0);

  function ratioAt(e: PointerEvent): number {
    const r = seekEl?.getBoundingClientRect();
    if (!r || r.width <= 0) return 0;
    return Math.max(0, Math.min(1, (e.clientX - r.left) / r.width));
  }
  // Press, slide while holding, release = seek. A plain click jumps there.
  function seekDown(e: PointerEvent) {
    if (e.button !== 0 || !d?.canSeek || !d.durationMs) return;
    e.preventDefault();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    dragging = true;
    store.hold(true);
    dragPos = ratioAt(e) * d.durationMs;
  }
  function seekMove(e: PointerEvent) {
    if (!dragging || !d) return;
    // Released somewhere we didn't hear about: finish here.
    if (!(e.buttons & 1)) {
      seekUp();
      return;
    }
    dragPos = ratioAt(e) * d.durationMs;
  }
  function seekUp() {
    if (!dragging) return;
    dragging = false;
    store.hold(false);
    if (dragPos === null) return;
    store.mediaControl('seek', Math.round(dragPos));
    const keep = dragPos;
    // Keep the thumb where it was dropped until the app reports the new position.
    setTimeout(() => {
      if (!dragging && dragPos === keep) dragPos = null;
    }, 1200);
  }

  // ---- volume
  // The slider follows your hand; the app's reported volume only takes over
  // again a moment after you let go (it lags behind by a poll).
  let vol = $state(0.5);
  let volDrag = $state(false);
  let volHoldUntil = 0;
  $effect(() => {
    const v = d?.volume;
    if (v != null && !volDrag && Date.now() > volHoldUntil) vol = v;
  });
  function onVol(e: Event) {
    vol = Number((e.currentTarget as HTMLInputElement).value);
    volHoldUntil = Date.now() + 1500;
    store.setVolume(vol);
  }
  function volStart() {
    if (volDrag) return;
    volDrag = true;
    store.hold(true);
  }
  function volEnd() {
    if (!volDrag) return;
    volDrag = false;
    volHoldUntil = Date.now() + 1500;
    store.hold(false);
  }

  // Folded away mid-drag: let go of the notch.
  onDestroy(() => {
    if (dragging) store.hold(false);
    if (volDrag) store.hold(false);
  });

  $effect(() => {
    if (!showLyrics || !synced) return;
    return store.useFineClock();
  });

  const repeatOn = $derived(!!d?.repeat && d.repeat !== 'none');
  const srcName = $derived(ly.source === 'local' ? t('src.local') : 'LRCLIB');
  const offsetSec = $derived((s.lyricsOffsetMs / 1000).toFixed(1).replace('.', store.lang === 'id' ? ',' : '.'));
</script>

<div class="page media" onpointerenter={() => (hover = true)} onpointerleave={() => (hover = false)}>
  {#if m && d}
    <div class="top">
      <div class="art" class:playing={d.playing}>
        {#if store.mediaArtUrl}
          <img src={store.mediaArtUrl} alt="" draggable="false" />
        {:else}
          <Icon name="music" size={22} stroke={1.8} />
        {/if}
      </div>
      <div class="info">
        <span class="ttl"><Marquee text={m.title} active={hover && !s.reduceMotion} /></span>
        <span class="sub ellipsis">{m.subtitle ?? ''}{m.subtitle && d.app ? ' · ' : ''}<span class="app">{d.app}</span></span>
        {#if d.durationMs > 0}
          <div class="seek num">
            <span>{fmtMinSec(pos)}</span>
            <div
              class="track"
              class:can={d.canSeek}
              data-nodrag
              bind:this={seekEl}
              role="slider"
              tabindex="-1"
              aria-label={t('media.seek')}
              aria-valuemin={0}
              aria-valuemax={d.durationMs}
              aria-valuenow={Math.round(pos)}
              onpointerdown={seekDown}
              onpointermove={seekMove}
              onpointerup={seekUp}
              onpointercancel={seekUp}
              onlostpointercapture={seekUp}
            >
              <i class="fill" style:width="{pct}%"></i>
              {#if d.canSeek}<i class="thumb" style:left="{pct}%"></i>{/if}
            </div>
            <span>-{fmtMinSec(d.durationMs - pos)}</span>
          </div>
        {/if}
      </div>
    </div>

    <div class="ctl">
      <div class="cl">
        <button
          type="button"
          class="chip"
          class:on={s.lyricsEnabled}
          title={t('media.lyrics')}
          onclick={() => store.toggleLyrics()}
        >
          <Icon name="lyrics" size={12} stroke={2.2} />{t('media.lyrics')}
        </button>
      </div>
      <div class="btns">
        <button
          type="button"
          class="mb sm"
          class:on={!!d.shuffle}
          disabled={!d.canShuffle}
          title={t('media.shuffle')}
          aria-label={t('media.shuffle')}
          onclick={() => store.mediaControl('shuffle')}
        >
          <Icon name="shuffle" size={14} stroke={2.2} />{#if d.shuffle}<i class="pip"></i>{/if}
        </button>
        <button type="button" class="mb" title={t('media.prev')} aria-label={t('media.prev')} onclick={() => store.mediaControl('prev')}>
          <Icon name="prev" size={15} />
        </button>
        <button type="button" class="mb play" title={t('media.toggle')} aria-label={t('media.toggle')} onclick={() => store.mediaControl('toggle')}>
          <Icon name={d.playing ? 'pause' : 'play'} size={14} />
        </button>
        <button type="button" class="mb" title={t('media.next')} aria-label={t('media.next')} onclick={() => store.mediaControl('next')}>
          <Icon name="next" size={15} />
        </button>
        <button
          type="button"
          class="mb sm"
          class:on={repeatOn}
          disabled={!d.canRepeat}
          title={d.repeat === 'track' ? t('media.repeatOne') : t('media.repeat')}
          aria-label={t('media.repeat')}
          onclick={() => store.mediaControl('repeat')}
        >
          <Icon name="repeat" size={14} stroke={2.2} />{#if d.repeat === 'track'}<b class="one">1</b>{:else if repeatOn}<i class="pip"></i>{/if}
        </button>
      </div>
      <div class="vol">
        {#if d.volume != null}
          <Icon name={vol <= 0.001 ? 'volumeOff' : 'volume'} size={13} stroke={2} />
          <input
            type="range"
            min="0"
            max="1"
            step="0.01"
            value={vol}
            title="{Math.round(vol * 100)}%"
            aria-label={t('media.volume')}
            style:--v="{vol * 100}%"
            oninput={onVol}
            onpointerdown={volStart}
            onpointerup={volEnd}
            onpointercancel={volEnd}
            onlostpointercapture={volEnd}
            onchange={volEnd}
          />
          <span class="pct num" class:show={volDrag}>{Math.round(vol * 100)}%</span>
        {/if}
      </div>
    </div>

    {#if store.lyricsAsk}
      <div class="consent">
        <div class="ct">
          <span class="t-body-b">{t('lyr.consentTitle')}</span>
          <span class="t-small">{t('lyr.consentMsg')}</span>
        </div>
        <div class="cb">
          <button type="button" class="btn" onclick={() => store.acceptLyrics(false)}>{t('lyr.later')}</button>
          <button type="button" class="btn ok" onclick={() => store.acceptLyrics(true)}>{t('lyr.enable')}</button>
        </div>
      </div>
    {:else if showLyrics}
      <div class="lyr">
        {#if ly.status === 'loading'}
          <span class="lmsg">{t('lyr.loading')}</span>
        {:else if ly.status === 'error'}
          <span class="lmsg">{t('lyr.error')}</span>
        {:else if ly.status === 'found' && synced}
          {#key store.lyricIndex()}
            <span class="ln dim ellipsis" in:lineIn>{store.lyricAt(-1) ?? ''}</span>
            <span class="ln cur" in:lineIn>{store.lyricAt(0) ?? ''}</span>
            <span class="ln dim ellipsis" in:lineIn>{store.lyricAt(1) ?? ''}</span>
          {/key}
        {:else if ly.status === 'found' && ly.instrumental && !ly.plain}
          <span class="lmsg">♪ {t('lyr.instrumental')}</span>
        {:else if ly.status === 'found' && ly.plain}
          <div class="plain scroll">{ly.plain}</div>
        {:else}
          <span class="lmsg">{t('lyr.none')}</span>
        {/if}
      </div>
      {#if ly.status === 'found'}
        <div class="lfoot">
          {#if synced}
            <span class="offs">
              <button type="button" class="ob" title={t('lyr.offset')} onclick={() => store.nudgeLyrics(-500)}>−0,5</button>
              <span class="num ov">{offsetSec} s</span>
              <button type="button" class="ob" title={t('lyr.offset')} onclick={() => store.nudgeLyrics(500)}>+0,5</button>
            </span>
          {:else}
            <span class="t-small dimtxt">{t('lyr.plain')}</span>
          {/if}
          <span class="credit">{t('lyr.credit', { src: srcName })}</span>
        </div>
      {/if}
    {/if}
  {:else}
    <div class="empty-box">
      <span class="empty-ic"><Icon name="music" size={17} /></span>
      <div class="t-body-b">{s.mediaEnabled ? t('media.nothing') : t('media.disabled')}</div>
      <div class="t-small">{t('media.hint')}</div>
    </div>
  {/if}
</div>

<style>
  .media {
    padding-top: 14px;
    gap: 10px;
  }
  .top {
    display: flex;
    gap: 12px;
    align-items: center;
  }
  .art {
    display: grid;
    place-items: center;
    flex: none;
    width: 64px;
    height: 64px;
    border-radius: 12px;
    overflow: hidden;
    background: linear-gradient(135deg, #0f2a27, #221632);
    color: var(--txt2);
    transform: scale(0.95);
    transition: transform 0.45s cubic-bezier(0.3, 0.7, 0.3, 1.2);
  }
  .art.playing {
    transform: scale(1);
  }
  .art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .info {
    display: flex;
    flex-direction: column;
    gap: 2px;
    flex: 1;
    min-width: 0;
  }
  .ttl {
    font: 700 14px/1.25 var(--font-display);
    color: var(--txt);
    min-width: 0;
  }
  .sub {
    font: 400 12px/1.3 var(--font);
    color: var(--txt2);
  }
  .app {
    color: var(--dim);
  }
  .seek {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 6px;
    font: 600 10.5px/1 var(--font);
    color: var(--muted);
  }
  .track {
    position: relative;
    flex: 1;
    height: 4px;
    border-radius: 2px;
    background: #26262d;
    touch-action: none;
  }
  .track.can {
    cursor: pointer;
  }
  .track.can::before {
    content: '';
    position: absolute;
    inset: -6px 0;
  }
  .fill {
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
    border-radius: 2px;
    background: var(--txt);
  }
  .thumb {
    position: absolute;
    top: 50%;
    width: 10px;
    height: 10px;
    margin: -5px 0 0 -5px;
    border-radius: 50%;
    background: #fff;
    opacity: 0;
    transition: opacity 0.16s;
  }
  .track:hover .thumb {
    opacity: 1;
  }
  .ctl {
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
    gap: 8px;
  }
  .cl {
    display: flex;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 24px;
    padding: 0 9px 0 7px;
    border-radius: 12px;
    background: #141418;
    box-shadow: inset 0 0 0 1px #26262c;
    color: var(--muted);
    font: 600 11px/1 var(--font);
  }
  .chip:hover {
    color: var(--txt2);
  }
  .chip.on {
    color: var(--teal);
    background: var(--teal-fill);
    box-shadow: inset 0 0 0 1px #1e4a44;
  }
  .btns {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .mb {
    position: relative;
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 50%;
    color: var(--txt);
    transition:
      background 0.16s,
      color 0.16s,
      transform 0.16s cubic-bezier(0.3, 0.7, 0.4, 1.4);
  }
  .mb.sm {
    width: 28px;
    height: 28px;
    color: var(--muted);
  }
  .mb.on {
    color: var(--teal);
  }
  .mb:hover:not(:disabled) {
    background: var(--btn-hi);
  }
  .mb:active:not(:disabled) {
    transform: scale(0.88);
  }
  .mb:disabled {
    opacity: 0.3;
    cursor: default;
  }
  .mb.play {
    width: 34px;
    height: 34px;
    background: var(--txt);
    color: #000;
  }
  .mb.play:hover {
    background: #fff;
  }
  .pip {
    position: absolute;
    bottom: 1px;
    left: 50%;
    width: 3px;
    height: 3px;
    margin-left: -1.5px;
    border-radius: 50%;
    background: currentColor;
  }
  .one {
    position: absolute;
    right: 3px;
    top: 3px;
    font: 700 8px/1 var(--font);
  }
  .vol {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 6px;
    color: var(--txt2);
  }
  .vol input {
    width: 60px;
    height: 12px;
    margin: 0;
    background: transparent;
    -webkit-appearance: none;
    appearance: none;
    cursor: pointer;
  }
  .vol input::-webkit-slider-runnable-track {
    height: 3px;
    border-radius: 2px;
    background: linear-gradient(90deg, var(--txt2) var(--v), #26262d var(--v));
  }
  .vol input::-webkit-slider-thumb {
    -webkit-appearance: none;
    width: 9px;
    height: 9px;
    margin-top: -3px;
    border-radius: 50%;
    background: #e4e4e7;
    opacity: 0;
    transition: opacity 0.16s;
  }
  .vol:hover input::-webkit-slider-thumb {
    opacity: 1;
  }
  .pct {
    position: absolute;
    right: 0;
    bottom: 18px;
    padding: 2px 5px;
    border-radius: 5px;
    background: #1f1f25;
    font: 600 10px/1 var(--font);
    color: var(--txt);
    opacity: 0;
    pointer-events: none;
    transition: opacity 0.12s;
  }
  .vol:hover .pct,
  .pct.show {
    opacity: 1;
  }
  .consent {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    border-radius: 12px;
    background: #0e0e11;
    box-shadow: inset 0 0 0 1px #22222a;
  }
  .ct {
    display: flex;
    flex-direction: column;
    gap: 2px;
    flex: 1;
    min-width: 0;
  }
  .cb {
    display: flex;
    gap: 6px;
    flex: none;
  }
  .lyr {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 3px;
    min-height: 58px;
    justify-content: center;
    text-align: center;
  }
  .ln {
    max-width: 100%;
    font: 500 12px/1.3 var(--font);
  }
  .ln.dim {
    color: var(--dim);
  }
  .ln.cur {
    font: 600 14px/1.3 var(--font);
    color: var(--txt);
  }
  .lmsg {
    font: 400 12px/1.3 var(--font);
    color: var(--muted);
  }
  .plain {
    max-height: 96px;
    width: 100%;
    white-space: pre-line;
    font: 400 12px/1.45 var(--font);
    color: var(--txt2);
  }
  .lfoot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-top: -4px;
  }
  .offs {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .ob {
    height: 20px;
    padding: 0 6px;
    border-radius: 6px;
    background: #141418;
    color: var(--txt2);
    font: 600 10.5px/1 var(--font);
  }
  .ob:hover {
    color: var(--txt);
  }
  .ov {
    min-width: 34px;
    text-align: center;
    font: 600 10.5px/1 var(--font);
    color: var(--muted);
  }
  .credit,
  .dimtxt {
    font: 400 10.5px/1 var(--font);
    color: var(--dim);
  }
</style>
