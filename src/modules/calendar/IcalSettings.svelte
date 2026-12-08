<script lang="ts">
  // Settings → Kalender: manage read-only iCal (.ics) subscriptions.
  // URLs are stored in Windows Credential Manager (never returned to the UI);
  // each feed has its own colour and custom pop-up reminder schedule.
  import { errText, store, t } from '../../lib/state.svelte';
  import { fmtClock } from '../../lib/format';
  import { icalErrorText } from '../../lib/i18n';
  import { EVENT_COLORS, EVENT_COLORS_ROW1, colorName, inkOn } from '../../lib/evcolor';
  import { LEAD_UNITS, MAX_REMINDERS, addLead, removeLead, splitLead, toMinutes, type LeadUnit } from '../../lib/remind';
  import type { IcalFeed } from '../../lib/types';
  import Icon from '../../ui/Icon.svelte';
  import IconButton from '../../ui/IconButton.svelte';
  import Toggle from '../../ui/Toggle.svelte';

  const DEFAULT_COLOR = '#D81B60';
  const DEFAULT_REMINDERS = [10, 60];
  const MAX_FEEDS = 12;

  const feeds = $derived(store.ical.feeds);
  const hasEnabled = $derived(feeds.some((f) => f.enabled));

  let mode = $state<'add' | 'edit' | null>(null);
  let editId = $state('');
  let editEnabled = $state(true);
  let name = $state('');
  let url = $state('');
  let color = $state(DEFAULT_COLOR);
  let showColors = $state(false);
  let reminders = $state<number[]>([...DEFAULT_REMINDERS]);
  let addingRem = $state(false);
  let remN = $state('30');
  let remUnit = $state<LeadUnit>('min');
  let remErr = $state('');
  let busy = $state(false);
  let err = $state('');
  let confirmId = $state<string | null>(null);
  let togglingId = $state<string | null>(null);
  let urlInput: HTMLInputElement | undefined = $state();

  // Keep the notch open while adding / editing so copying a link from the browser never folds it away.
  $effect(() => {
    if (!mode) return;
    store.draft(true);
    return () => store.draft(false);
  });

  function leadText(min: number): string {
    const { n, unit } = splitLead(min);
    return t(`cmp.before.${unit}`, { n });
  }

  function openAdd() {
    mode = 'add';
    editId = '';
    editEnabled = true;
    name = '';
    url = '';
    color = DEFAULT_COLOR;
    showColors = false;
    reminders = [...DEFAULT_REMINDERS];
    addingRem = false;
    remN = '30';
    remUnit = 'min';
    remErr = '';
    err = '';
    confirmId = null;
    requestAnimationFrame(() => urlInput?.focus());
  }

  function openEdit(f: IcalFeed) {
    mode = 'edit';
    editId = f.id;
    editEnabled = f.enabled;
    name = f.name;
    url = '';
    color = f.color;
    showColors = false;
    reminders = [...f.reminders];
    addingRem = false;
    remN = '30';
    remUnit = 'min';
    remErr = '';
    err = '';
    confirmId = null;
  }

  function closeForm() {
    if (busy) return;
    mode = null;
    err = '';
    remErr = '';
    showColors = false;
    addingRem = false;
  }

  function commitRem() {
    remErr = '';
    const mins = toMinutes(Number(remN), remUnit);
    if (!mins) {
      remErr = t('cmp.remTooFar');
      return;
    }
    if (reminders.length >= MAX_REMINDERS && !reminders.includes(mins)) {
      remErr = t('ical.remFull');
      return;
    }
    reminders = addLead(reminders, mins);
    addingRem = false;
  }

  function dropRem(m: number) {
    reminders = removeLead(reminders, m);
    remErr = '';
  }

  async function submit() {
    if (busy || !mode) return;
    const rawUrl = url.trim();
    if (mode === 'add' && !rawUrl) {
      err = icalErrorText(store.lang, 'bad_url');
      return;
    }
    busy = true;
    err = '';
    try {
      if (mode === 'add') {
        await store.addIcalFeed(name.trim(), rawUrl, color, reminders);
      } else {
        await store.updateIcalFeed(editId, name.trim(), color, editEnabled, reminders, rawUrl || null);
      }
      mode = null;
      url = '';
      showColors = false;
      addingRem = false;
    } catch (e) {
      err = icalErrorText(store.lang, errText(e));
    } finally {
      busy = false;
    }
  }

  async function toggleFeed(f: IcalFeed) {
    if (togglingId === f.id) return;
    togglingId = f.id;
    try {
      await store.updateIcalFeed(f.id, f.name, f.color, !f.enabled, f.reminders, null);
    } catch (e) {
      err = icalErrorText(store.lang, errText(e));
    } finally {
      togglingId = null;
    }
  }

  async function removeFeed(id: string) {
    confirmId = null;
    try {
      await store.removeIcalFeed(id);
      if (mode === 'edit' && editId === id) mode = null;
    } catch (e) {
      err = icalErrorText(store.lang, errText(e));
    }
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      closeForm();
    } else if (e.key === 'Enter' && !addingRem) {
      e.preventDefault();
      void submit();
    }
  }
