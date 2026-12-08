<script lang="ts">
  // Reusable advance-reminder chips + inline number/unit adder (min / hour / day / week, max 5).
  import { store, t } from '../lib/state.svelte';
  import { fmtDuration } from '../lib/i18n';
  import { LEAD_UNITS, MAX_REMINDERS, addLead, removeLead, splitLead, toMinutes, type LeadUnit } from '../lib/remind';
  import Icon from './Icon.svelte';

  interface Props {
    leads: number[];
    emptyText: string;
    hint?: string;
    fullText?: string;
    disabled?: boolean;
    /** Optional upper bound in minutes (e.g. strictly shorter than a one-off reminder's remaining time). */
    maxMin?: number | null;
    /** Open the number + unit row right away (handy inside a dedicated popover). */
    startOpen?: boolean;
  }

  let {
    leads = $bindable<number[]>([]),
    emptyText,
    hint = '',
    fullText = '',
    disabled = false,
    maxMin = null,
    startOpen = false,
  }: Props = $props();

  let adding = $state(false);
  let amount = $state('10');
  let unit = $state<LeadUnit>('min');
  let err = $state('');

  const capped = $derived(maxMin !== null && maxMin !== undefined);
  const tooClose = $derived(capped && (maxMin as number) <= 0);
  const badList = $derived(capped ? leads.filter((m) => m > (maxMin as number)) : []);
  const maxLabel = $derived(capped && (maxMin as number) > 0 ? fmtDuration(store.lang, (maxMin as number) * 60_000) : '');

  $effect(() => {
    if (startOpen && leads.length < MAX_REMINDERS && !tooClose) adding = true;
  });

  function leadLabel(min: number): string {
    const { n, unit: u } = splitLead(min);
    return t(`cmp.before.${u}`, { n });
  }

  function commit() {
    err = '';
    if (tooClose) {
      err = t('form.leadsTooClose');
      return;
    }
    const mins = toMinutes(Number(amount), unit);
    if (!mins) {
      err = t('cmp.remTooFar');
      return;
    }
    if (capped && mins > (maxMin as number)) {
      err = t('form.leadsExceed', { max: maxLabel });
      return;
    }
    if (leads.length >= MAX_REMINDERS && !leads.includes(mins)) {
      err = fullText || t('form.leadsFull');
      return;
    }
    leads = addLead(leads, mins);
    if (!startOpen || leads.length >= MAX_REMINDERS) adding = false;
  }

  function drop(m: number) {
    leads = removeLead(leads, m);
    err = '';
  }

  function dropInvalid() {
    if (!capped) return;
    leads = leads.filter((m) => m <= (maxMin as number));
    err = '';
  }
</script>

