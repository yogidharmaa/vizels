<script lang="ts">
  // Timer & Pomodoro, compact: a small ring with the time, presets, actions.
  // Switching the tab never stops what is running: the other tab shows its
  // setup plus a chip that leads back to the running one.
  import { untrack } from 'svelte';
  import { store, t } from '../lib/state.svelte';
  import { fmtTimer } from '../lib/format';
  import type { TimerMode } from '../lib/types';
  import Icon from '../ui/Icon.svelte';
  import Segmented from '../ui/Segmented.svelte';

  const PRESETS = [5, 10, 15, 25, 45, 60];

  const tm = $derived(store.timer);
  const tab = $derived(store.timerTab);
  /** This tab shows the timer that is running (or paused). */
  const live = $derived(tm.active && tm.mode === tab);

  const left = $derived(store.timerLeft());
  const frac = $derived(live ? Math.max(0, Math.min(1, left / Math.max(1, tm.durationMs))) : 1);
  const R = 24;
  const C = 2 * Math.PI * R;
  const brk = $derived(live && (tm.phase === 'break' || tm.phase === 'long'));
  const shown = $derived(
    live ? fmtTimer(left) : fmtTimer((tab === 'pomodoro' ? store.settings.pomodoroFocus : store.timerMinutes) * 60_000),
  );
  const phaseLabel = $derived(
    tm.phase === 'focus'
      ? t('timer.focus')
      : tm.phase === 'break'
        ? t('timer.break')
        : tm.phase === 'long'
          ? t('timer.long')
          : t('timer.title'),
  );
  const modeOpts = $derived([
    { value: 'timer' as TimerMode, label: t('timer.modeTimer') },
    { value: 'pomodoro' as TimerMode, label: t('timer.modePomodoro') },
  ]);

  // Opening the page shows the running timer's tab (once, not on every tick).
  const initial = untrack(() => store.timer);
  if (initial.active) store.timerTab = initial.mode;

  function start() {
    store.timerStart(tab, tab === 'timer' ? store.timerMinutes : null);
  }
</script>

