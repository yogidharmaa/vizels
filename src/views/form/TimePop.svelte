<script lang="ts">
  // Time picker: hour : minute : second typed like a field. Click a part (or it
  // starts on the hour) and type: two digits fill it and the cursor jumps to
  // the next part. ↑ ↓ or the wheel nudge a part, ← → move between parts.
  // Every change applies at once; clicking anywhere else in the notch closes it.
  import { onMount } from 'svelte';
  import { store, t } from '../../lib/state.svelte';
  import { fmtRingIn } from '../../lib/i18n';
  import { pad2 } from '../../lib/format';

  type Label = 'time.hour' | 'time.minute' | 'time.second';
  const PARTS: { label: Label; max: number }[] = [
    { label: 'time.hour', max: 24 },
    { label: 'time.minute', max: 60 },
    { label: 'time.second', max: 60 },
  ];

  const due = $derived(store.formDue());
  const parts = $derived.by(() => {
    const d = new Date(due);
    return [d.getHours(), d.getMinutes(), d.getSeconds()];
  });
  const left = $derived(due - store.now);

  /** Part being typed into (null = none) and the digits typed so far. */
  let active = $state<number | null>(0);
  let typed = $state('');
  const els: HTMLElement[] = [];

  onMount(() => {
    const id = setTimeout(() => els[0]?.focus(), 60);
    return () => clearTimeout(id);
  });

  function setPart(i: number, v: number) {
    const max = PARTS[i].max;
    const n = new Date(store.formDue());
    const vals = [n.getHours(), n.getMinutes(), n.getSeconds()];
    vals[i] = ((v % max) + max) % max;
    n.setHours(vals[0], vals[1], vals[2], 0);
    store.formSetDue(n.getTime());
  }

  function focusPart(i: number) {
    active = i;
    typed = '';
    els[i]?.focus();
  }

  function onKey(e: KeyboardEvent, i: number) {
    if (/^\d$/.test(e.key)) {
      e.preventDefault();
      const next = typed + e.key;
      const v = Number(next);
      if (next.length === 1) {
        // A first digit too big to start a two-digit value fills the part alone.
        if (v * 10 >= PARTS[i].max) {
          setPart(i, v);
          if (i < 2) focusPart(i + 1);
          else typed = '';
          return;
        }
        typed = next;
        setPart(i, v);
        return;
      }
      setPart(i, Math.min(v, PARTS[i].max - 1));
      typed = '';
      if (i < 2) focusPart(i + 1);
      return;
    }
    switch (e.key) {
      case 'ArrowUp':
      case 'ArrowDown':
        e.preventDefault();
        typed = '';
        setPart(i, parts[i] + (e.key === 'ArrowUp' ? 1 : -1));
        break;
      case 'ArrowRight':
        e.preventDefault();
        if (i < 2) focusPart(i + 1);
        break;
      case 'ArrowLeft':
        e.preventDefault();
        if (i > 0) focusPart(i - 1);
        break;
      case 'Backspace':
        e.preventDefault();
        typed = '';
        setPart(i, 0);
        break;
      case 'Enter':
        e.preventDefault();
        store.rf.pop = null;
        break;
    }
  }

  /** Non-passive wheel: one notch = one step. */
  function wheel(node: HTMLElement, i: number) {
    let acc = 0;
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      acc += e.deltaY;
      if (Math.abs(acc) < 20) return;
      typed = '';
      setPart(i, parts[i] + (acc > 0 ? -1 : 1));
      acc = 0;
    };
    node.addEventListener('wheel', onWheel, { passive: false });
    return { destroy: () => node.removeEventListener('wheel', onWheel) };
  }

  function register(node: HTMLElement, i: number) {
    els[i] = node;
  }
</script>

<div class="pop">
  <div class="fields">
    {#each PARTS as p, i (p.label)}
      <div class="part">
        <span
          class="val num"
          class:on={active === i}
          class:typing={active === i && typed !== ''}
          role="spinbutton"
          tabindex="0"
          aria-label={t(p.label)}
          aria-valuenow={parts[i]}
          aria-valuemin={0}
          aria-valuemax={p.max - 1}
          use:register={i}
          use:wheel={i}
          onfocus={() => {
            if (active !== i) {
              active = i;
              typed = '';
            }
          }}
          onblur={() => {
            if (active === i) active = null;
            typed = '';
          }}
          onpointerdown={(e: PointerEvent) => {
            e.preventDefault();
            focusPart(i);
          }}
          onkeydown={(e: KeyboardEvent) => onKey(e, i)}
          >{active === i && typed !== '' ? `${typed}_` : pad2(parts[i])}</span
        >
        <span class="lb">{t(p.label)}</span>
      </div>
      {#if i < 2}<span class="colon">:</span>{/if}
    {/each}
  </div>
  <div class="sum">
    {#if left > 0}{t('rem.in', { d: fmtRingIn(store.lang, left) })}{:else}{t('form.inPast')}{/if}
  </div>
</div>

<style>
  .pop {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    width: 300px;
    padding: 14px 12px 10px;
    border-radius: 18px;
    background: #0c0c0f;
    box-shadow: inset 0 0 0 1px #2a2a31;
  }
  .fields {
    display: flex;
    align-items: flex-start;
    gap: 6px;
  }
  .part {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 5px;
  }
  .val {
    display: grid;
    place-items: center;
    width: 64px;
    height: 48px;
    border-radius: 12px;
    background: #141418;
    box-shadow: inset 0 0 0 1px #26262d;
    font: 700 26px/1 var(--font);
    color: var(--txt);
    outline: none;
    cursor: text;
    user-select: none;
  }
  .val:hover {
    background: #18181d;
  }
  /* The part you type into: teal frame + a blinking bar under the digits. */
  .val.on {
    position: relative;
    background: #0d2422;
    box-shadow: inset 0 0 0 1.5px var(--teal);
    color: #5eead4;
  }
  .val.on::after {
    content: '';
    position: absolute;
    left: 18px;
    right: 18px;
    bottom: 8px;
    height: 2px;
    border-radius: 1px;
    background: var(--teal);
    animation: caret 1s steps(1) infinite;
  }
  .val.typing::after {
    display: none;
  }
  .lb {
    font: 500 9.5px/1 var(--font);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: #5a5a63;
  }
  .colon {
    margin-top: 12px;
    font: 700 22px/1 var(--font);
    color: var(--dim);
  }
  .sum {
    font: 500 11.5px/1.2 var(--font);
    color: var(--teal);
  }
  @keyframes caret {
    50% {
      opacity: 0;
    }
  }
</style>
