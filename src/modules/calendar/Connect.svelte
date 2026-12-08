<script lang="ts">
  // Shown while Google isn't connected: the official "Continue with Google" button.
  import { store, t } from '../../lib/state.svelte';
  import { googleErrorText } from '../../lib/i18n';
  import GoogleButton from '../../ui/GoogleButton.svelte';
  import Icon from '../../ui/Icon.svelte';
</script>

<div class="cn">
  <div class="t-body-b">{t('cal.notConnected')}</div>
  <div class="t-small msg">
    {store.google.error ? googleErrorText(store.lang, store.google.error) : t('cal.connectHint')}
  </div>
  {#if store.google.configured}
    <GoogleButton busy={store.google.connecting} onclick={() => store.connectGoogle()} oncancel={() => store.cancelConnectGoogle()} />
  {:else}
    <button type="button" class="btn" onclick={() => store.enterSettings('general')}>
      <Icon name="gear" size={13} />{t('cal.openSettings')}
    </button>
  {/if}
  <button type="button" class="pill ical-btn" onclick={() => store.enterSettings('calendar')}>
    <Icon name="link" size={11} stroke={2.3} />{t('cal.addIcal')}
  </button>
</div>

<style>
  .cn {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding: 10px 0 8px;
    text-align: center;
  }
  .msg {
    max-width: 320px;
    color: var(--txt2);
    margin-bottom: 4px;
  }
  .ical-btn {
    margin-top: 2px;
  }
</style>
