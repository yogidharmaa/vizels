<script lang="ts">
  // Coloured file-type tile (PDF, XLS, DIR, URL…).
  import { badgeOf } from '../lib/attach';
  import type { AttachKind } from '../lib/types';

  interface Props {
    kind: AttachKind;
    target: string;
    size?: number;
    missing?: boolean;
  }

  let { kind, target, size = 28, missing = false }: Props = $props();

  const b = $derived(missing ? { tag: '!', color: '#854D0E' } : badgeOf(kind, target));
</script>

<span
  class="fb"
  style:width="{size}px"
  style:height="{size}px"
  style:background={b.color}
  style:font-size="{Math.round(size * 0.32)}px">{b.tag}</span
>

<style>
  .fb {
    display: grid;
    place-items: center;
    flex: none;
    border-radius: 7px;
    color: #fff;
    font-weight: 700;
    letter-spacing: 0.02em;
  }
</style>
