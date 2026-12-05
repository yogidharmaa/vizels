<script lang="ts">
  // Keyboard hint: [Enter] / [Esc]. `flat` = borderless, inside a button.
  interface Props {
    label: string;
    flat?: boolean;
    tone?: 'dark' | 'light';
  }

  let { label, flat = false, tone = 'dark' }: Props = $props();
</script>

<span class="kc {tone}" class:flat>{label}</span>

<style>
  .kc {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    height: 18px;
    padding: 0 5px;
    border-radius: 5px;
    border: 1px solid #2e2e36;
    border-bottom-width: 2px;
    background: #141418;
    color: var(--txt2);
    font: 600 10.5px/1 var(--font);
    white-space: nowrap;
  }
  .kc.flat {
    height: 20px;
    padding: 0 6px;
    border: none;
    border-radius: 6px;
    background: #1f1f25;
    color: #8b8b94;
  }
  .kc.flat.light {
    background: rgba(0, 0, 0, 0.2);
    color: #fecaca;
  }
</style>
