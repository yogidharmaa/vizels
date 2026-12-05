<script lang="ts">
  // Startup splash: logo, staged status line and a progress ring.
  import { onMount } from 'svelte';
  import { t } from '../lib/state.svelte';
  import type { I18nKey } from '../lib/i18n';

  const DURATION = 2600;
  const STAGES: [number, I18nKey][] = [
    [0, 'splash.s0'],
    [0.22, 'splash.s1'],
    [0.5, 'splash.s2'],
    [0.78, 'splash.s3'],
    [1, 'splash.s4'],
  ];
  const R = 13;
  const C = 2 * Math.PI * R;

  let p = $state(0);

  const stage = $derived.by(() => {
    let key = STAGES[0][1];
    for (const [at, k] of STAGES) if (p >= at) key = k;
    return key;
  });

  onMount(() => {
    const t0 = performance.now();
    let raf = 0;
    const loop = () => {
      p = Math.min(1, (performance.now() - t0) / DURATION);
      if (p < 1) raf = requestAnimationFrame(loop);
    };
    raf = requestAnimationFrame(loop);
    return () => cancelAnimationFrame(raf);
  });
</script>

<div class="splash">
  <span class="logo" aria-hidden="true">
    <svg width="18" height="18" viewBox="0 0 120 120">
      <defs>
        <linearGradient id="splash-v" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stop-color="#2DD4BF" />
          <stop offset="1" stop-color="#8B5CF6" />
        </linearGradient>
      </defs>
      <path d="M31 36 L60 90 L89 36" fill="none" stroke="url(#splash-v)" stroke-width="19" stroke-linecap="round" stroke-linejoin="round" />
    </svg>
  </span>
  <div class="txt">
    <div class="t-title">{t('app.name')}</div>
    {#key stage}
      <div class="t-small msg">{t(stage)}</div>
    {/key}
  </div>
  <div class="ring">
    <svg width="34" height="34" viewBox="0 0 34 34">
      <defs>
        <linearGradient id="splash-g" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stop-color="#2dd4bf" />
          <stop offset="1" stop-color="#c084fc" />
        </linearGradient>
      </defs>
      <circle cx="17" cy="17" r={R} fill="none" stroke="#232328" stroke-width="3" />
      <circle
        cx="17"
        cy="17"
        r={R}
        fill="none"
        stroke="url(#splash-g)"
        stroke-width="3"
        stroke-linecap="round"
        stroke-dasharray={C}
        stroke-dashoffset={C * (1 - p)}
        transform="rotate(-90 17 17)"
      />
    </svg>
    <span class="pct num">{Math.floor(p * 100)}</span>
  </div>
</div>

<style>
  .splash {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0 14px;
  }
  .logo {
    display: grid;
    place-items: center;
    flex: none;
    width: 34px;
    height: 34px;
    border-radius: 10px;
    background: #111114;
    box-shadow: inset 0 0 0 1px #26262c;
  }
  .txt {
    flex: 1;
    min-width: 0;
  }
  .msg {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    animation: msg-in 0.25s var(--ease-out);
  }
  @keyframes msg-in {
    from {
      opacity: 0;
      transform: translateY(3px);
    }
  }
  .ring {
    position: relative;
    width: 34px;
    height: 34px;
    flex: none;
  }
  .ring svg {
    display: block;
  }
  .pct {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    font: 600 10px/1 var(--font);
    color: var(--txt);
  }
</style>
