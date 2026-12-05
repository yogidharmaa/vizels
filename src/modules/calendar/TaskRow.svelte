<script lang="ts">
  // Google Tasks item. Tick the ring to finish it; tap the text to edit (title, date, notes)
  // or delete. In the "Done" history the ring puts the task back instead.
  import { store, t } from '../../lib/state.svelte';
  import { fmtDayLabel } from '../../lib/i18n';
  import { parseDayKey, startOfDay } from '../../lib/format';
  import { dayKey } from '../../lib/agenda';
  import type { TaskItem } from '../../lib/types';
  import Icon from '../../ui/Icon.svelte';
  import DateField from './DateField.svelte';
  import DiscardPrompt from '../../ui/DiscardPrompt.svelte';

  interface Props {
    task: TaskItem;
    /** Finished task in the history list: no editing, the ring undoes. */
    done?: boolean;
    onundone?: (task: TaskItem) => void;
  }

  let { task, done = false, onundone }: Props = $props();

  let ticked = $state(false);
  let open = $state(false);
  let saving = $state(false);
  let confirmDel = $state(false);
  let title = $state('');
  let notes = $state('');
  let date = $state<number | null>(null);
  let askDiscard = $state(false);

  const baseDate = $derived(task.due ? startOfDay(parseDayKey(task.due).getTime()) : null);
  const dirty = $derived(title.trim() !== task.title || notes.trim() !== task.notes.trim() || date !== baseDate);

  async function ring() {
    if (ticked) return;
    ticked = true;
    if (done) {
      if (await store.undoTask(task)) onundone?.(task);
      else ticked = false;
      return;
    }
    // The row disappears when the backend drops the task; a refusal puts the ring back.
    if (!(await store.completeTask(task))) ticked = false;
  }

  function toggle() {
    if (done) return;
    if (open) {
      requestClose();
      return;
    }
    open = true;
    title = task.title;
    notes = task.notes;
    date = baseDate;
    confirmDel = false;
    askDiscard = false;
    store.hold(true);
  }

  function close() {
    open = false;
    askDiscard = false;
    store.hold(false);
  }

  /** Closing with unsaved changes asks first (like the Reminders form). */
  function requestClose() {
    if (askDiscard) {
      askDiscard = false; // Esc on the warning = keep editing
      return;
    }
    if (dirty) askDiscard = true;
    else close();
  }
  // Leaving with the editor open must release the hold.
  $effect(() => () => {
    if (open) store.hold(false);
  });
  // Unsaved edits keep the notch open (cursor away, another window in front) and hold alerts back.
  $effect(() => {
    if (!open || !dirty) return;
    store.draft(true);
    return () => store.draft(false);
  });

  async function save() {
    const name = title.trim();
    if (!name || saving) return;
    saving = true;
    const ok = await store.updateTask(task, name, date != null ? dayKey(date) : null, notes);
    saving = false;
    if (ok) close();
  }

  async function remove() {
    if (!confirmDel) {
      confirmDel = true;
      return;
    }
    saving = true;
    const ok = await store.deleteTask(task);
    saving = false;
    if (ok) store.hold(false);
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.stopPropagation();
      requestClose();
    } else if (e.key === 'Enter' && askDiscard) {
      e.preventDefault();
    } else if (e.key === 'Enter' && !e.isComposing && (e.target as HTMLElement).tagName === 'INPUT') {
      e.preventDefault();
      void save();
    }
  }

  const due = $derived(task.due ? fmtDayLabel(store.lang, parseDayKey(task.due.slice(0, 10)).getTime(), store.now) : t('cmp.noDate'));
  const firstNote = $derived(task.notes.split('\n')[0]);
</script>

