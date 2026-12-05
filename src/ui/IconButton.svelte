<script lang="ts">
  // Round icon button (V.3 `_circle_btn`).
  import Icon from './Icon.svelte';
  import type { IconName } from '../lib/icons';

  interface Props {
    icon: IconName;
    title: string;
    onclick?: (e: MouseEvent) => void;
    size?: number;
    active?: boolean;
    danger?: boolean;
    disabled?: boolean;
    spin?: boolean;
  }

  let { icon, title, onclick, size = 28, active = false, danger = false, disabled = false, spin = false }: Props =
    $props();
</script>

<button
  type="button"
  class="cbtn"
  class:active
  class:danger
  class:spin
  style:width="{size}px"
  style:height="{size}px"
  {title}
  aria-label={title}
  {disabled}
  {onclick}
>
  <Icon name={icon} size={Math.round(size * 0.5)} />
</button>

<style>
  .cbtn {
    display: grid;
    place-items: center;
    flex: none;
    border-radius: 999px;
    background: var(--btn);
    color: var(--txt2);
    box-shadow: inset 0 0 0 1px #232328;
    transition:
      background 0.16s,
      color 0.16s,
      transform 0.16s cubic-bezier(0.3, 0.7, 0.4, 1.4);
  }
  .cbtn:hover {
    background: var(--btn-hi);
    color: var(--txt);
  }
  .cbtn:active {
    transform: scale(0.9);
  }
  .cbtn.active {
    background: #0c2533;
    color: var(--blue-rim);
    box-shadow: inset 0 0 0 1px #155e75;
  }
  .cbtn.danger {
    background: #2a1416;
    color: #f87171;
    box-shadow: inset 0 0 0 1px #7f1d1d;
  }
  .cbtn.danger:hover {
    background: #3b1719;
    color: #fca5a5;
  }
  .cbtn:disabled {
    opacity: 0.4;
    pointer-events: none;
  }
  .cbtn.spin :global(.ic) {
    animation: spin 0.9s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
