<script lang="ts">
  // Pop-up for an activity: speed alert (slim), "Waktunya!" reminder with its
  // attachments (click = open, right click = show in folder, missing = find
  // again), calendar event (Join for meetings), timer finished, Google re-auth.
  import { onDestroy, tick } from 'svelte';
  import { api } from '../lib/ipc';
  import { store, t } from '../lib/state.svelte';
  import { fmtClock, fmtSpan } from '../lib/format';
  import { fmtDuration } from '../lib/i18n';
  import { evVars, normHex } from '../lib/evcolor';
  import type { Attachment } from '../lib/types';
  import Icon from '../ui/Icon.svelte';
  import FileBadge from '../ui/FileBadge.svelte';

  const a = $derived(store.alertAct);
  /** The event's own colour: tints the disc, the kicker and the main button. */
  const evStyle = $derived(
    a?.source === 'calendar' ? evVars(normHex(typeof a.data?.color === 'string' ? a.data.color : null)) : '',
  );
  const speed = $derived(a && a.source === 'speed' ? store.speedAlertText(a) : null);
  /** Other reminders ringing at the same time (tap one to show it here). */
  const others = $derived(a?.source === 'reminder' && a.kind === 'due' ? store.dueList.filter((x) => x.id !== a.id) : []);

  /** Fresh attachment state (a relinked file updates the chip). */
  const files = $derived.by((): Attachment[] => {
    if (!a || a.source !== 'reminder') return [];
    const live = store.reminders.find((r) => r.id === a.data?.reminderId);
    return live?.attachments ?? (a.data?.attachments as Attachment[] | undefined) ?? [];
  });

  const sub = $derived.by(() => {
    if (!a) return '';
    const now = store.now;
    if (a.source === 'reminder') {
      const due = a.startsAt ?? now;
      const rep = (a.data?.repeat ?? 'none') as 'none';
      if (a.kind === 'soon') {
        const base = t('rem.dueIn', { d: fmtDuration(store.lang, Math.max(60_000, due - now)), t: fmtClock(due) });
        return rep !== 'none' ? `${base} · ${t(`rep.${rep}`)}` : base;
      }
      return `${t('rem.dueAt', { t: fmtClock(due) })} · ${t(`rep.${rep}`)}`;
    }
    if (a.source === 'calendar') {
      const start = a.startsAt ?? now;
      const when =
        start > now + 30_000
          ? t('cal.startsIn', { d: fmtDuration(store.lang, start - now) })
          : `${t('cal.now')} · ${fmtSpan(start, a.endsAt ?? start)}`;
      return a.subtitle && !a.actions.includes('join') ? `${when} · ${a.subtitle}` : when;
    }
    if (a.source === 'timer') {
      const next = a.data?.next as string | null;
      if (next === 'focus') return t('timer.startFocus');
      if (next) return t('timer.startBreak');
      return t('timer.again');
    }
    if (a.source === 'system' && a.kind === 'reauth') return t('reauth.sub');
    if (a.source === 'update') return t('upd.sub', { v: String(a.data?.current ?? '') });
    if (a.source === 'sysnotif') return String(a.data?.body ?? a.subtitle ?? '');
    return a.subtitle ?? '';
  });

  const timerTitle = $derived.by(() => {
    const phase = a?.data?.phase as string | undefined;
    if (phase === 'focus') return t('timer.focusDone');
    if (phase === 'break' || phase === 'long') return t('timer.breakDone');
    return t('timer.doneTitle');
  });

  let strip: HTMLDivElement | undefined = $state();
  let atEnd = $state(true);
  function onStripScroll() {
    const el = strip;
    if (el) atEnd = el.scrollLeft + el.clientWidth >= el.scrollWidth - 4;
  }
  $effect(() => {
    void files.length;
    onStripScroll();
  });
  function stripWheel(e: WheelEvent) {
    if (!strip) return;
    strip.scrollLeft += e.deltaY + e.deltaX;
  }

  // Inline quick reply for WhatsApp system notification pop-ups (UI Automation + clipboard fallback).
  const canReply = $derived(a?.source === 'sysnotif' && a.data?.appKey === 'whatsapp');
  let replying = $state(false);
  let replyText = $state('');
  let sending = $state(false);
  let replyNote = $state<{ text: string; fallback: boolean } | null>(null);
  let replyInput: HTMLInputElement | undefined = $state();
  let lastAlertId: string | null = null;
  let heldDraft = false;

  function setDraftHold(on: boolean) {
    if (on === heldDraft) return;
    heldDraft = on;
    store.draft(on);
    if (on) store.pauseTransient();
  }

  $effect(() => {
    const id = a?.id ?? null;
    if (id !== lastAlertId) {
      lastAlertId = id;
      replying = false;
      replyText = '';
      sending = false;
      replyNote = null;
      setDraftHold(false);
    }
  });

  $effect(() => {
    setDraftHold(canReply && (replying || sending || !!replyNote?.fallback));
  });

  onDestroy(() => setDraftHold(false));

  async function openReply() {
    replying = true;
    replyNote = null;
    setDraftHold(true);
    api.notchFocus().catch(() => {});
    await tick();
    replyInput?.focus();
  }

  function closeReply() {
    if (sending) return;
    replying = false;
    replyText = '';
    replyNote = null;
    setDraftHold(false);
    store.resumeTransient(4500);
  }

  async function sendReply() {
    if (!a || !canReply || sending) return;
    const text = replyText.trim();
    if (!text) return;
    sending = true;
    replyNote = null;
    const notifId = Number(a.data?.notifId ?? 0);
    const body = String(a.data?.body ?? a.subtitle ?? '');
    const sender = a.title;
    try {
      const res = await store.replySysNotif(notifId, 'whatsapp', sender, body, text);
      if (res.ok) {
        replying = false;
        replyText = '';
        replyNote = null;
        sending = false;
        setDraftHold(false);
        store.dismissTransient();
        store.toast(t('sn.sent'), sender, 'success', 2600, 'notifications');
        return;
      }
      const msg =
        res.reason === 'ambiguous_chat'
          ? t('sn.replyAmbiguous')
          : res.copied
            ? t('sn.replyFallback')
            : t('sn.replyFallbackNoCopy');
      replyNote = { text: msg, fallback: true };
    } catch {
      replyNote = { text: t('sn.replyErr'), fallback: false };
    } finally {
      sending = false;
    }
  }

  function openWhatsApp() {
    setDraftHold(false);
    replying = false;
    replyNote = null;
    store.focusSysNotifApp('whatsapp', 'WhatsApp');
    store.dismissTransient();
  }

  function dismissSysNotifAlert() {
    if (!a) return;
    setDraftHold(false);
    replying = false;
    replyNote = null;
    void store.act(a, 'dismiss');
  }

  function onAlertKey(e: KeyboardEvent) {
    if (store.view !== 'alert' || !canReply) return;
    if (e.key === 'Escape' && (replying || replyNote?.fallback)) {
      e.preventDefault();
      closeReply();
    }
  }