<div class="tk row-card" class:overdue={task.overdue} class:ticked class:done class:open>
  <div class="head">
    <button type="button" class="ring" class:filled={done} title={done ? t('task.undo') : t('task.done')} aria-label={done ? t('task.undo') : t('task.done')} onclick={ring}>
      <Icon name="check" size={12} stroke={3} />
    </button>
    <button type="button" class="main" disabled={done} title={t('task.edit')} aria-expanded={open} onclick={toggle}>
      <span class="ttl ellipsis">{task.title}</span>
      <span class="meta ellipsis">
        {#if task.overdue}<b>{t('cal.overdue')}</b> · {/if}{due}{task.list ? ` · ${task.list}` : ''}{firstNote ? ` · ${firstNote}` : ''}
      </span>
    </button>
    {#if !done}
      <span class="pen"><Icon name="edit" size={12} stroke={2.2} /></span>
    {/if}
  </div>

  {#if open}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="edit" onkeydown={onKey}>
      <input class="field" type="text" maxlength="200" bind:value={title} placeholder={t('cmp.titleTask')} />
      <DateField value={date} optional onchange={(v) => (date = v)} />
      <textarea class="field notes" rows="2" maxlength="2000" bind:value={notes} placeholder={t('cmp.notes')}></textarea>
      <div class="foot">
        <button type="button" class="del" class:sure={confirmDel} disabled={saving} onclick={remove}>
          <Icon name="trash" size={12} stroke={2.2} />{confirmDel ? t('task.sure') : t('task.delete')}
        </button>
        <span class="sp"></span>
        <button type="button" class="ghost" onclick={requestClose}>{t('cmp.cancel')}</button>
        <button type="button" class="btn-grad" disabled={!title.trim() || saving} onclick={save}>{t('cmp.save')}</button>
      </div>
      {#if askDiscard}
        <DiscardPrompt onkeep={() => (askDiscard = false)} ondiscard={close} />
      {/if}
    </div>
  {/if}
</div>

<style>
  .tk {
    display: flex;
    flex-direction: column;
    flex: none;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 12px;
    height: 44px;
    padding: 0 10px 0 12px;
  }
  /* Same ring as the reminders' check. */
  .ring {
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
  .overdue .ring {
    box-shadow: inset 0 0 0 1.8px var(--red-soft);
  }
  .ring.filled {
    background: #3f3f46;
    color: #fff;
    box-shadow: none;
  }
  .ring:hover,
  .ticked .ring {
    background: var(--green-hi);
    color: #fff;
    box-shadow: none;
  }
  .ticked {
    opacity: 0.4;
  }
  .ticked .ttl,
  .done .ttl {
    text-decoration: line-through;
  }
  .done {
    opacity: 0.75;
  }
  .main {
    display: flex;
    flex-direction: column;
    min-width: 0;
    flex: 1;
    text-align: left;
  }
  .main:disabled {
    cursor: default;
  }
  .ttl {
    font: 600 12.5px/1.2 var(--font);
    color: var(--txt);
  }
  .meta {
    display: block;
    margin-top: 2px;
    font: 400 11.5px/1.2 var(--font);
    color: var(--muted);
  }
  .meta b {
    font-weight: 600;
    color: var(--red-soft);
  }
  .pen {
    display: grid;
    place-items: center;
    flex: none;
    color: var(--dim);
    opacity: 0;
    transition: opacity 0.16s;
  }
  .tk:hover .pen,
  .open .pen {
    opacity: 1;
  }
  .edit {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 2px 12px 12px;
  }
  .edit .field {
    height: 32px;
    border-radius: 11px;
  }
  .edit .notes {
    height: auto;
    padding: 7px 10px;
    resize: none;
    line-height: 1.35;
  }
  .foot {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .sp {
    flex: 1;
  }
  .del {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 28px;
    padding: 0 10px;
    border-radius: 14px;
    font: 600 12px/1 var(--font);
    color: var(--txt2);
  }
  .del:hover,
  .del.sure {
    background: #2a1416;
    color: var(--red-soft);
  }
  .ghost {
    height: 28px;
    padding: 0 12px;
    border-radius: 14px;
    font: 600 12px/1 var(--font);
    color: var(--txt2);
  }
  .ghost:hover {
    background: var(--surface-hi);
    color: var(--txt);
  }
  .foot .btn-grad {
    height: 28px;
    border-radius: 14px;
  }
  .foot .btn-grad:disabled {
    opacity: 0.45;
    pointer-events: none;
  }
</style>
