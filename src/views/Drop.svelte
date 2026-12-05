<script lang="ts">
  // Files dragged over the notch: drop to start a reminder with them attached.
  import { t } from '../lib/state.svelte';
  import Icon from '../ui/Icon.svelte';
</script>

<div class="drop">
  <div class="dash"></div>
  <span class="ic"><Icon name="drop" size={18} stroke={2.2} /></span>
  <div class="txt">
    <span class="t-body-b">{t('drop.title')}</span>
    <span class="t-small">{t('drop.sub')}</span>
  </div>
</div>

<style>
  /* Content sits in the middle of a complete dashed box, kept clear of the
     screen edge and the rounded corners. */
  .drop {
    position: absolute;
    inset: 12px 16px 14px;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 14px;
  }
  .dash {
    position: absolute;
    inset: 0;
    border-radius: 16px;
    border: 1.5px dashed rgba(45, 212, 191, 0.55);
    background: rgba(45, 212, 191, 0.04);
    pointer-events: none;
  }
  .ic {
    display: grid;
    place-items: center;
    width: 38px;
    height: 38px;
    border-radius: 50%;
    background: var(--teal-fill);
    color: var(--teal);
    animation: bob 1.2s ease-in-out infinite;
  }
  .txt {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  @keyframes bob {
    50% {
      transform: translateY(3px);
    }
  }
</style>
