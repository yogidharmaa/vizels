<script lang="ts">
  // One line of text cut with "…"; scrolls slowly only while `active` (hover).
  interface Props {
    text: string;
    active?: boolean;
  }

  let { text, active = false }: Props = $props();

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
  const secs = $derived(`${Math.max(4, (overflow + 40) / 28).toFixed(1)}s`);
</script>

<span class="mq" class:run bind:this={box} title={text}>
  <span class="in" bind:this={inner} style:--shift="-{overflow}px" style:--secs={secs}>{text}</span>
</span>

<style>
  .mq {
    display: block;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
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
</style>
