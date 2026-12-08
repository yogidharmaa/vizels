<script lang="ts">
  // One reminder: round "done" check, title, due + repeat, 📎 n. Click = edit.
  import { store, t } from '../../lib/state.svelte';
  import { fmtDue } from '../../lib/i18n';
  import { shortLead, splitLead } from '../../lib/remind';
  import type { Reminder } from '../../lib/types';
  import Icon from '../../ui/Icon.svelte';
  import GTasks from '../../ui/GTasks.svelte';

  interface Props {
    r: Reminder;
  }

  let { r }: Props = $props();

  const due = $derived(r.snoozedUntil ?? r.dueAt);
  const overdue = $derived(due <= store.now);
  const soon = $derived(!overdue && due - store.now < 15 * 60_000);
  const missing = $derived(r.attachments.some((a) => a.missing));
  const leads = $derived(r.leads ?? []);
  const leadsShort = $derived(leads.map((m) => shortLead(m, store.lang)).join(', '));
  const leadsTip = $derived(
    leads
      .map((m) => {
        const { n, unit } = splitLead(m);
        return t(`cmp.before.${unit}`, { n });
      })
      .join(' · '),
  );
  // A repeating reminder comes back with a new due time: the row resets itself.
  let doneFor = $state<number | null>(null);
  const done = $derived(doneFor === r.dueAt);

  function complete() {
    doneFor = r.dueAt;
    const target = r;
    setTimeout(() => store.completeReminder(target), 260);
  }
</script>

<div class="rr" class:done>
  <button type="button" class="chk" class:overdue class:soon title={t('rem.done')} aria-label={t('rem.done')} onclick={complete}>
    <Icon name="check" size={12} stroke={3} />
  </button>
  <button type="button" class="main" title={t('rem.edit')} onclick={() => store.openForm(r)}>
    <span class="ttl ellipsis">{r.title}</span>
    <span class="meta">
      <span class="due num" class:overdue class:soon>{fmtDue(store.lang, due, store.now)}</span>
      {#if r.snoozedUntil}<span class="badge"><Icon name="snooze" size={10} stroke={2.4} /></span>{/if}
      {#if r.repeat !== 'none'}
        <span class="badge"><Icon name="repeat" size={10} stroke={2.4} />{t(`rep.${r.repeat}`)}</span>
      {/if}
      {#if leads.length}
        <span class="badge lead num" title={leadsTip}><Icon name="bell" size={9.5} stroke={2.4} />{leadsShort}</span>
      {/if}
    </span>
  </button>
  {#if r.gtaskId}
    <span class="files cloud" title={t('rem.google')}><GTasks size={13} /></span>
  {/if}
  {#if r.attachments.length}
    <span class="files" class:warn={missing} title={t('rem.files', { n: r.attachments.length })}>
      <Icon name="clip" size={11} stroke={2.4} />{r.attachments.length}
    </span>
  {/if}
  <div class="acts">
    <button type="button" class="ab" title={t('rem.edit')} aria-label={t('rem.edit')} onclick={() => store.openForm(r)}>
      <Icon name="edit" size={13} />
    </button>
    <button
      type="button"
      class="ab del"
      title={t('rem.delete')}
      aria-label={t('rem.delete')}
      onclick={() => store.askDeleteReminder(r)}
    >
      <Icon name="trash" size={13} />
    </button>
  </div>
</div>

<style>
  .rr {
    position: relative;
    display: flex;
    align-items: center;
    gap: 12px;
    height: 46px;
    padding: 0 8px 0 10px;
    border-radius: 13px;
    background: var(--surface);
    transition:
      background 0.16s,
      opacity 0.25s,
      transform 0.25s;
  }
  .rr:hover {
    background: var(--surface-hi);
  }
  .rr.done {
    opacity: 0.35;
    transform: translateX(6px);
  }
  .chk {
    display: grid;
    place-items: center;
    flex: none;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    color: transparent;
    box-shadow: inset 0 0 0 1.8px #3f3f46;
    transition:
      background 0.16s,
      color 0.16s,
      box-shadow 0.16s;
  }
  .chk.soon {
    box-shadow: inset 0 0 0 1.8px var(--teal);
  }
  .chk.overdue {
    box-shadow: inset 0 0 0 1.8px var(--yel);
  }
  .chk:hover,
  .done .chk {
    background: var(--green-hi);
    color: #fff;
    box-shadow: none;
  }
  .main {
    display: flex;
    flex-direction: column;
    gap: 2px;
    flex: 1;
    min-width: 0;
    text-align: left;
  }
  .ttl {
    font: 600 13px/1.2 var(--font);
    color: var(--txt);
  }
  .done .ttl {
    text-decoration: line-through;
  }
  .meta {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .due {
    font: 400 11.5px/1.2 var(--font);
    color: var(--txt2);
  }
  .due.soon {
    color: var(--teal);
  }
  .due.overdue {
    color: var(--yel);
  }
  .badge {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    flex: none;
    padding: 1px 5px;
    border-radius: 6px;
    background: #18181c;
    font: 600 10px/1.4 var(--font);
    color: var(--txt2);
  }
  .badge.lead {
    background: #241e09;
    color: #fde68a;
    max-width: 110px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .files {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex: none;
    height: 22px;
    padding: 0 7px;
    border-radius: 11px;
    background: #18181c;
    font: 600 11px/1 var(--font);
    color: var(--txt2);
  }
  .files.cloud {
    padding: 0 6px;
    color: #8ab4f8;
  }
  .files.warn {
    color: #fde68a;
    background: #2a1f06;
  }
  .acts {
    position: absolute;
    right: 6px;
    top: 50%;
    display: flex;
    gap: 2px;
    padding-left: 18px;
    transform: translateY(-50%);
    background: linear-gradient(90deg, transparent, var(--surface-hi) 16px);
    opacity: 0;
    pointer-events: none;
    transition: opacity 0.16s;
  }
  .rr:hover .acts,
  .acts:focus-within {
    opacity: 1;
    pointer-events: auto;
  }
  .ab {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 8px;
    color: var(--txt2);
  }
  .ab:hover {
    background: var(--btn-hi);
    color: var(--txt);
  }
  .ab.del:hover {
    background: #2a1416;
    color: var(--red-soft);
  }
</style>
