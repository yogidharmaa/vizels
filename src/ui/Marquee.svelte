<script lang="ts">
  // One line of text cut with "…"; scrolls slowly while `active`.
  // With `once` (used for extra-long synced lyric lines), glides once from start to end across `durationMs`.
  interface Props {
    text: string;
    active?: boolean;
    once?: boolean;
    durationMs?: number;
  }

  let { text, active = false, once = false, durationMs = 0 }: Props = $props();

  let box: HTMLSpanElement | undefined = $state();
  let inner: HTMLSpanElement | undefined = $state();
  let overflow = $state(0);

  $effect(() => {
    void text;
    const b = box;
    const i = inner;
    if (!b || !i) return;
    const measure = () => (overflow = Math.max(0, i.scrollWidth - b.clientWidth));
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(b);
    return () => ro.disconnect();
  });

  const run = $derived(active && overflow > 4);
  const secs = $derived.by(() => {
    if (once && durationMs > 0) {
      // Leave a brief pause at the start and finish before the next lyric line swaps in.
      const span = Math.max(1.8, (durationMs - 250) / 1000);
      return `${span.toFixed(2)}s`;
    }
    return `${Math.max(4, (overflow + 40) / 28).toFixed(1)}s`;
  });
  const shift = $derived(once ? overflow + 12 : overflow);
</script>

<span class="mq" class:run class:once bind:this={box} title={text}>
  <span class="in" bind:this={inner} style:--shift="-{shift}px" style:--secs={secs}>{text}</span>
</span>

<style>
  .mq {
    display: block;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
  }
  .mq.run.once {
    mask-image: linear-gradient(90deg, rgba(0, 0, 0, 0.7), #000 6px, #000 calc(100% - 12px), transparent);
    -webkit-mask-image: linear-gradient(90deg, rgba(0, 0, 0, 0.7), #000 6px, #000 calc(100% - 12px), transparent);
  }
  .in {
    display: inline-block;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    vertical-align: bottom;
  }
  .run .in {
    max-width: none;
    overflow: visible;
    animation: slide var(--secs) linear 0.4s infinite alternate;
  }
  .run.once .in {
    animation: slideOnce var(--secs) ease-in-out 0s 1 forwards;
  }
  @keyframes slide {
    0%,
    12% {
      transform: translateX(0);
    }
    88%,
    100% {
      transform: translateX(var(--shift));
    }
  }
  @keyframes slideOnce {
    0%,
    18% {
      transform: translateX(0);
    }
    84%,
    100% {
      transform: translateX(var(--shift));
    }
  }
</style>