<div class="page">
  <header class="ph">
    <span class="pt">{t('timer.title')}</span>
    <Segmented options={modeOpts} bind:value={store.timerTab} width={74} />
  </header>

  <div class="body">
    <div class="dial">
      <svg width="60" height="60" viewBox="0 0 60 60" aria-hidden="true">
        <circle cx="30" cy="30" r={R} fill="none" stroke="#1c1c21" stroke-width="4" />
        <circle
          cx="30"
          cy="30"
          r={R}
          fill="none"
          stroke={brk ? 'var(--purp)' : 'var(--teal)'}
          stroke-width="4"
          stroke-linecap="round"
          stroke-dasharray={C}
          stroke-dashoffset={C * (1 - frac)}
          transform="rotate(-90 30 30)"
          class="arc"
        />
      </svg>
      <span class="ico" class:brk>
        <Icon name={!live ? (tab === 'pomodoro' ? 'focus' : 'timer') : tm.phase === 'focus' ? 'focus' : tm.phase === 'timer' ? 'timer' : 'coffee'} size={15} stroke={2.2} />
      </span>
    </div>

    <div class="side">
      <div class="row1">
        <span class="big num">{shown}</span>
        <span class="state ellipsis">
          {#if live}
            {phaseLabel}{#if tm.mode === 'pomodoro'} · {t('timer.round', { n: Math.min(tm.round + (tm.phase === 'focus' ? 1 : 0), tm.rounds), m: tm.rounds })}{/if}{#if !tm.running} · {t('timer.paused')}{/if}
          {:else if tab === 'pomodoro'}
            {t('timer.focus')} {store.settings.pomodoroFocus} · {t('timer.break')} {store.settings.pomodoroBreak} {t('timer.min')}
          {/if}
        </span>
      </div>

      {#if !live && tab === 'timer'}
        <div class="presets">
          {#each PRESETS as p (p)}
            <button type="button" class="pre num" class:on={store.timerMinutes === p} onclick={() => (store.timerMinutes = p)}>{p}</button>
          {/each}
          <button
            type="button"
            class="pre sb"
            aria-label={t('timer.minus1')}
            onclick={() => (store.timerMinutes = Math.max(1, store.timerMinutes - 1))}><Icon name="minus" size={10} stroke={2.6} /></button
          >
          <button
            type="button"
            class="pre sb"
            aria-label={t('timer.plus1')}
            onclick={() => (store.timerMinutes = Math.min(600, store.timerMinutes + 1))}><Icon name="plus" size={10} stroke={2.6} /></button
          >
        </div>
      {/if}

      <div class="acts">
        {#if live}
          <button type="button" class="act" class:go={!tm.running} onclick={() => store.timerToggle()}>
            <Icon name={tm.running ? 'pause' : 'play'} size={11} />{tm.running ? t('timer.pause') : t('timer.resume')}
          </button>
          {#if tm.mode === 'pomodoro'}
            <button type="button" class="act" onclick={() => store.timerSkip()}><Icon name="next" size={11} />{t('timer.skip')}</button>
          {:else}
            <button type="button" class="act" onclick={() => store.timerAdd(60)}>{t('timer.plus1')}</button>
          {/if}
          <button type="button" class="act icon" title={t('timer.reset')} aria-label={t('timer.reset')} onclick={() => store.timerReset()}>
            <Icon name="reset" size={12} />
          </button>
        {:else}
          <button type="button" class="act go" onclick={start}><Icon name="play" size={11} />{t('timer.start')}</button>
          {#if tm.active}
            <!-- The other mode is running: one tap leads back to it. -->
            <button type="button" class="running" onclick={() => (store.timerTab = tm.mode)}>
              <i class="dot"></i>{tm.mode === 'pomodoro' ? t('timer.modePomodoro') : t('timer.modeTimer')}
              <span class="num">{fmtTimer(left)}</span>
            </button>
          {/if}
        {/if}
      </div>
      {#if !live && tm.active}
        <span class="note">{t('timer.replaceNote')}</span>
      {/if}
    </div>
  </div>
</div>

<style>
  .body {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 0 2px 2px;
  }
  .dial {
    position: relative;
    flex: none;
    width: 60px;
    height: 60px;
  }
  .arc {
    transition: stroke-dashoffset 1s linear;
  }
  .ico {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    color: var(--teal);
  }
  .ico.brk {
    color: var(--purp);
  }
  .side {
    display: flex;
    flex-direction: column;
    gap: 7px;
    flex: 1;
    min-width: 0;
  }
  .row1 {
    display: flex;
    align-items: baseline;
    gap: 10px;
    min-width: 0;
  }
  .big {
    flex: none;
    font: 700 24px/1 var(--font-display);
    letter-spacing: -0.01em;
    color: var(--txt);
  }
  .state {
    min-width: 0;
    font: 400 11.5px/1.2 var(--font);
    color: var(--txt2);
  }
  .presets {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .pre {
    display: grid;
    place-items: center;
    min-width: 26px;
    height: 22px;
    padding: 0 5px;
    border-radius: 7px;
    background: #141418;
    box-shadow: inset 0 0 0 1px #26262c;
    color: var(--txt2);
    font: 600 11px/1 var(--font);
  }
  .pre:hover {
    color: var(--txt);
  }
  .pre.on {
    background: var(--teal-fill);
    box-shadow: inset 0 0 0 1px #1e4a44;
    color: var(--teal);
  }
  .pre.sb {
    min-width: 22px;
    padding: 0;
  }
  .acts {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .act {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 26px;
    padding: 0 11px;
    border-radius: 13px;
    background: #1a1a1f;
    box-shadow: inset 0 0 0 1px #2a2a31;
    color: var(--txt);
    font: 600 11.5px/1 var(--font);
  }
  .act:hover {
    background: #222228;
  }
  .act.icon {
    width: 26px;
    padding: 0;
    justify-content: center;
  }
  .act.go {
    background: var(--green-hi);
    box-shadow: none;
    color: #fff;
  }
  .act.go:hover {
    background: var(--green);
  }
  .running {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    height: 26px;
    padding: 0 10px;
    border-radius: 13px;
    background: var(--teal-fill);
    color: var(--teal);
    font: 600 11px/1 var(--font);
  }
  .running .dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--teal);
    animation: blink 1.4s ease-in-out infinite;
  }
  .note {
    font: 400 10.5px/1.2 var(--font);
    color: var(--dim);
  }
  @keyframes blink {
    50% {
      opacity: 0.3;
    }
  }
</style>
