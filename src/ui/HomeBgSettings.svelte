<script lang="ts">
  // Settings → Look: optional custom Home photo / animated GIF theme with
  // non-destructive drag-crop, zoom, Banner / Full toggle, size guide, and
  // live automatic contrast preview before applying.
  import { onDestroy } from 'svelte';
  import { errText, store, t } from '../lib/state.svelte';
  import { fmtClock } from '../lib/format';
  import { fmtLongDate } from '../lib/i18n';
  import {
    FULL_ASPECT,
    HEADER_ASPECT,
    autoContrast,
    clampPan,
    clampZoom,
    dragToPan,
    fmtBgSize,
    sampleImageLuma,
  } from '../lib/homebg';
  import type { HomeBgPayload, HomeBgScope } from '../lib/types';
  import Icon from './Icon.svelte';
  import Segmented from './Segmented.svelte';

  const scopeOpts: { value: HomeBgScope; label: string }[] = $derived([
    { value: 'header', label: t('bg.scopeHeader') },
    { value: 'full', label: t('bg.scopeFull') },
  ]);

  let editing = $state(false);
  let staged = $state.raw<HomeBgPayload | null>(null);
  let scope = $state<HomeBgScope>('header');
  let x = $state(50);
  let y = $state(50);
  let zoom = $state(1);
  let luma = $state(0.45);
  let natW = $state(0);
  let natH = $state(0);
  let dragging = $state(false);
  let busy = $state(false);
  let err = $state('');
  let note = $state('');
  let confirmClear = $state(false);
  let noteTimer: ReturnType<typeof setTimeout> | undefined;
  let clearTimer: ReturnType<typeof setTimeout> | undefined;
  let heldDraft = false;

  let stageEl: HTMLDivElement | undefined = $state();
  let previewImg: HTMLImageElement | undefined = $state();

  const saved = $derived(store.homeBg);
  const activeImg = $derived(staged ?? saved);
  const isGif = $derived(activeImg?.mime === 'image/gif');
  const ac = $derived(autoContrast(luma));
  const aspect = $derived(scope === 'full' ? FULL_ASPECT : HEADER_ASPECT);
  const long = $derived(fmtLongDate(store.lang, store.now));

  function setDraft(on: boolean) {
    if (on === heldDraft) return;
    heldDraft = on;
    store.draft(on);
  }
  $effect(() => {
    setDraft(editing);
  });
  onDestroy(() => {
    clearTimeout(noteTimer);
    clearTimeout(clearTimer);
    if (staged) store.discardHomeBgStaging();
    setDraft(false);
  });

  function flashNote(msg: string) {
    clearTimeout(noteTimer);
    note = msg;
    noteTimer = setTimeout(() => (note = ''), 2400);
  }

  function mapError(e: unknown): string {
    const code = errText(e);
    if (code === 'too_large') return t('bg.errLarge');
    if (code === 'bad_format') return t('bg.errFormat');
    return t('bg.errGeneric');
  }

  function resample() {
    const el = previewImg;
    if (!el || !el.complete || !el.naturalWidth) return;
    natW = el.naturalWidth;
    natH = el.naturalHeight;
    luma = sampleImageLuma(el, x, y, zoom, aspect);
  }

  $effect(() => {
    void activeImg?.dataUrl;
    void scope;
    void x;
    void y;
    void zoom;
    if (!dragging) resample();
  });

  async function pick() {
    err = '';
    confirmClear = false;
    try {
      const picked = await store.pickHomeBg();
      if (!picked) return;
      staged = picked;
      if (!editing) {
        scope = store.settings.homeBgScope;
      }
      x = 50;
      y = 50;
      zoom = 1;
      natW = 0;
      natH = 0;
      editing = true;
    } catch (e) {
      err = mapError(e);
    }
  }

  function openAdjust() {
    if (!saved) return;
    err = '';
    confirmClear = false;
    staged = null;
    scope = store.settings.homeBgScope;
    x = clampPan(store.settings.homeBgX);
    y = clampPan(store.settings.homeBgY);
    zoom = clampZoom(store.settings.homeBgZoom);
    editing = true;
  }

  function cancelEdit() {
    if (staged) {
      store.discardHomeBgStaging();
      staged = null;
    }
    editing = false;
    err = '';
  }

  function resetCrop() {
    x = 50;
    y = 50;
    zoom = 1;
  }

  async function apply() {
    if (!activeImg || busy) return;
    busy = true;
    err = '';
    try {
      const commitFile = staged !== null;
      const ok = await store.applyHomeBg(
        { scope, x: clampPan(x), y: clampPan(y), zoom: clampZoom(zoom) },
        commitFile,
      );
      if (ok) {
        staged = null;
        editing = false;
        flashNote(t('bg.applied'));
      }
    } catch (e) {
      err = mapError(e);
    } finally {
      busy = false;
    }
  }

  async function remove() {
    if (!confirmClear) {
      confirmClear = true;
      clearTimeout(clearTimer);
      clearTimer = setTimeout(() => (confirmClear = false), 3000);
      return;
    }
    confirmClear = false;
    busy = true;
    err = '';
    try {
      await store.clearHomeBg();
      staged = null;
      editing = false;
      flashNote(t('bg.removed'));
    } finally {
      busy = false;
    }
  }

  // Pointer drag inside preview stage (non-destructive crop pan).
  let dragStart: { px: number; py: number; sx: number; sy: number } | null = null;
  let lastSampleAt = 0;

  function onStageDown(e: PointerEvent) {
    if (e.button !== 0 || !stageEl) return;
    e.preventDefault();
    e.stopPropagation();
    stageEl.setPointerCapture(e.pointerId);
    dragging = true;
    dragStart = { px: e.clientX, py: e.clientY, sx: x, sy: y };
  }

  function onStageMove(e: PointerEvent) {
    if (!dragging || !dragStart || !stageEl) return;
    const rect = stageEl.getBoundingClientRect();
    const iw = natW || rect.width;
    const ih = natH || rect.height;
    const next = dragToPan(
      dragStart.sx,
      dragStart.sy,
      e.clientX - dragStart.px,
      e.clientY - dragStart.py,
      rect.width,
      rect.height,
      iw,
      ih,
      zoom,
    );
    x = next.x;
    y = next.y;
    const now = performance.now();
    if (now - lastSampleAt > 120) {
      lastSampleAt = now;
      resample();
    }
  }

  function onStageUp(e: PointerEvent) {
    if (!dragging) return;
    dragging = false;
    dragStart = null;
    try {
      stageEl?.releasePointerCapture(e.pointerId);
    } catch {
      /* ignore if already released */
    }
    resample();
  }

  function onStageKey(e: KeyboardEvent) {
    const step = e.shiftKey ? 10 : 3;
    if (e.key === 'ArrowLeft') {
      e.preventDefault();
      x = clampPan(x - step);
    } else if (e.key === 'ArrowRight') {
      e.preventDefault();
      x = clampPan(x + step);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      y = clampPan(y - step);
    } else if (e.key === 'ArrowDown') {
      e.preventDefault();
      y = clampPan(y + step);
    }
  }

  const toneText = $derived(
    ac.tone === 'dark' ? t('bg.toneDark') : ac.tone === 'bright' ? t('bg.toneBright') : t('bg.toneMid'),
  );
