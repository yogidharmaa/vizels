<script lang="ts">
  // iOS-style switch (V.3 `_toggle`).
  interface Props {
    checked: boolean;
    label?: string;
    disabled?: boolean;
    /** For switches that act at once instead of being bound (page list…). */
    onchange?: (v: boolean) => void;
  }

  let { checked = $bindable(), label = '', disabled = false, onchange }: Props = $props();

  function flip() {
    checked = !checked;
    onchange?.(checked);
  }
</script>

<button
  type="button"
  role="switch"
  class="tg"
  class:on={checked}
  aria-checked={checked}
  aria-label={label}
  {disabled}
  onclick={flip}
>
  <span class="knob"></span>
</button>

<style>
  .tg {
    position: relative;
    flex: none;
    width: 36px;
    height: 21px;
    border-radius: 999px;
    background: #27272d;
    box-shadow: inset 0 0 0 1px #33333a;
    transition: background 0.22s;
  }
  .tg.on {
    background: var(--green-hi);
    box-shadow: inset 0 0 0 1px #22c55e;
  }
  .knob {
    position: absolute;
    top: 2.5px;
    left: 2.5px;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: #fafafa;
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.5);
    transition: transform 0.26s cubic-bezier(0.3, 0.7, 0.35, 1.25);
  }
  .tg.on .knob {
    transform: translateX(15px);
  }
  .tg:disabled {
    opacity: 0.45;
  }
</style>
