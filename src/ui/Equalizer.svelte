<script lang="ts">
  // Four little bars that dance while a song plays (paused = static, cheap).
  interface Props {
    playing?: boolean;
  }

  let { playing = true }: Props = $props();
</script>

<span class="eq" class:playing aria-hidden="true"><i></i><i></i><i></i><i></i></span>

<style>
  .eq {
    display: inline-flex;
    align-items: flex-end;
    gap: 2px;
    height: 12px;
    flex: none;
  }
  i {
    display: block;
    width: 2.5px;
    height: 12px;
    border-radius: 1px;
    background: var(--teal);
    transform-origin: bottom;
    transform: scaleY(0.4);
  }
  i:nth-child(2) {
    transform: scaleY(0.75);
  }
  i:nth-child(3) {
    transform: scaleY(0.55);
  }
  .playing i {
    animation: eq 0.9s ease-in-out infinite;
  }
  .playing i:nth-child(2) {
    animation-delay: -0.3s;
  }
  .playing i:nth-child(3) {
    animation-delay: -0.6s;
  }
  .playing i:nth-child(4) {
    animation-delay: -0.15s;
  }
  @keyframes eq {
    0%,
    100% {
      transform: scaleY(0.3);
    }
    50% {
      transform: scaleY(1);
    }
  }
</style>
