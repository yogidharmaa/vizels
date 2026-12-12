<script lang="ts">
  // The notch itself: one black shape attached to the screen edge (or a
  // floating pill) whose width / height / radius follow springs, with each
  // view's content cross-fading inside it. Everything around it in the
  // transparent window is click-through (see lib/hit.ts).
  import { untrack } from 'svelte';
  import { Spring } from 'svelte/motion';
  import { store } from '../lib/state.svelte';
  import { api } from '../lib/ipc';
  import { MEASURED, NOTCH_MAX_W, PILL_GAP, maxHeight, SPRING_CALM, SPRING_H, SPRING_R, SPRING_W } from '../lib/sizes';
  import { contentIn, contentOut } from '../lib/transitions';
  import { requestHitUpdate, setHitSource } from '../lib/hit';
  import Compact from './Compact.svelte';
  import Splash from '../views/Splash.svelte';
  import Welcome from '../views/Welcome.svelte';
  import Pager from '../views/Pager.svelte';
  import Full from '../views/Full.svelte';
  import Settings from '../views/Settings.svelte';
  import ReminderForm from '../views/ReminderForm.svelte';
  import Drop from '../views/Drop.svelte';
  import Toast from '../views/Toast.svelte';
  import Confirm from '../views/Confirm.svelte';
  import Alert from '../views/Alert.svelte';

  const calm = untrack(() => store.settings.reduceMotion);
  const w = new Spring(untrack(() => store.size.w), calm ? SPRING_CALM : SPRING_W);
  const h = new Spring(untrack(() => store.size.h), calm ? SPRING_CALM : SPRING_H);
  const r = new Spring(untrack(() => store.size.r), calm ? SPRING_CALM : SPRING_R);

  const isLyricCompact = $derived(
    store.view === 'compact' && store.compactKind === 'media' && store.compactLyric() !== null,
  );
  const isRotatingAgenda = $derived(
    store.view === 'compact' && store.compactKind === 'idle' && store.faceNextDay.length > 1,
  );

  $effect(() => {
    const s = store.size;
    const smoothW = calm || isLyricCompact || isRotatingAgenda;
    untrack(() => {
      // Gliding between lyric lines / rotating agendas feels calmer with slightly higher damping.
      w.stiffness = calm ? SPRING_CALM.stiffness : smoothW ? 0.14 : SPRING_W.stiffness;
      w.damping = calm ? SPRING_CALM.damping : smoothW ? 0.8 : SPRING_W.damping;
      w.target = s.w;
      h.target = s.h;
      r.target = s.r;
    });
  });

  const drawW = $derived(Math.min(w.current, NOTCH_MAX_W));

  // A little extra stretch when a peek gets pinned.
  $effect(() => {
    if (!store.bounceSeq || store.settings.reduceMotion) return;
    const s = untrack(() => store.size);
    untrack(() => {
      w.target = s.w + 8;
      h.target = s.h + 10;
    });
    const id = setTimeout(() => {
      const now = untrack(() => store.size);
      w.target = now.w;
      h.target = now.h;
    }, 110);
    return () => clearTimeout(id);
  });

  let notchEl: HTMLDivElement | undefined = $state();

  $effect(() => {
    const el = notchEl;
    setHitSource(
      () => (store.fsHidden ? [] : [el]),
      () => store.passive,
    );
  });

  $effect(() => {
    // Position / mode changes aren't resizes.
    void store.anchor;
    void store.shape;
    void store.passive;
    void store.fsHidden;
    void store.browserDodged;
    void w.current;
    void h.current;
    requestHitUpdate();
  });

  const bottom = $derived(store.anchor === 'bottom');
  const pill = $derived(store.shape === 'pill');
  const radius = $derived(Math.max(0, r.current));
  const corners = $derived(pill ? `${radius}px` : bottom ? `${radius}px ${radius}px 0 0` : `0 0 ${radius}px ${radius}px`);
  const shoulder = $derived(Math.min(8, Math.max(0, h.current)));
  const measured = $derived(MEASURED.includes(store.view) && !(store.view === 'alert' && store.alertAct?.source === 'speed'));
  const pulse = $derived(store.pulsing && (store.view === 'compact' || store.view === 'expanded'));
  const ringing = $derived(store.view === 'alert' && store.alertAct?.source === 'reminder');

  /** Reports the natural height of measured views. */
  function measure(node: HTMLElement, key: string) {
    const report = () => store.setMeasured(key, node.offsetHeight);
    const ro = new ResizeObserver(report);
    ro.observe(node);
    report();
    return { destroy: () => ro.disconnect() };
  }

  // ---------------------------------------------------------- pointer
  // Click = tap (expand / pin / collapse); press + move = drag the window
  // (only for the free placement). Buttons and fields handle themselves.
  let press: { x: number; y: number; moved: boolean } | null = null;

  const interactive = (t: EventTarget | null) =>
    t instanceof Element && !!t.closest('button, input, textarea, select, a, label, [data-nodrag]');

  function onDown(e: PointerEvent) {
    if (e.button !== 0 || interactive(e.target)) {
      press = null;
      return;
    }
    press = { x: e.screenX, y: e.screenY, moved: false };
  }

  function onMove(e: PointerEvent) {
    if (!press || press.moved || !(e.buttons & 1)) return;
    if (Math.hypot(e.screenX - press.x, e.screenY - press.y) < 5) return;
    press.moved = true;
    if (store.settings.position === 'free') api.notchStartDrag().catch(() => {});
  }

  function onUp(e: PointerEvent) {
    const p = press;
    press = null;
    if (!p || p.moved || e.button !== 0 || interactive(e.target)) return;
    store.tapNotch();
  }

  function onContext(e: MouseEvent) {
    e.preventDefault();
    if (!interactive(e.target)) store.back();
  }