</script>

<section class="card hbg" data-nodrag>
  {#if editing && activeImg}
    <div class="toprow">
      <Segmented options={scopeOpts} bind:value={scope} width={96} />
      <span class="meta ellipsis num">
        {#if natW && natH}{natW}×{natH} · {/if}{fmtBgSize(activeImg.bytes)}{#if isGif} · GIF{/if}
      </span>
    </div>

    <div class="guide">{scope === 'full' ? t('bg.guideFull') : t('bg.guideHeader')}</div>

    <!-- Live mini-Home preview (exact fade-to-black & auto-contrast) -->
    <div class="pframe" class:full={scope === 'full'}>
      <div
        bind:this={stageEl}
        class="pstage"
        class:full={scope === 'full'}
        class:drag={dragging}
        style:--bg-dim={ac.dim}
        style:--bg-top={ac.top}
        style:--card-a={ac.card}
        role="slider"
        tabindex="0"
        aria-label={t('bg.dragHint')}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={Math.round(y)}
        aria-valuetext="{Math.round(x)}%, {Math.round(y)}%"
        onpointerdown={onStageDown}
        onpointermove={onStageMove}
        onpointerup={onStageUp}
        onpointercancel={onStageUp}
        onkeydown={onStageKey}
      >
        <img
          bind:this={previewImg}
          src={activeImg.dataUrl}
          alt=""
          draggable="false"
          style:object-position="{x}% {y}%"
          style:transform="scale({zoom})"
          style:transform-origin="{x}% {y}%"
          onload={resample}
        />
        <div class="pscrim" class:full={scope === 'full'} aria-hidden="true"></div>

        <!-- Mock Home overlay so user sees exact readability before Apply -->
        <div class="pmock" aria-hidden="true">
          <div class="pm-ph">
            <span>{t('page.home')}</span>
            <span class="pm-btns"><i></i><i></i><i class="rd"></i></span>
          </div>
          <div class="pm-clk">
            <span class="pm-big num">{fmtClock(store.now)}</span>
            <span class="pm-date">
              {long.weekday}<br />{long.date}
              <span class="pm-pill tl">2 · 23:59</span>
              <span class="pm-pill am">★ 1 notif</span>
            </span>
          </div>
          {#if scope === 'full'}
            <div class="pm-list">
              <span class="pm-tag">{t('home.next')}</span>
              <span class="pm-card"><i></i><span></span></span>
              <span class="pm-card"><i class="b"></i><span class="sh"></span></span>
            </div>
          {/if}
        </div>

        <span class="phint" class:hide={dragging}>{t('bg.dragHint')}</span>
      </div>

      {#if scope === 'header'}
        <!-- Dark bottom peek showing the seamless fade into pure black before UP NEXT -->
        <div class="ppeek" aria-hidden="true">
          <span class="pm-tag">{t('home.next')}</span>
          <span class="pm-card solid"><i></i><span></span></span>
        </div>
      {/if}
    </div>

    <div class="zrow">
      <span class="zlbl">{t('bg.zoom')}</span>
      <input
        class="zrng"
        type="range"
        min="1"
        max="2.5"
        step="0.02"
        aria-label={t('bg.zoom')}
        bind:value={zoom}
      />
      <span class="zval num">{zoom.toFixed(1)}×</span>
      <button type="button" class="linkbtn" onclick={resetCrop}>{t('bg.reset')}</button>
    </div>

    <div class="tone">
      <i class="tdot {ac.tone}"></i>
      <span>{toneText}</span>
    </div>
    {#if isGif && store.sform.reduceMotion}
      <div class="calm-note">{t('bg.calmNote')}</div>
    {/if}

    <div class="acts">
      <button type="button" class="btn" disabled={busy} onclick={cancelEdit}>{t('bg.cancel')}</button>
      <button type="button" class="btn" disabled={busy} onclick={() => void pick()}>{t('bg.change')}</button>
      <span class="sp"></span>
      <button type="button" class="btn ok" disabled={busy} onclick={() => void apply()}>
        <Icon name="check" size={12} stroke={2.6} />{t('bg.apply')}
      </button>
    </div>
  {:else if saved}
    <div class="sum">
      <button type="button" class="thumb" title={t('bg.adjust')} onclick={openAdjust}>
        <img
          src={saved.dataUrl}
          alt=""
          draggable="false"
          style:object-position="{store.settings.homeBgX}% {store.settings.homeBgY}%"
          style:transform="scale({store.settings.homeBgZoom})"
          style:transform-origin="{store.settings.homeBgX}% {store.settings.homeBgY}%"
        />
        <span class="tscrim"></span>
        {#if saved.mime === 'image/gif'}<span class="gbadge">GIF</span>{/if}
      </button>
      <div class="sinfo">
        <div class="sname ellipsis">{saved.fileName}</div>
        <div class="smeta num">
          {store.settings.homeBgScope === 'full' ? t('bg.scopeFull') : t('bg.scopeHeader')} · {fmtBgSize(saved.bytes)}
        </div>
        <div class="sacts">
          <button type="button" class="btn sm" onclick={openAdjust}>{t('bg.adjust')}</button>
          <button type="button" class="btn sm" onclick={() => void pick()}>{t('bg.change')}</button>
          <button
            type="button"
            class="btn sm"
            class:soft-danger={confirmClear}
            disabled={busy}
            onclick={() => void remove()}
          >
            {confirmClear ? t('bg.sure') : t('bg.remove')}
          </button>
        </div>
      </div>
    </div>
    <div class="guide">{t('bg.guide')}</div>
  {:else}
    <div class="empty-bg">
      <span class="eic"><Icon name="image" size={17} stroke={2} /></span>
      <div class="etxt">
        <div class="t-small">{t('bg.desc')}</div>
        <div class="guide">{t('bg.guide')}</div>
      </div>
      <button type="button" class="btn" onclick={() => void pick()}>
        <Icon name="image" size={12} stroke={2.2} />{t('bg.pick')}
      </button>
    </div>
  {/if}

  {#if err}
    <div class="msg err">{err}</div>
  {:else if note}
    <div class="msg ok">{note}</div>
  {/if}
</section>

<style>
  .hbg {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 11px 12px;
  }
  .empty-bg {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .eic {
    display: grid;
    place-items: center;
    flex: none;
    width: 34px;
    height: 34px;
    border-radius: 10px;
    background: var(--surface-hi);
    color: var(--teal);
  }
  .etxt {
    display: flex;
    flex-direction: column;
    gap: 3px;
    flex: 1;
    min-width: 0;
  }
  .guide {
    font: 400 10.5px/1.3 var(--font);
    color: var(--dim);
  }
  .sum {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .thumb {
    position: relative;
    flex: none;
    width: 106px;
    height: 58px;
    border-radius: 11px;
    overflow: hidden;
    background: #000;
    box-shadow: inset 0 0 0 1px #2c2c34;
  }
  .thumb img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .tscrim {
    position: absolute;
    inset: 0;
    background: linear-gradient(to bottom, rgba(0, 0, 0, 0.15), rgba(0, 0, 0, 0.55));
    pointer-events: none;
  }
  .gbadge {
    position: absolute;
    right: 4px;
    bottom: 4px;
    padding: 1px 4px;
    border-radius: 4px;
    background: rgba(0, 0, 0, 0.72);
    color: var(--teal);
    font: 700 8.5px/1.2 var(--font);
    letter-spacing: 0.04em;
  }
  .sinfo {
    display: flex;
    flex-direction: column;
    gap: 3px;
    flex: 1;
    min-width: 0;
  }
  .sname {
    font: 600 12px/1.2 var(--font);
    color: var(--txt);
  }
  .smeta {
    font: 400 10.5px/1.2 var(--font);
    color: var(--muted);
  }
  .sacts {
    display: flex;
    align-items: center;
    gap: 5px;
    margin-top: 3px;
  }
  .btn.sm {
    height: 23px;
    padding: 0 9px;
    font-size: 11px;
  }

  /* Live interactive crop preview */
  .toprow {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .meta {
    font: 400 10.5px/1 var(--font);
    color: var(--muted);
    text-align: right;
  }
  .pframe {
    border-radius: 14px;
    overflow: hidden;
    background: #000;
    box-shadow:
      0 0 0 1px rgba(45, 212, 191, 0.28),
      0 6px 18px rgba(0, 0, 0, 0.45);
  }
  .pstage {
    position: relative;
    width: 100%;
    aspect-ratio: 440 / 182;
    overflow: hidden;
    cursor: grab;
    touch-action: none;
    background: #000;
    outline: none;
  }
  .pstage.full {
    aspect-ratio: 440 / 286;
  }
  .pstage.drag {
    cursor: grabbing;
  }
  .pstage:focus-visible {
    box-shadow: inset 0 0 0 2px var(--teal);
  }
  .pstage img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
    pointer-events: none;
  }
  .pscrim {
    position: absolute;
    inset: 0;
    pointer-events: none;
    background: linear-gradient(
      to bottom,
      rgba(0, 0, 0, var(--bg-top)) 0%,
      rgba(0, 0, 0, var(--bg-dim)) 44%,
      rgba(0, 0, 0, min(0.96, calc(var(--bg-dim) + 0.26))) 76%,
      #000 100%
    );
  }
  .pscrim.full {
    background: linear-gradient(
      to bottom,
      rgba(0, 0, 0, var(--bg-top)) 0%,
      rgba(0, 0, 0, var(--bg-dim)) 34%,
      rgba(0, 0, 0, min(0.9, calc(var(--bg-dim) + 0.16))) 74%,
      rgba(0, 0, 0, 0.94) 94%,
      #000 100%
    );
  }
  .pmock {
    position: relative;
    z-index: 1;
    display: flex;
    flex-direction: column;
    gap: 8px;
    height: 100%;
    padding: 11px 16px 12px;
    pointer-events: none;
  }
  .pm-ph {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font: 600 10px/1 var(--font);
    color: rgba(255, 255, 255, 0.88);
    text-shadow: 0 1px 6px rgba(0, 0, 0, 0.9);
  }
  .pm-btns {
    display: flex;
    gap: 3px;
  }
  .pm-btns i {
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: rgba(8, 8, 12, 0.55);
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.16);
  }
  .pm-btns i.rd {
    background: rgba(127, 29, 29, 0.52);
    box-shadow: inset 0 0 0 1px rgba(248, 113, 113, 0.45);
  }
  .pm-clk {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .pm-big {
    font: 700 30px/1 var(--font-display);
    letter-spacing: -0.02em;
    color: #fff;
    text-shadow: 0 2px 12px rgba(0, 0, 0, 0.85);
  }
  .pm-date {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    text-align: right;
    font: 400 9.5px/1.3 var(--font);
    color: rgba(244, 244, 245, 0.9);
    text-shadow: 0 1px 8px rgba(0, 0, 0, 0.9);
  }
  .pm-pill {
    margin-top: 3px;
    padding: 2px 6px;
    border-radius: 9px;
    font: 600 8.5px/1.1 var(--font);
    backdrop-filter: blur(6px);
  }
  .pm-pill.tl {
    background: rgba(6, 32, 29, 0.72);
    box-shadow: inset 0 0 0 1px rgba(45, 212, 191, 0.45);
    color: #99f6e4;
  }
  .pm-pill.am {
    background: rgba(34, 26, 6, 0.74);
    box-shadow: inset 0 0 0 1px rgba(250, 204, 21, 0.45);
    color: #fde68a;
  }
  .pm-list {
    display: flex;
    flex-direction: column;
    gap: 5px;
    margin-top: auto;
  }
  .pm-tag {
    font: 700 8px/1 var(--font);
    letter-spacing: 0.08em;
    color: rgba(244, 244, 245, 0.7);
    text-shadow: 0 1px 4px rgba(0, 0, 0, 0.9);
  }
  .pm-card {
    display: flex;
    align-items: center;
    gap: 7px;
    height: 24px;
    padding: 0 9px;
    border-radius: 9px;
    background: rgba(10, 10, 14, var(--card-a, 0.72));
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.1);
    backdrop-filter: blur(8px);
  }
  .pm-card.solid {
    background: var(--surface);
    box-shadow: none;
    backdrop-filter: none;
  }
  .pm-card i {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--yel);
  }
  .pm-card i.b {
    background: #d81b60;
  }
  .pm-card span {
    width: 58%;
    height: 6px;
    border-radius: 3px;
    background: rgba(255, 255, 255, 0.24);
  }
  .pm-card span.sh {
    width: 42%;
  }
  .ppeek {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 0 16px 9px;
    background: #000;
  }
  .phint {
    position: absolute;
    left: 50%;
    bottom: 6px;
    z-index: 2;
    transform: translateX(-50%);
    padding: 2px 8px;
    border-radius: 9px;
    background: rgba(0, 0, 0, 0.62);
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.14);
    font: 500 9.5px/1.2 var(--font);
    color: rgba(255, 255, 255, 0.85);
    pointer-events: none;
    white-space: nowrap;
    transition: opacity 0.15s;
  }
  .phint.hide {
    opacity: 0;
  }

  .zrow {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .zlbl {
    font: 500 11.5px/1 var(--font);
    color: var(--txt2);
    flex: none;
  }
  .zrng {
    flex: 1;
    min-width: 0;
    accent-color: var(--teal);
    cursor: pointer;
  }
  .zval {
    font: 600 11px/1 var(--font);
    color: var(--txt);
    width: 30px;
    text-align: right;
    flex: none;
  }
  .linkbtn {
    font: 500 11px/1 var(--font);
    color: var(--muted);
    padding: 2px 4px;
    flex: none;
  }
  .linkbtn:hover {
    color: var(--txt);
  }
  .tone {
    display: flex;
    align-items: center;
    gap: 6px;
    font: 400 10.5px/1.2 var(--font);
    color: var(--muted);
  }
  .tdot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    flex: none;
  }
  .tdot.dark {
    background: var(--teal);
  }
  .tdot.mid {
    background: var(--blue-rim);
  }
  .tdot.bright {
    background: var(--yel);
  }
  .calm-note {
    font: 400 10.5px/1.25 var(--font);
    color: #fde68a;
  }
  .acts {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 2px;
  }
  .sp {
    flex: 1;
  }
  .msg {
    font: 500 11px/1.3 var(--font);
    padding: 4px 8px;
    border-radius: 8px;
  }
  .msg.err {
    background: rgba(239, 68, 68, 0.12);
    color: #fca5a5;
  }
  .msg.ok {
    background: rgba(34, 197, 94, 0.12);
    color: #86efac;
  }
</style>
