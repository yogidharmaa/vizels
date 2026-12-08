<script lang="ts">
  // Advance reminder picker inside ReminderForm (minutes / hours / days / weeks before due).
  import { store, t } from '../../lib/state.svelte';
  import { fmtDuration } from '../../lib/i18n';
  import { maxLeadFor } from '../../lib/remind';
  import Icon from '../../ui/Icon.svelte';
  import LeadEditor from '../../ui/LeadEditor.svelte';

  const due = $derived(store.formDue());
  const repeat = $derived(store.formRepeat());
  const maxMin = $derived(maxLeadFor(due, store.now, repeat));
  const hint = $derived(
    repeat === 'none'
      ? maxMin > 0
        ? t('form.leadsMaxHint', { max: fmtDuration(store.lang, maxMin * 60_000) })
        : ''
      : t('form.leadsRepeatHint'),
  );
</script>

<div class="pop">
  <div class="hd">
    <span class="hi"><Icon name="bell" size={14} stroke={2.2} /></span>
    <span class="t-body-b">{t('form.leads')}</span>
    <span class="sp"></span>
    <button type="button" class="done" onclick={() => (store.rf.pop = null)}>{t('form.leadsDone')}</button>
  </div>
  <LeadEditor
    bind:leads={store.rf.leads}
    {maxMin}
    emptyText={t('form.leadsExact')}
    {hint}
    fullText={t('form.leadsFull')}
    startOpen
  />
</div>

<style>
  .pop {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px;
    border-radius: 16px;
    background: #0c0c0f;
    box-shadow: inset 0 0 0 1px rgba(250, 204, 21, 0.28);
  }
  .hd {
    display: flex;
    align-items: center;
    gap: 9px;
  }
  .hi {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 8px;
    background: #2a2208;
    color: var(--yel);
  }
  .sp {
    flex: 1;
  }
  .done {
    height: 24px;
    padding: 0 10px;
    border-radius: 12px;
    background: #1b1b21;
    font: 600 11.5px/1 var(--font);
    color: var(--txt);
  }
  .done:hover {
    background: #25252d;
  }
</style>