</script>

<div class="stage" class:bottom class:pill class:fshide={store.fsHidden} style:--pad="{pill ? PILL_GAP : 0}px">
  {#if !pill && !bottom && shoulder > 1}
    <!-- Overlap 2 px inward behind .notch so fractional spring widths / Windows DPI scaling
         can never open a 1 px hairline seam between the notch and its concave shoulders. -->
    <svg
      class="shoulder l"
      viewBox="0 0 10 8"
      preserveAspectRatio="none"
      aria-hidden="true"
      style:left="calc(50% - {drawW / 2 + shoulder}px)"
      style:width="{shoulder + 2}px"
      style:height="{shoulder}px"
    >
      <path d="M0 0 H10 V8 H8 A8 8 0 0 0 0 0 Z" fill="var(--isl)" />
    </svg>
    <svg
      class="shoulder r"
      viewBox="0 0 10 8"
      preserveAspectRatio="none"
      aria-hidden="true"
      style:left="calc(50% + {drawW / 2 - 2}px)"
      style:width="{shoulder + 2}px"
      style:height="{shoulder}px"
    >
      <path d="M0 0 H10 A8 8 0 0 0 2 8 H0 Z" fill="var(--isl)" />
    </svg>
  {/if}
  <div
    bind:this={notchEl}
    class="notch"
    class:pulse
    class:ringing
    class:pill
    class:rim={store.settings.edgeGlow}
    class:tucked={store.view === 'compact' && store.compactKind === 'tucked'}
    class:bmin={store.browserDodged}
    class:dropzone={store.view === 'drop'}
    style:width="{drawW}px"
    style:height="{Math.max(0, h.current)}px"
    style:border-radius={corners}
    style:margin-left="{-drawW / 2}px"
    onpointerdown={onDown}
    onpointermove={onMove}
    onpointerup={onUp}
    oncontextmenu={onContext}
    role="presentation"
  >
    {#key store.contentKey}
      <div
        class="content"
        style:width="{store.size.w}px"
        style:height={measured ? null : `${store.size.h}px`}
        style:max-height={measured ? `${maxHeight(store.view)}px` : null}
        style:margin-left="{-store.size.w / 2}px"
        use:measure={store.contentKey}
        in:contentIn
        out:contentOut
      >
        {#if store.view === 'splash'}
          <Splash />
        {:else if store.view === 'welcome'}
          <Welcome />
        {:else if store.view === 'compact'}
          <Compact />
        {:else if store.view === 'expanded'}
          <Pager />
        {:else if store.view === 'full'}
          <Full />
        {:else if store.view === 'settings'}
          <Settings />
        {:else if store.view === 'form'}
          <ReminderForm />
        {:else if store.view === 'drop'}
          <Drop />
        {:else if store.view === 'toast'}
          <Toast />
        {:else if store.view === 'confirm'}
          <Confirm />
        {:else if store.view === 'alert'}
          <Alert />
        {/if}
      </div>
    {/key}
  </div>
</div>

<style>
  .stage {
    position: fixed;
    inset: 0;
    pointer-events: none;
    transition: opacity 0.14s;
  }
  .stage.fshide {
    opacity: 0;
  }
  .notch {
    position: absolute;
    top: var(--pad);
    left: 50%;
    overflow: hidden;
    background: var(--isl);
    box-shadow: 0 10px 28px rgba(0, 0, 0, 0.42);
    contain: layout paint;
    will-change: width, height, border-radius;
    cursor: default;
    pointer-events: auto;
  }
  .notch.pill {
    box-shadow:
      0 0 0 1px var(--isl-edge),
      0 10px 28px rgba(0, 0, 0, 0.42);
  }
  .stage.bottom .notch {
    top: auto;
    bottom: var(--pad);
    box-shadow: 0 -6px 24px rgba(0, 0, 0, 0.36);
  }
  .shoulder {
    position: absolute;
    top: 0;
    display: block;
    pointer-events: none;
    shape-rendering: geometricPrecision;
  }
  .notch.pulse {
    animation: rim-yel 1.2s ease-in-out infinite;
  }
  .notch.ringing {
    animation: rim-ring 1.4s ease-out infinite;
  }
  /* Two-colour rim, teal → blue (Settings → Look): keeps the notch visible over
     dark apps without looking like an RGB strip. */
  .notch.rim::after {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: inherit;
    padding: 1.5px;
    background: linear-gradient(90deg, #2dd4bf, #38bdf8);
    mask:
      linear-gradient(#000 0 0) content-box,
      linear-gradient(#000 0 0);
    mask-composite: exclude;
    pointer-events: none;
  }
  /* Notch on a screen edge: the rim fades out toward that edge, so it melts
     into the curved shoulders instead of ending in a square corner. */
  .notch.rim:not(.pill)::after {
    mask:
      linear-gradient(to bottom, transparent 0, transparent 6px, #000 22px),
      linear-gradient(#000 0 0) content-box,
      linear-gradient(#000 0 0);
    mask-composite: intersect, exclude;
  }
  .stage.bottom .notch.rim:not(.pill)::after {
    mask:
      linear-gradient(to top, transparent 0, transparent 6px, #000 22px),
      linear-gradient(#000 0 0) content-box,
      linear-gradient(#000 0 0);
    mask-composite: intersect, exclude;
  }
  .notch.rim:not(.pill) {
    box-shadow:
      0 10px 28px rgba(0, 0, 0, 0.42),
      0 4px 22px rgba(45, 212, 191, 0.22);
  }
  /* Minimized indicator pill (fullscreen 'indicator' or dodging over browser tabs):
     keep a subtle teal→blue bottom edge visible even at 8–9 px height. */
  .notch.tucked.rim:not(.pill)::after,
  .notch.bmin.rim:not(.pill)::after {
    mask:
      linear-gradient(to bottom, transparent 0, transparent 2px, #000 7px),
      linear-gradient(#000 0 0) content-box,
      linear-gradient(#000 0 0);
    mask-composite: intersect, exclude;
  }
  .notch.tucked,
  .notch.bmin {
    box-shadow:
      0 2px 10px rgba(0, 0, 0, 0.55),
      0 1px 10px rgba(45, 212, 191, 0.26);
  }
  .notch.bmin {
    cursor: pointer;
  }
  .notch,
  .notch .content,
  .shoulder {
    transition: opacity 0.14s, background-color 0.14s;
  }
  .notch.dropzone {
    box-shadow:
      0 0 0 1px var(--teal),
      0 0 0 7px rgba(45, 212, 191, 0.14),
      0 10px 28px rgba(0, 0, 0, 0.42);
  }
  .content {
    position: absolute;
    left: 50%;
    top: 0;
  }
  .stage.bottom .content {
    top: auto;
    bottom: 0;
  }
  @keyframes rim-yel {
    50% {
      box-shadow:
        0 0 0 1px var(--yel),
        0 0 22px rgba(250, 204, 21, 0.28),
        0 10px 28px rgba(0, 0, 0, 0.42);
    }
  }
  @keyframes rim-ring {
    0% {
      box-shadow:
        0 0 0 1px var(--yel),
        0 0 0 0 rgba(250, 204, 21, 0.5),
        0 10px 28px rgba(0, 0, 0, 0.42);
    }
    100% {
      box-shadow:
        0 0 0 1px var(--isl-edge),
        0 0 0 10px rgba(250, 204, 21, 0),
        0 10px 28px rgba(0, 0, 0, 0.42);
    }
  }
</style>