</script>

<div class="gh">
  <span class="grp">{t('ical.group')}</span>
  <span class="sp"></span>
  {#if hasEnabled}
    <IconButton icon="sync" title={t('ical.syncAll')} size={22} spin={store.syncing} onclick={() => store.syncIcal()} />
  {/if}
  {#if !mode && feeds.length < MAX_FEEDS}
    <button type="button" class="addbtn" onclick={openAdd}>
      <Icon name="plus" size={11} stroke={2.8} />{t('ical.add')}
    </button>
  {/if}
</div>

<section class="card sec">
  {#if feeds.length}
    {#each feeds as f (f.id)}
      <div class="frow" class:off={!f.enabled}>
        <span class="fdot" style:background={f.color}></span>
        <span class="fmain">
          <span class="fttl ellipsis">{f.name}</span>
          <span class="fmeta ellipsis num">
            {f.host}
            {#if f.enabled}
              · {t('ical.eventsMeta', { n: f.eventCount })}
              {#if f.lastSync} · {fmtClock(f.lastSync)}{/if}
            {/if}
          </span>
          {#if f.error && f.enabled}
            <span class="ferr ellipsis">{icalErrorText(store.lang, f.error)}</span>
          {:else if f.enabled}
            <span class="frem ellipsis">
              {#if f.reminders.length}
                <Icon name="bell" size={9.5} stroke={2.4} />{f.reminders.map(leadText).join(' · ')}
              {:else}
                {t('ical.remNone')}
              {/if}
            </span>
          {/if}
        </span>
        {#if confirmId === f.id}
          <button type="button" class="btn soft-danger mini" onclick={() => void removeFeed(f.id)}>{t('ical.sure')}</button>
          <IconButton icon="close" title={t('cmp.cancel')} size={22} onclick={() => (confirmId = null)} />
        {:else}
          <IconButton icon="edit" title={t('ical.edit')} size={22} onclick={() => openEdit(f)} />
          <IconButton icon="trash" title={t('ical.remove')} size={22} onclick={() => (confirmId = f.id)} />
          <Toggle checked={f.enabled} label={f.name} disabled={togglingId === f.id} onchange={() => void toggleFeed(f)} />
        {/if}
      </div>
    {/each}
  {:else if !mode}
    <div class="empty">
      <span class="dimtxt">{t('ical.empty')}</span>
    </div>
  {/if}

  {#if mode}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div class="form" role="group" aria-label={t('ical.group')} onkeydown={onKey}>
      <label class="fld">
        <span class="t-small">{t('ical.name')}</span>
        <input
          class="field"
          type="text"
          maxlength="60"
          spellcheck="false"
          autocomplete="off"
          placeholder={t('ical.namePh')}
          bind:value={name}
          disabled={busy}
        />
      </label>

      <label class="fld">
        <span class="t-small">{t('ical.url')}</span>
        <input
          bind:this={urlInput}
          class="field"
          type="url"
          spellcheck="false"
          autocomplete="off"
          placeholder={mode === 'edit' ? t('ical.urlKeep') : t('ical.urlPh')}
          bind:value={url}
          disabled={busy}
        />
      </label>

      <div class="fld">
        <span class="t-small">{t('ical.color')}</span>
        <button type="button" class="cpick" onclick={() => (showColors = !showColors)} disabled={busy}>
          <span class="sw" style:background={color}></span>
          <span>{colorName(color) ?? color}</span>
          <span class="caret" class:open={showColors}><Icon name="chevron" size={10} stroke={2.6} /></span>
        </button>
      </div>

      {#if showColors}
        <div class="pal" role="radiogroup" aria-label={t('ical.color')}>
          {#each [EVENT_COLORS.slice(0, EVENT_COLORS_ROW1), EVENT_COLORS.slice(EVENT_COLORS_ROW1)] as row, ri (ri)}
            <div class="prow">
              {#each row as c (c.hex)}
                <button
                  type="button"
                  role="radio"
                  aria-checked={color === c.hex}
                  aria-label={c.name}
                  title={c.name}
                  class="dotbtn"
                  class:on={color === c.hex}
                  style:background={c.hex}
                  style:color={inkOn(c.hex)}
                  onclick={() => {
                    color = c.hex;
                    showColors = false;
                  }}
                >
                  {#if color === c.hex}<Icon name="check" size={10} stroke={3.2} />{/if}
                </button>
              {/each}
            </div>
          {/each}
        </div>
      {/if}

      <div class="rems">
        <div class="rhead">
          <span class="t-small">{t('ical.reminders')}</span>
          {#if !addingRem && reminders.length < MAX_REMINDERS}
            <button type="button" class="radd" onclick={() => { addingRem = true; remErr = ''; }} disabled={busy}>
              <Icon name="plus" size={10} stroke={2.8} />{t('cmp.remAdd')}
            </button>
          {/if}
        </div>
        <div class="rchips">
          {#each reminders as m (m)}
            <span class="rchip">
              <Icon name="bell" size={10} stroke={2.3} />
              <span>{leadText(m)}</span>
              <button type="button" aria-label={t('cmp.remRemove')} onclick={() => dropRem(m)} disabled={busy}>
                <Icon name="close" size={9} stroke={2.8} />
              </button>
            </span>
          {:else}
            <span class="note">{t('ical.remNone')}</span>
          {/each}
        </div>

        {#if addingRem}
          <div class="rform">
            <input
              class="field num rnum"
              type="number"
              min="1"
              max="40320"
              aria-label={t('cmp.remAmount')}
              bind:value={remN}
              onkeydown={(e) => {
                if (e.key === 'Enter') {
                  e.preventDefault();
                  e.stopPropagation();
                  commitRem();
                } else if (e.key === 'Escape') {
                  e.preventDefault();
                  e.stopPropagation();
                  addingRem = false;
                  remErr = '';
                }
              }}
            />
            <span class="runits">
              {#each LEAD_UNITS as u (u)}
                <button type="button" class:on={remUnit === u} onclick={() => (remUnit = u)}>{t(`cmp.u.${u}`)}</button>
              {/each}
            </span>
            <button type="button" class="btn mini primary" onclick={commitRem}>{t('cmp.remOk')}</button>
          </div>
          {#if remErr}<div class="err">{remErr}</div>{/if}
        {/if}
        <div class="note">{t('ical.remHint')}</div>
      </div>

      {#if err}<div class="err">{err}</div>{/if}

      <div class="fbtns">
        <button type="button" class="btn mini" onclick={closeForm} disabled={busy}>{t('cmp.cancel')}</button>
        <button type="button" class="btn mini primary" onclick={() => void submit()} disabled={busy}>
          {busy ? t('ical.saving') : t('ical.save')}
        </button>
      </div>
    </div>
  {:else if err}
    <div class="err">{err}</div>
  {/if}

  <div class="note hint">{t('ical.hint')}</div>
</section>

<style>
  .gh {
    display: flex;
    align-items: center;
    gap: 4px;
    flex: none;
    margin: 4px 0 -2px 4px;
  }
  .grp {
    font: 600 10px/1 var(--font);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: #5f5f68;
  }
  .sp {
    flex: 1;
  }
  .addbtn {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    height: 22px;
    padding: 0 9px;
    border-radius: 11px;
    background: rgba(45, 212, 191, 0.14);
    box-shadow: inset 0 0 0 1px rgba(45, 212, 191, 0.3);
    font: 600 11px/1 var(--font);
    color: #5eead4;
  }
  .addbtn:hover {
    background: rgba(45, 212, 191, 0.22);
  }
  .sec {
    flex: none;
    padding: 2px 12px;
  }
  .empty {
    padding: 9px 0 4px;
  }
  .dimtxt {
    color: var(--muted);
    font-size: 11.5px;
    line-height: 1.35;
  }
  .frow {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 7px 0;
  }
  .frow + .frow {
    border-top: 1px solid var(--line);
  }
  .frow.off .fdot,
  .frow.off .fmain {
    opacity: 0.48;
  }
  .fdot {
    flex: none;
    width: 9px;
    height: 9px;
    border-radius: 50%;
  }
  .fmain {
    display: flex;
    flex-direction: column;
    gap: 1px;
    flex: 1;
    min-width: 0;
  }
  .fttl {
    font: 600 12.5px/1.2 var(--font);
    color: var(--txt);
  }
  .fmeta {
    font: 400 10.5px/1.25 var(--font);
    color: var(--muted);
  }
  .frem {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font: 400 10.5px/1.25 var(--font);
    color: var(--dim);
  }
  .ferr {
    font: 500 10.5px/1.25 var(--font);
    color: var(--red-soft);
  }
  .form {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 8px 0 6px;
  }
  .frow + .form {
    border-top: 1px solid var(--line);
  }
  .fld {
    display: grid;
    grid-template-columns: 74px 1fr;
    align-items: center;
    gap: 8px;
  }
  .cpick {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    justify-self: start;
    height: 26px;
    padding: 0 9px 0 7px;
    border-radius: 10px;
    background: #0b0b0d;
    box-shadow: inset 0 0 0 1px #26262c;
    font: 500 11.5px/1 var(--font);
    color: var(--txt);
  }
  .cpick:hover:not(:disabled) {
    background: #16161b;
  }
  .sw {
    width: 12px;
    height: 12px;
    border-radius: 50%;
  }
  .caret {
    display: grid;
    color: var(--muted);
    transition: transform 0.16s;
  }
  .caret.open {
    transform: rotate(90deg);
  }
  .pal {
    display: flex;
    flex-direction: column;
    gap: 5px;
    padding: 7px 8px;
    border-radius: 11px;
    background: #0b0b0d;
    box-shadow: inset 0 0 0 1px #222228;
  }
  .prow {
    display: flex;
    gap: 5px;
    flex-wrap: wrap;
  }
  .dotbtn {
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    border-radius: 50%;
    transition: transform 0.12s;
  }
  .dotbtn:hover {
    transform: scale(1.12);
  }
  .dotbtn.on {
    box-shadow: 0 0 0 1.5px #fff;
  }
  .rems {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding-top: 2px;
  }
  .rhead {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .radd {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    font: 600 11px/1 var(--font);
    color: var(--blue-rim);
  }
  .radd:hover:not(:disabled) {
    text-decoration: underline;
  }
  .rchips {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    min-height: 20px;
    align-items: center;
  }
  .rchip {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 22px;
    padding: 0 5px 0 7px;
    border-radius: 11px;
    background: #17171d;
    box-shadow: inset 0 0 0 1px #2a2a33;
    font: 500 10.5px/1 var(--font);
    color: var(--txt2);
  }
  .rchip button {
    display: grid;
    place-items: center;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    color: var(--muted);
  }
  .rchip button:hover {
    background: #2b2b34;
    color: var(--txt);
  }
  .rform {
    display: flex;
    align-items: center;
    gap: 5px;
    margin-top: 2px;
  }
  .rnum {
    width: 48px;
    height: 24px;
    padding: 0 6px;
    text-align: center;
  }
  .runits {
    display: inline-flex;
    gap: 2px;
    padding: 2px;
    border-radius: 9px;
    background: #0b0b0d;
    box-shadow: inset 0 0 0 1px #26262c;
    flex: 1;
  }
  .runits button {
    flex: 1;
    height: 20px;
    padding: 0 4px;
    border-radius: 7px;
    font: 500 10.5px/1 var(--font);
    color: var(--muted);
  }
  .runits button.on {
    background: #232329;
    color: var(--txt);
    font-weight: 600;
  }
  .fbtns {
    display: flex;
    justify-content: flex-end;
    gap: 6px;
    margin-top: 2px;
  }
  .btn.mini {
    height: 25px;
    min-width: 0;
    padding: 0 10px;
    font-size: 11.5px;
  }
  .note {
    font: 400 10.5px/1.35 var(--font);
    color: var(--dim);
  }
  .note.hint {
    margin: 2px 0 7px;
  }
  .err {
    font: 500 11px/1.3 var(--font);
    color: var(--red-soft);
  }
</style>