</script>

<svelte:window onkeydown={onAlertKey} />

{#if a && speed}
  <div class="slim">
    <span class="disc" style:--halo="#3b2e08" style:--core="var(--yel)" style:--glyph="#1c1400">
      <Icon name="bolt" size={14} />
    </span>
    <div class="txt">
      <div class="t-body-b ellipsis">{speed.title}</div>
      <div class="t-small ellipsis">{speed.sub}</div>
    </div>
    <span class="val num" class:up={speed.dir === 'up'}>{speed.dir === 'down' ? '↓' : '↑'} {speed.value}</span>
  </div>
{:else if a}
  <div class="rich {a.source}" style={evStyle}>
    <div class="top">
      {#if a.source === 'reminder'}
        <span class="disc big" class:ring={a.kind === 'due'} style:--halo="#3b2e08" style:--core="var(--yel)" style:--glyph="#1c1400">
          <Icon name="bell" size={17} stroke={2.2} />
        </span>
      {:else if a.source === 'calendar'}
        <span class="disc big" style:--halo="var(--ev-halo, #0c2533)" style:--core="var(--ev, var(--blue))" style:--glyph="var(--ev-ink, #fff)">
          <Icon name={a.actions.includes('join') ? 'video' : 'calendar'} size={16} stroke={2.2} />
        </span>
      {:else if a.source === 'timer'}
        <span class="disc big" style:--halo="#0f2a27" style:--core="#0d9488">
          <Icon name="timer" size={16} stroke={2.2} />
        </span>
      {:else if a.source === 'update'}
        <span class="disc big" style:--halo="#0c2533" style:--core="#0ea5e9">
          <Icon name="down" size={16} stroke={2.4} />
        </span>
      {:else if a.source === 'sysnotif'}
        {#if a.artwork}
          <span class="disc big appart"><img src={a.artwork} alt="" draggable="false" /></span>
        {:else}
          <span class="disc big" style:--halo="#0f2a27" style:--core="#0d9488">
            <Icon name="inbox" size={16} stroke={2.2} />
          </span>
        {/if}
      {:else}
        <span class="disc big" style:--halo="#1f2937" style:--core="#334155">
          <Icon name="google" size={16} stroke={2.4} />
        </span>
      {/if}
      <div class="txt">
        <div class="kicker">
          {#if a.source === 'reminder'}{a.kind === 'soon' ? t('rem.soon') : t('rem.due')}{#if others.length}<span class="cnt">{t('rem.dueCount', { n: others.length + 1 })}</span>{/if}{:else if a.source === 'calendar'}{t('page.calendar')}{:else if a.source === 'timer'}{t('timer.kicker')}{:else if a.source === 'update'}{t('upd.kicker')}{:else if a.source === 'sysnotif'}{String(a.data?.appName ?? t('sn.title'))}{#if a.data?.important}<span class="impstar">★</span>{/if}{:else}Google{/if}
        </div>
        <div class="t-title ellipsis">
          {a.source === 'system'
            ? t('reauth.title')
            : a.source === 'timer'
              ? timerTitle
              : a.source === 'update'
                ? t('upd.title', { v: a.title })
                : a.title}
        </div>
        {#if sub}
          <div class="t-small" class:ellipsis={a.source !== 'sysnotif'} class:snbody={a.source === 'sysnotif'}>{sub}</div>
        {/if}
      </div>
    </div>

    {#if files.length}
      <div class="files">
        <div class="fh">
          <span class="tag">{t('form.attachments', { n: files.length })}</span>
          <span class="hint">{t('att.hint')}</span>
        </div>
        <div class="wrap" class:fade={!atEnd}>
          <div class="strip" bind:this={strip} onscroll={onStripScroll} onwheel={stripWheel}>
            {#each files as f (f.id)}
              <button
                type="button"
                class="chip"
                class:missing={f.missing}
                title={f.target}
                onclick={() => store.openAttachment(f)}
                oncontextmenu={(e: MouseEvent) => {
                  e.preventDefault();
                  e.stopPropagation();
                  store.revealAttachment(f);
                }}
              >
                <FileBadge kind={f.kind} target={f.target} size={24} missing={f.missing} />
                <span class="ellipsis">{f.missing ? t('att.missing', { name: f.name }) : f.name}</span>
              </button>
            {/each}
          </div>
        </div>
      </div>
    {/if}

    {#if others.length}
      <div class="others">
        <span class="tag">{t('rem.alsoDue')}</span>
        {#each others.slice(0, 3) as o (o.id)}
          <button type="button" class="other" title={o.title} onclick={() => store.showAlert(o)}>
            <i class="odot"></i><span class="ellipsis">{o.title}</span>
          </button>
        {/each}
        {#if others.length > 3}<span class="tag">+{others.length - 3}</span>{/if}
      </div>
    {/if}

    {#if canReply && (replying || replyNote)}
      <div class="rwrap" data-nodrag>
        {#if replying}
          <div class="rbox" class:busy={sending}>
            <input
              bind:this={replyInput}
              class="rinp"
              type="text"
              autocomplete="off"
              maxlength="2000"
              disabled={sending}
              placeholder={t('sn.replyPh', { name: a.title })}
              bind:value={replyText}
              onkeydown={(e: KeyboardEvent) => {
                if (e.key === 'Enter' && !e.shiftKey) {
                  e.preventDefault();
                  void sendReply();
                } else if (e.key === 'Escape') {
                  e.preventDefault();
                  closeReply();
                }
              }}
            />
            <button
              type="button"
              class="rsend"
              disabled={sending || !replyText.trim()}
              title={sending ? t('sn.sending') : t('sn.send')}
              aria-label={sending ? t('sn.sending') : t('sn.send')}
              onclick={() => void sendReply()}
            >
              <Icon name="send" size={12} stroke={2.3} />
              <span>{sending ? t('sn.sending') : t('sn.send')}</span>
            </button>
          </div>
        {/if}
        {#if replyNote}
          <div class="rnote" class:warn={replyNote.fallback}>
            <span class="rntxt">{replyNote.text}</span>
          </div>
        {/if}
      </div>
    {/if}

    <div class="row">
      {#if a.source === 'reminder'}
        {#if a.kind === 'soon'}
          <button type="button" class="btn big" onclick={() => store.act(a, 'dismiss')}>{t('cal.dismiss')}</button>
        {:else}
          <button type="button" class="btn big" onclick={() => store.act(a, 'snooze')}>
            <Icon name="snooze" size={14} />{t('rem.snooze', { n: store.settings.snoozeMinutes })}
          </button>
        {/if}
        <button type="button" class="btn big ok" onclick={() => store.act(a, 'done')}>
          <Icon name="check" size={14} stroke={2.6} />{t('rem.done')}
        </button>
      {:else if a.source === 'calendar'}
        <button type="button" class="btn big" onclick={() => store.act(a, 'dismiss')}>{t('cal.dismiss')}</button>
        {#if a.actions.includes('join')}
          <button type="button" class="btn big ok" onclick={() => store.act(a, 'join')}>
            <Icon name="video" size={13} />{t('cal.join')}
          </button>
        {:else if a.actions.includes('open')}
          <button type="button" class="btn big primary" onclick={() => store.act(a, 'open')}>
            <Icon name="link" size={13} />{t('cal.open')}
          </button>
        {/if}
      {:else if a.source === 'timer'}
        <button type="button" class="btn big" onclick={() => store.act(a, 'dismiss')}>{t('cal.dismiss')}</button>
        {#if a.actions.includes('next')}
          <button type="button" class="btn big ok" onclick={() => store.act(a, 'next')}>
            <Icon name="play" size={12} />{a.data?.next === 'focus' ? t('timer.startFocus') : t('timer.startBreak')}
          </button>
        {:else}
          <button type="button" class="btn big ok" onclick={() => store.act(a, 'restart')}>
            <Icon name="reset" size={13} />{t('timer.again')}
          </button>
        {/if}
      {:else if a.source === 'update'}
        <button type="button" class="btn big" onclick={() => store.act(a, 'dismiss')}>{t('reauth.later')}</button>
        <button type="button" class="btn big ok" onclick={() => store.act(a, 'install')}>
          <Icon name="down" size={14} stroke={2.4} />{t('upd.install')}
        </button>
      {:else if a.source === 'sysnotif'}
        {#if canReply && replying}
          <button type="button" class="btn big" disabled={sending} onclick={closeReply}>{t('form.cancel')}</button>
          <button
            type="button"
            class="btn big"
            class:wa={!!replyNote?.fallback}
            class:primary={!replyNote?.fallback}
            onclick={openWhatsApp}
          >
            <Icon name="ext" size={12} stroke={2.4} />{t('sn.openWa')}
          </button>
        {:else}
          <button type="button" class="btn big" onclick={dismissSysNotifAlert}>{t('cal.dismiss')}</button>
          {#if canReply}
            <button type="button" class="btn big wa" onclick={() => void openReply()}>
              <Icon name="reply" size={13} stroke={2.4} />{t('sn.reply')}
            </button>
          {/if}
          <button type="button" class="btn big primary" onclick={() => store.act(a, 'focus')}>
            <Icon name="ext" size={12} stroke={2.4} />{t('sn.openApp')}
          </button>
        {/if}
      {:else}
        <button type="button" class="btn big" onclick={() => store.act(a, 'dismiss')}>{t('reauth.later')}</button>
        <button type="button" class="btn big primary" onclick={() => store.act(a, 'settings')}>
          {t('reauth.settings')}
        </button>
      {/if}
    </div>
  </div>
{/if}

<style>
  .slim {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    gap: 11px;
    padding: 0 18px 0 11px;
  }
  .slim .disc {
    width: 34px;
    height: 34px;
  }
  .txt {
    flex: 1;
    min-width: 0;
  }
  .val {
    flex: none;
    font: 600 13px/1 var(--font);
    color: var(--teal);
  }
  .val.up {
    color: var(--purp);
  }
  .rich {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 16px 16px 14px;
  }
  .top {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .disc.big {
    width: 40px;
    height: 40px;
  }
  .kicker {
    font: 700 10px/1 var(--font);
    letter-spacing: 0.09em;
    text-transform: uppercase;
    color: var(--yel);
    margin-bottom: 4px;
  }
  .calendar .kicker {
    color: var(--ev-fg, var(--blue-rim));
  }
  .timer .kicker {
    color: var(--teal);
  }
  .system .kicker {
    color: var(--txt2);
  }
  .sysnotif .kicker {
    color: var(--teal);
  }
  .impstar {
    margin-left: 5px;
    color: var(--yel);
  }
  .appart {
    background: #17171d !important;
    box-shadow: inset 0 0 0 1px #2a2a33;
  }
  .appart img {
    width: 26px;
    height: 26px;
    border-radius: 6px;
    object-fit: contain;
  }
  .snbody {
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    line-height: 1.3;
    word-break: break-word;
  }
  .disc.ring {
    animation: ring 1.4s ease-out infinite;
  }
  .files {
    display: flex;
    flex-direction: column;
    gap: 7px;
  }
  .fh {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .hint {
    font: 400 10.5px/1 var(--font);
    color: var(--dim);
    white-space: nowrap;
  }
  .wrap {
    position: relative;
  }
  .wrap.fade::after {
    content: '';
    position: absolute;
    top: 0;
    right: 0;
    bottom: 0;
    width: 48px;
    background: linear-gradient(90deg, rgba(0, 0, 0, 0), #000);
    pointer-events: none;
  }
  .strip {
    display: flex;
    gap: 6px;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .strip::-webkit-scrollbar {
    display: none;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    flex: none;
    max-width: 230px;
    height: 36px;
    padding: 0 12px 0 6px;
    border-radius: 12px;
    background: #111115;
    box-shadow: inset 0 0 0 1px #22222a;
    font: 500 12.5px/1 var(--font);
    color: var(--txt);
  }
  .chip:hover {
    background: #17171c;
  }
  .chip.missing {
    box-shadow: inset 0 0 0 1px #854d0e;
    color: #fde68a;
  }
  .row {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  .row .btn.big {
    height: 34px;
    border-radius: 17px;
  }
  /* "Open" on an event wears the event's colour. */
  .calendar .row .btn.big.primary {
    background: var(--ev, var(--blue));
    color: var(--ev-ink, #fff);
  }
  .cnt {
    margin-left: 6px;
    padding: 1px 6px;
    border-radius: 8px;
    background: #3b2e08;
    color: var(--yel);
  }
  .others {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .other {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    max-width: 150px;
    height: 24px;
    padding: 0 10px;
    border-radius: 12px;
    background: #17150b;
    box-shadow: inset 0 0 0 1px #3b2e08;
    color: #fde68a;
    font: 500 11.5px/1 var(--font);
  }
  .other:hover {
    background: #221d0a;
  }
  .odot {
    flex: none;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--yel);
  }
  .btn.big.wa {
    background: rgba(34, 197, 94, 0.16);
    box-shadow: inset 0 0 0 1px rgba(74, 222, 128, 0.36);
    color: #86efac;
  }
  .btn.big.wa:hover {
    background: rgba(34, 197, 94, 0.26);
  }
  .rwrap {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .rbox {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 34px;
    padding: 0 4px 0 11px;
    border-radius: 17px;
    background: #0e0e13;
    box-shadow: inset 0 0 0 1px #272730;
  }
  .rbox:focus-within {
    box-shadow: inset 0 0 0 1px #4ade80;
  }
  .rbox.busy {
    opacity: 0.72;
  }
  .rinp {
    flex: 1;
    min-width: 0;
    background: none;
    border: none;
    outline: none;
    font: 400 12.5px/1 var(--font);
    color: var(--txt);
  }
  .rinp::placeholder {
    color: var(--dim);
  }
  .rsend {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex: none;
    height: 26px;
    padding: 0 11px;
    border-radius: 13px;
    background: #22c55e;
    color: #04210f;
    font: 700 11.5px/1 var(--font);
    transition:
      background 0.14s,
      opacity 0.14s;
  }
  .rsend:hover:not(:disabled) {
    background: #4ade80;
  }
  .rsend:disabled {
    opacity: 0.42;
    cursor: default;
  }
  .rnote {
    padding: 6px 10px;
    border-radius: 10px;
    background: rgba(239, 68, 68, 0.12);
    box-shadow: inset 0 0 0 1px rgba(248, 113, 113, 0.3);
    font: 400 11px/1.3 var(--font);
    color: #fca5a5;
  }
  .rnote.warn {
    background: rgba(250, 204, 21, 0.11);
    box-shadow: inset 0 0 0 1px rgba(250, 204, 21, 0.28);
    color: #fde68a;
  }
</style>
