<script lang="ts">
  // Reminder form: description (plain language still works: "besok 09:30"),
  // prominent date / time chips + repeat, "+5m | +1j | +1h", attachments as a
  // mini slider, a drop area, validation and a confirm before throwing input away.
  import { onMount } from 'svelte';
  import { store, t } from '../lib/state.svelte';
  import { fmtClockSec } from '../lib/format';
  import { fmtDate, fmtDuration, fmtRingIn } from '../lib/i18n';
  import { invalidLeads, maxLeadFor, shortLead } from '../lib/remind';
  import Icon from '../ui/Icon.svelte';
  import GTasks from '../ui/GTasks.svelte';
  import Keycap from '../ui/Keycap.svelte';
  import AttachSlider from './form/AttachSlider.svelte';
  import DatePop from './form/DatePop.svelte';
  import TimePop from './form/TimePop.svelte';
  import RepeatPop from './form/RepeatPop.svelte';
  import LeadsPop from './form/LeadsPop.svelte';
  import LinkPop from './form/LinkPop.svelte';

  const rf = $derived(store.rf);
  const due = $derived(store.formDue());
  const repeat = $derived(store.formRepeat());
  const left = $derived(due - store.now);
  const empty = $derived(!rf.text.trim());
  const maxLead = $derived(maxLeadFor(due, store.now, repeat));
  const badLeads = $derived(invalidLeads(rf.leads, maxLead));
  const canSave = $derived(!empty && badLeads.length === 0);
  // Only offered while Google (with Tasks on) is connected, or when this reminder already has a copy.
  const gOk = $derived((store.google.connected && store.settings.tasksEnabled) || rf.google);
  const fallback = $derived(!rf.manual && !empty && store.formParsed().fallback);
  const leadsSummary = $derived(
    rf.leads.length ? rf.leads.map((m) => shortLead(m, store.lang)).join(' · ') : t('form.leadsExact'),
  );

  let input: HTMLInputElement | undefined = $state();
  let busy = $state(false);
  let shaking = $state(false);

  onMount(() => {
    const id = setTimeout(() => {
      input?.focus();
      if (rf.editingId != null) input?.select();
    }, 80);
    return () => clearTimeout(id);
  });

  $effect(() => {
    if (!rf.shake) return;
    shaking = true;
    const id = setTimeout(() => (shaking = false), 420);
    return () => clearTimeout(id);
  });

  async function submit() {
    if (busy) return;
    busy = true;
    await store.submitForm();
    busy = false;
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.isComposing) {
      e.preventDefault();
      void submit();
    }
  }

  /** An opened picker is always fully visible (scrolls itself into view if needed). */
  function reveal(node: HTMLElement) {
    const id = setTimeout(() => node.scrollIntoView({ block: 'nearest', behavior: 'smooth' }), 120);
    return { destroy: () => clearTimeout(id) };
  }

  /** A picker applies as you choose; clicking anywhere else in the notch closes it. */
  function outside(e: PointerEvent) {
    if (!store.rf.pop) return;
    const el = e.target as Element | null;
    if (el?.closest('.popwrap, .chips, .lsw')) return;
    store.rf.pop = null;
  }

  function onText(e: Event) {
    store.rf.text = (e.currentTarget as HTMLInputElement).value;
    if (store.rf.text.trim()) store.rf.invalid = false;
  }
</script>