<div class="le">
  <div class="chips">
    {#each leads as m (m)}
      {@const bad = capped && m > (maxMin as number)}
      <span class="chip" class:bad>
        <Icon name={bad ? 'warn' : 'bell'} size={10} stroke={2.3} />
        <span>{leadLabel(m)}</span>
        <button type="button" aria-label={t('cmp.remRemove')} onclick={() => drop(m)} {disabled}>
          <Icon name="close" size={9} stroke={2.8} />
        </button>
      </span>
    {:else}
      <span class="empty">{emptyText}</span>
    {/each}
    {#if !adding && leads.length < MAX_REMINDERS && !tooClose}
      <button type="button" class="add" onclick={() => { adding = true; err = ''; }} {disabled}>
        <Icon name="plus" size={10} stroke={2.8} />{t('cmp.remAdd')}
      </button>
    {/if}
  </div>

  {#if badList.length}
    <div class="badrow">
      <span class="err">{tooClose ? t('form.leadsTooClose') : t('form.leadsInvalid', { max: maxLabel })}</span>
      <button type="button" class="fix" onclick={dropInvalid} {disabled}>{t('form.leadsTrim')}</button>
    </div>
  {:else if tooClose}
    <div class="err">{t('form.leadsTooClose')}</div>
  {/if}

  {#if adding && leads.length < MAX_REMINDERS && !tooClose}
    <div class="row">
      <input
        class="field num qty"
        type="number"
        min="1"
        max={capped ? (maxMin as number) : 40320}
        aria-label={t('cmp.remAmount')}
        bind:value={amount}
        {disabled}
        oninput={() => (err = '')}
        onkeydown={(e) => {
          if (e.key === 'Enter') {
            e.preventDefault();
            e.stopPropagation();
            commit();
          } else if (e.key === 'Escape' && !startOpen) {
            e.preventDefault();
            e.stopPropagation();
            adding = false;
            err = '';
          }
        }}
      />
      <span class="units">
        {#each LEAD_UNITS as u (u)}
          <button type="button" class:on={unit === u} onclick={() => { unit = u; err = ''; }} {disabled}>
            {t(`cmp.u.${u}`)}
          </button>
        {/each}
      </span>
      <button type="button" class="btn okbtn primary" onclick={commit} {disabled}>{t('cmp.remOk')}</button>
    </div>
  {/if}

  {#if err}<div class="err">{err}</div>{/if}
  {#if hint && !tooClose}<div class="hint">{hint}</div>{/if}
</div>

<style>
  .le {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 5px;
    min-height: 22px;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 23px;
    padding: 0 5px 0 8px;
    border-radius: 12px;
    background: #241e09;
    box-shadow: inset 0 0 0 1px rgba(250, 204, 21, 0.28);
    font: 500 11px/1 var(--font);
    color: #fde68a;
  }
  .chip.bad {
    background: #2a1215;
    box-shadow: inset 0 0 0 1px rgba(248, 113, 113, 0.45);
    color: #fecaca;
  }
  .chip button {
    display: grid;
    place-items: center;
    width: 15px;
    height: 15px;
    border-radius: 50%;
    color: rgba(253, 230, 138, 0.7);
  }
  .chip.bad button {
    color: rgba(254, 202, 202, 0.75);
  }
  .chip button:hover {
    background: rgba(250, 204, 21, 0.18);
    color: #fff;
  }
  .badrow {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .fix {
    flex: none;
    height: 20px;
    padding: 0 8px;
    border-radius: 10px;
    background: rgba(248, 113, 113, 0.16);
    box-shadow: inset 0 0 0 1px rgba(248, 113, 113, 0.35);
    font: 600 10.5px/1 var(--font);
    color: #fecaca;
  }
  .fix:hover:not(:disabled) {
    background: rgba(248, 113, 113, 0.26);
  }
  .empty {
    font: 400 11px/1.2 var(--font);
    color: var(--dim);
  }
  .add {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    height: 23px;
    padding: 0 8px;
    border-radius: 12px;
    background: rgba(56, 189, 248, 0.12);
    box-shadow: inset 0 0 0 1px rgba(56, 189, 248, 0.28);
    font: 600 10.5px/1 var(--font);
    color: var(--blue-rim);
  }
  .add:hover:not(:disabled) {
    background: rgba(56, 189, 248, 0.2);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 5px;
  }
  .qty {
    width: 50px;
    height: 26px;
    padding: 0 6px;
    text-align: center;
  }
  .units {
    display: inline-flex;
    flex: 1;
    gap: 2px;
    padding: 2px;
    border-radius: 9px;
    background: #0b0b0d;
    box-shadow: inset 0 0 0 1px #26262c;
  }
  .units button {
    flex: 1;
    height: 22px;
    padding: 0 4px;
    border-radius: 7px;
    font: 500 11px/1 var(--font);
    color: var(--muted);
  }
  .units button.on {
    background: #232329;
    color: var(--txt);
    font-weight: 600;
  }
  .okbtn {
    height: 26px;
    min-width: 0;
    padding: 0 10px;
    font-size: 11.5px;
  }
  .err {
    font: 500 11px/1.3 var(--font);
    color: var(--red-soft);
  }
  .hint {
    font: 400 10.5px/1.35 var(--font);
    color: var(--dim);
  }
</style>
