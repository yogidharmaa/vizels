<script lang="ts">
  // HH : MM as two small number boxes. Type digits (the box keeps what you typed while it has
  // focus), or use ArrowUp / ArrowDown. `value` = minutes since midnight.
  interface Props {
    value: number;
    label: string;
    onchange: (v: number) => void;
  }

  let { value, label, onchange }: Props = $props();

  const pad = (n: number) => String(n).padStart(2, '0');
  const hh = $derived(Math.floor(value / 60));
  const mm = $derived(value % 60);

  // What each box shows: its own text while focused, the padded value otherwise.
  let hText = $state('');
  let mText = $state('');
  let focused = $state<'h' | 'm' | null>(null);
  let hEl: HTMLInputElement | undefined = $state();
  let mEl: HTMLInputElement | undefined = $state();

  $effect(() => {
    if (focused !== 'h') hText = pad(hh);
    if (focused !== 'm') mText = pad(mm);
  });

  const wrap = (n: number, mod: number) => ((Math.round(n) % mod) + mod) % mod;

  function commit(part: 'h' | 'm', n: number) {
    if (part === 'h') onchange(Math.min(23, Math.max(0, n)) * 60 + mm);
    else onchange(hh * 60 + Math.min(59, Math.max(0, n)));
  }

  function onInput(e: Event, part: 'h' | 'm') {
    const el = e.currentTarget as HTMLInputElement;
    const raw = el.value.replace(/\D/g, '').slice(0, 2);
    el.value = raw;
    if (part === 'h') hText = raw;
    else mText = raw;
    if (raw === '') return;
    commit(part, Number(raw));
    // Two digits typed: on to the minutes.
    if (part === 'h' && raw.length === 2) mEl?.focus();
  }

  function onKey(e: KeyboardEvent, part: 'h' | 'm') {
    if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
      e.preventDefault();
      const d = e.key === 'ArrowUp' ? 1 : -1;
      if (part === 'h') onchange(wrap(hh + d, 24) * 60 + mm);
      else onchange(hh * 60 + wrap(mm + d * 5, 60));
    } else if (e.key === ':' && part === 'h') {
      e.preventDefault();
      mEl?.focus();
    } else if (e.key === 'Backspace' && part === 'm' && mText === '') {
      hEl?.focus();
    }
  }

  function onFocus(e: FocusEvent, part: 'h' | 'm') {
    focused = part;
    (e.currentTarget as HTMLInputElement).select();
  }
  function onBlur(part: 'h' | 'm') {
    if (focused === part) focused = null;
  }
</script>

<span class="tf" role="group" aria-label={label}>
  <input
    bind:this={hEl}
    class="n"
    inputmode="numeric"
    maxlength="2"
    value={hText}
    aria-label="{label} (jam)"
    oninput={(e) => onInput(e, 'h')}
    onkeydown={(e) => onKey(e, 'h')}
    onfocus={(e) => onFocus(e, 'h')}
    onblur={() => onBlur('h')}
  />
  <b>:</b>
  <input
    bind:this={mEl}
    class="n"
    inputmode="numeric"
    maxlength="2"
    value={mText}
    aria-label="{label} (menit)"
    oninput={(e) => onInput(e, 'm')}
    onkeydown={(e) => onKey(e, 'm')}
    onfocus={(e) => onFocus(e, 'm')}
    onblur={() => onBlur('m')}
  />
</span>

<style>
  .tf {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    height: 30px;
    padding: 0 6px;
    border-radius: 15px;
    background: var(--surface);
    box-shadow: inset 0 0 0 1px #26262d;
  }
  .tf:focus-within {
    box-shadow: inset 0 0 0 1.5px var(--blue-rim);
  }
  .n {
    width: 22px;
    padding: 0;
    border: 0;
    background: none;
    text-align: center;
    font: 700 13px/1 var(--font);
    font-variant-numeric: tabular-nums;
    color: var(--txt);
    outline: none;
  }
  b {
    color: var(--dim);
  }
</style>