<div class="rf" class:shaking onpointerdown={outside}>
  <div class="line">
    <span class="bell"><Icon name={rf.editingId != null ? 'edit' : 'bell'} size={16} stroke={2.2} /></span>
    <input
      bind:this={input}
      value={rf.text}
      class="inp"
      class:bad={rf.invalid && empty}
      type="text"
      spellcheck="false"
      autocomplete="off"
      maxlength="200"
      placeholder={t('form.placeholder')}
      aria-label={rf.editingId != null ? t('form.edit') : t('form.new')}
      oninput={onText}
      onkeydown={onKey}
    />
  </div>
  {#if rf.invalid && empty}
    <div class="err"><Icon name="warn" size={12} stroke={2.6} />{t('form.invalid')}</div>
  {/if}

  <div class="indent chips">
    <button
      type="button"
      class="chip strong"
      class:on={rf.pop === 'date'}
      title={t('form.dateTip')}
      onclick={() => store.formTogglePop('date')}
    >
      <span class="ci"><Icon name="calendar" size={13} stroke={2.2} /></span>{fmtDate(store.lang, due)}<Icon
        name="chevDown"
        size={12}
        stroke={2.4}
      />
    </button>
    <button
      type="button"
      class="chip strong num"
      class:on={rf.pop === 'time'}
      title={t('form.timeTip')}
      onclick={() => store.formTogglePop('time')}
    >
      <span class="ci"><Icon name="snooze" size={13} stroke={2.2} /></span>{fmtClockSec(due)}<Icon
        name="chevDown"
        size={12}
        stroke={2.4}
      />
    </button>
    <button
      type="button"
      class="chip calm"
      class:on={rf.pop === 'repeat'}
      title={t('form.repeatTip')}
      onclick={() => store.formTogglePop('repeat')}
    >
      <Icon name="repeat" size={13} stroke={2.2} />{t(`repm.${repeat}`)}<Icon name="chevDown" size={12} stroke={2.4} />
    </button>
  </div>

  <div class="indent info">
    <span class="rings" class:past={left <= 0 && repeat === 'none'} class:fb={fallback}>
      {left > 1000 ? t('form.ringsIn', { d: fmtRingIn(store.lang, left) }) : left > -60_000 ? t('form.ringsNow') : t('form.inPast')}
    </span>
    <div class="quick">
      <button type="button" title={t('form.plus5mTip')} onclick={() => store.formAdd(5 * 60_000)}>{t('form.plus5m')}</button>
      <i></i>
      <button type="button" title={t('form.plus1hTip')} onclick={() => store.formAdd(3_600_000)}>{t('form.plus1h')}</button>
      <i></i>
      <button type="button" title={t('form.plus1dTip')} onclick={() => store.formAdd(86_400_000)}>{t('form.plus1d')}</button>
    </div>
  </div>

  {#if rf.pop === 'date'}
    <div class="indent popwrap" use:reveal><DatePop /></div>
  {:else if rf.pop === 'time'}
    <div class="indent popwrap" use:reveal><TimePop /></div>
  {:else if rf.pop === 'repeat'}
    <div class="indent popwrap" use:reveal><RepeatPop /></div>
  {:else}
    <button
      type="button"
      class="lsw"
      class:on={rf.pop === 'leads'}
      class:has={rf.leads.length > 0 && !badLeads.length}
      class:bad={badLeads.length > 0}
      aria-expanded={rf.pop === 'leads'}
      onclick={() => store.formTogglePop('leads')}
    >
      <span class="li"><Icon name={badLeads.length ? 'warn' : 'bell'} size={13} stroke={2.2} /></span>
      <span class="lt">{t('form.leads')}</span>
      <span class="lv ellipsis num">{leadsSummary}</span>
      <span class="lchev" class:open={rf.pop === 'leads'}><Icon name="chevDown" size={12} stroke={2.4} /></span>
    </button>
    {#if badLeads.length && rf.pop !== 'leads'}
      <div class="err lerr">
        <Icon name="warn" size={12} stroke={2.6} />
        <span>
          {maxLead <= 0
            ? t('form.leadsTooClose')
            : t('form.leadsInvalid', { max: fmtDuration(store.lang, maxLead * 60_000) })}
        </span>
        <button type="button" class="lfix" onclick={() => (store.rf.leads = rf.leads.filter((m) => m <= maxLead))}>
          {t('form.leadsTrim')}
        </button>
      </div>
    {/if}

    {#if rf.pop === 'leads'}
      <div class="indent popwrap attached" use:reveal><LeadsPop /></div>
    {:else}
      {#if gOk}
        <button
          type="button"
          class="gsw"
          class:on={rf.google}
          role="switch"
          aria-checked={rf.google}
          title={t('form.googleHint')}
          onclick={() => (store.rf.google = !store.rf.google)}
        >
          <span class="gi"><GTasks size={14} /></span>
          <span class="gt">{t('form.google')}</span>
          <span class="knob"><i></i></span>
        </button>
      {/if}

      {#if rf.pop === 'link'}
        <div class="indent popwrap" use:reveal><LinkPop /></div>
      {:else}
        {#if rf.files.length}
          <div class="indent"><AttachSlider /></div>
        {/if}
        <div class="indent up" class:hot={store.dropping}>
          <div class="ut">
            <Icon name="upload" size={16} stroke={2} />
            <span>{store.dropping ? t('form.dropNow') : t('form.dropHere')}</span>
          </div>
          <div class="ub">
            <button type="button" class="pick" onclick={() => store.formPick('file')}>
              <Icon name="file" size={13} stroke={2.2} />{t('form.pickFile')}
            </button>
            <button type="button" class="sec" onclick={() => store.formPick('folder')}>
              <Icon name="folder" size={13} stroke={2.2} />{t('form.folder')}
            </button>
            <button type="button" class="sec" onclick={() => store.formTogglePop('link')}>
              <Icon name="link" size={13} stroke={2.2} />{t('form.link')}
            </button>
          </div>
          {#if rf.note}<div class="note">{rf.note}</div>{/if}
        </div>

        <div class="foot">
          <span class="keys">
            <Keycap label="Enter" />{t('form.keySave')}<span class="sp"></span><Keycap label="Esc" />{t('form.keyCancel')}
          </span>
          <span class="btns">
            <button type="button" class="btn big" onclick={() => store.formCancel()}>{t('form.cancel')}</button>
            <button
              type="button"
              class="btn big save"
              class:dim={!canSave}
              disabled={busy || (!canSave && !rf.files.length && !badLeads.length)}
              onclick={submit}
            >
              <Icon name="check" size={13} stroke={2.6} />{t('form.save')}
            </button>
          </span>
        </div>
      {/if}
    {/if}
  {/if}
</div>

<style>
  .rf {
    display: flex;
    flex-direction: column;
    gap: 10px;
    max-height: 470px;
    padding: 16px 20px 16px;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: #2a2a30 transparent;
  }
  .rf.shaking .line {
    animation: shake 0.4s ease;
  }
  .line {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .bell {
    display: grid;
    place-items: center;
    flex: none;
    width: 34px;
    height: 34px;
    border-radius: 50%;
    background: #2a2208;
    color: var(--yel);
  }
  .inp {
    flex: 1;
    min-width: 0;
    height: 40px;
    padding: 0 13px;
    border: none;
    border-radius: 12px;
    background: #0e0e11;
    box-shadow: inset 0 0 0 1px #2b2b33;
    font: 500 14.5px/1 var(--font);
    color: var(--txt);
    outline: none;
    transition: box-shadow 0.16s;
  }
  .inp:focus {
    box-shadow: inset 0 0 0 1px var(--blue-rim);
  }
  .inp.bad {
    box-shadow: inset 0 0 0 1.5px var(--red-soft);
  }
  .inp::placeholder {
    color: #5a5a63;
  }
  .err {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: -4px 0 0 44px;
    font: 400 12px/1.2 var(--font);
    color: var(--red-soft);
  }
  .indent {
    padding-left: 44px;
  }
  .chips {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    height: 34px;
    padding: 0 10px 0 7px;
    border-radius: 11px;
    white-space: nowrap;
    transition:
      background 0.16s,
      box-shadow 0.16s;
  }
  .chip.strong {
    background: #16161b;
    box-shadow: inset 0 0 0 1px #34343d;
    font: 600 13px/1 var(--font);
    color: var(--txt);
  }
  .chip.strong:hover {
    background: #1b1b21;
  }
  .chip.strong.on {
    background: #0d2422;
    box-shadow: inset 0 0 0 1.5px var(--teal);
  }
  .ci {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 7px;
    background: var(--teal-fill);
    color: var(--teal);
  }
  .chip.calm {
    padding: 0 10px;
    box-shadow: inset 0 0 0 1px #26262d;
    font: 500 12.5px/1 var(--font);
    color: #d4d4d8;
  }
  .chip.calm :global(svg:first-child) {
    color: #a78bfa;
  }
  .chip.calm.on {
    background: #1a1530;
    box-shadow: inset 0 0 0 1.5px #a78bfa;
  }
  .info {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    margin-top: -3px;
  }
  .rings {
    font: 400 12px/1.2 var(--font);
    color: var(--teal);
    min-width: 0;
  }
  .rings.past {
    color: var(--yel);
  }
  .rings.fb {
    color: var(--txt2);
  }
  .quick {
    display: flex;
    align-items: center;
    flex: none;
    height: 26px;
    padding: 0 3px;
    border-radius: 13px;
    background: var(--teal-fill);
  }
  .quick button {
    height: 22px;
    padding: 0 8px;
    border-radius: 11px;
    font: 600 11.5px/1 var(--font);
    color: #5eead4;
  }
  .quick button:hover {
    background: #12403a;
  }
  .quick i {
    width: 1px;
    height: 12px;
    background: #1e4a44;
  }
  .lsw {
    display: flex;
    align-items: center;
    gap: 8px;
    width: calc(100% - 44px);
    height: 32px;
    padding: 0 10px 0 6px;
    margin-left: 44px;
    border-radius: 11px;
    background: #0e0e11;
    box-shadow: inset 0 0 0 1px #26262d;
    color: var(--txt2);
    text-align: left;
    transition:
      background 0.16s,
      box-shadow 0.16s;
  }
  .lsw:hover {
    background: #131318;
  }
  .lsw.has {
    background: #171408;
    box-shadow: inset 0 0 0 1px rgba(250, 204, 21, 0.28);
  }
  .lsw.on {
    background: #1c1808;
    box-shadow: inset 0 0 0 1.5px var(--yel);
  }
  .lsw.bad {
    background: #241013;
    box-shadow: inset 0 0 0 1.5px var(--red-soft);
  }
  .lsw.bad .li {
    background: rgba(248, 113, 113, 0.2);
    color: var(--red-soft);
  }
  .lsw.bad .lv {
    color: #fecaca;
  }
  .lchev {
    display: grid;
    transition: transform 0.16s;
  }
  .lchev.open {
    transform: rotate(180deg);
  }
  .popwrap.attached {
    margin-top: -5px;
  }
  .lerr {
    justify-content: flex-start;
    gap: 6px;
  }
  .lerr span {
    flex: 1;
    min-width: 0;
  }
  .lfix {
    flex: none;
    height: 20px;
    padding: 0 8px;
    border-radius: 10px;
    background: rgba(248, 113, 113, 0.16);
    box-shadow: inset 0 0 0 1px rgba(248, 113, 113, 0.35);
    font: 600 10.5px/1 var(--font);
    color: #fecaca;
  }
  .lfix:hover {
    background: rgba(248, 113, 113, 0.26);
  }
  .li {
    display: grid;
    place-items: center;
    flex: none;
    width: 22px;
    height: 22px;
    border-radius: 7px;
    background: #2a2208;
    color: var(--yel);
  }
  .lt {
    flex: none;
    font: 500 12.5px/1 var(--font);
    color: #d4d4d8;
  }
  .lv {
    flex: 1;
    min-width: 0;
    text-align: right;
    font: 500 11.5px/1 var(--font);
    color: var(--dim);
  }
  .lsw.has .lv {
    color: #fde68a;
  }
  .gsw {
    display: flex;
    align-items: center;
    gap: 8px;
    width: calc(100% - 44px);
    height: 32px;
    padding: 0 8px 0 6px;
    margin-left: 44px;
    border-radius: 11px;
    background: #0e0e11;
    box-shadow: inset 0 0 0 1px #26262d;
    text-align: left;
    transition:
      background 0.16s,
      box-shadow 0.16s;
  }
  .gsw:hover {
    background: #131318;
  }
  .gsw.on {
    background: #0c1a2e;
    box-shadow: inset 0 0 0 1.5px #4285f4;
  }
  .gi {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 7px;
    background: rgba(66, 133, 244, 0.16);
    color: #8ab4f8;
  }
  .gt {
    flex: 1;
    min-width: 0;
    font: 500 12.5px/1 var(--font);
    color: #d4d4d8;
  }
  .knob {
    position: relative;
    flex: none;
    width: 30px;
    height: 17px;
    border-radius: 9px;
    background: #2e2e36;
    transition: background 0.16s;
  }
  .knob i {
    position: absolute;
    top: 2px;
    left: 2px;
    width: 13px;
    height: 13px;
    border-radius: 50%;
    background: #a1a1aa;
    transition:
      transform 0.16s,
      background 0.16s;
  }
  .on .knob {
    background: #4285f4;
  }
  .on .knob i {
    transform: translateX(13px);
    background: #fff;
  }
  .up {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 9px;
    margin-left: 44px;
    padding: 12px 12px;
    border-radius: 14px;
    border: 1.5px dashed #34343d;
    background: #09090b;
    transition:
      border-color 0.16s,
      background 0.16s;
  }
  .up.indent {
    padding-left: 12px;
  }
  .up.hot {
    border-color: var(--teal);
    background: #071a18;
  }
  .ut {
    display: flex;
    align-items: center;
    gap: 8px;
    font: 400 12.5px/1.2 var(--font);
    color: var(--txt2);
  }
  .ub {
    display: flex;
    gap: 6px;
  }
  .ub button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 30px;
    padding: 0 13px;
    border-radius: 15px;
    font: 600 12px/1 var(--font);
  }
  .pick {
    background: #7c3aed;
    color: #fff;
  }
  .pick:hover {
    background: #6d28d9;
  }
  .sec {
    background: #141418;
    box-shadow: inset 0 0 0 1px #2e2e36;
    color: #e4e4e7;
    font-weight: 500 !important;
  }
  .sec:hover {
    background: #1b1b21;
  }
  .note {
    font: 400 11.5px/1.2 var(--font);
    color: var(--yel);
  }
  .foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding-top: 2px;
  }
  .keys {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font: 400 11.5px/1 var(--font);
    color: #5a5a63;
    white-space: nowrap;
  }
  .sp {
    width: 6px;
  }
  .btns {
    display: flex;
    gap: 8px;
  }
  .btns .btn.big {
    height: 34px;
    border-radius: 17px;
  }
  .save {
    background: var(--green-hi) !important;
    box-shadow: none !important;
  }
  .save:hover {
    background: var(--green) !important;
  }
  .save.dim {
    opacity: 0.45;
  }
  @keyframes shake {
    20% {
      transform: translateX(-5px);
    }
    40% {
      transform: translateX(5px);
    }
    60% {
      transform: translateX(-3px);
    }
    80% {
      transform: translateX(2px);
    }
  }
</style>
