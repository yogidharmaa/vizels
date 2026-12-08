<script lang="ts">
  // Notifications: live Windows system toasts (WhatsApp, Discord, Chrome, etc.)
  // via UserNotificationListener + Task Manager running apps picker so users
  // decide which Important apps pop the notch open.
  import { onDestroy, tick } from 'svelte';
  import { api } from '../lib/ipc';
  import { store, t } from '../lib/state.svelte';
  import { fmtWhen } from '../lib/i18n';
  import type { RunningApp, SysNotifItem } from '../lib/types';
  import Icon from '../ui/Icon.svelte';
  import IconButton from '../ui/IconButton.svelte';
  import { noticeOut } from '../lib/transitions';

  let tab = $state<'feed' | 'apps'>('feed');
  let onlyImportant = $state(false);
  let query = $state('');
  let showBg = $state(false);
  let apps = $state.raw<RunningApp[]>([]);
  let loadingApps = $state(false);
  let spinning = $state(false);
  let searchFocused = $state(false);
  let held = false;

  // Inline quick reply for WhatsApp notifications inside the inbox.
  let replyId = $state<number | null>(null);
  let replyText = $state('');
  let sending = $state(false);
  let replyStatus = $state<{ id: number; kind: 'ok' | 'fallback' | 'err'; text: string } | null>(null);
  let replyInput: HTMLInputElement | undefined = $state();
  let statusTimer: ReturnType<typeof setTimeout> | undefined;
  let heldDraft = false;

  const snap = $derived(store.sysnotif);
  const allowed = $derived(snap.access === 'allowed');
  const importantKeys = $derived(store.settings.sysNotifApps);
  const allItems = $derived(snap.items);
  const impCount = $derived(allItems.filter((i) => i.important).length);
  const items = $derived(onlyImportant ? allItems.filter((i) => i.important) : allItems);

  const popupMode = $derived<'off' | 'all' | 'imp'>(
    !store.settings.sysNotifPopup ? 'off' : store.settings.sysNotifAllPopup ? 'all' : 'imp',
  );

  async function cyclePopupMode() {
    if (popupMode === 'imp') {
      await store.saveNow({ sysNotifPopup: true, sysNotifAllPopup: true });
    } else if (popupMode === 'all') {
      await store.saveNow({ sysNotifPopup: false, sysNotifAllPopup: false });
    } else {
      await store.saveNow({ sysNotifPopup: true, sysNotifAllPopup: false });
    }
  }

  let appSeq = 0;
  async function loadApps() {
    const seq = ++appSeq;
    loadingApps = true;
    try {
      const list = await api.sysnotifApps(showBg);
      if (seq === appSeq) apps = list;
    } catch {
      /* ignore transient scan errors */
    } finally {
      if (seq === appSeq) loadingApps = false;
    }
  }

  $effect(() => {
    void showBg;
    void importantKeys;
    if (tab === 'apps') void loadApps();
  });

  function setHold(on: boolean) {
    if (on === held) return;
    held = on;
    store.hold(on);
  }
  function setDraftHold(on: boolean) {
    if (on === heldDraft) return;
    heldDraft = on;
    store.draft(on);
  }
  $effect(() => {
    setHold(searchFocused);
  });
  $effect(() => {
    setDraftHold(replyId !== null || sending);
  });
  onDestroy(() => {
    clearTimeout(statusTimer);
    setHold(false);
    setDraftHold(false);
  });

  async function toggleReply(it: SysNotifItem) {
    if (sending) return;
    if (replyId === it.id) {
      replyId = null;
      replyText = '';
      return;
    }
    replyId = it.id;
    replyText = '';
    if (replyStatus?.id === it.id) replyStatus = null;
    setDraftHold(true);
    api.notchFocus().catch(() => {});
    await tick();
    replyInput?.focus();
  }

  function closeReply() {
    if (sending) return;
    replyId = null;
    replyText = '';
  }

  async function sendReply(it: SysNotifItem) {
    const text = replyText.trim();
    if (!text || sending) return;
    sending = true;
    clearTimeout(statusTimer);
    replyStatus = null;
    try {
      const res = await store.replySysNotif(it.id, 'whatsapp', it.title, it.body, text);
      if (res.ok) {
        replyId = null;
        replyText = '';
        replyStatus = { id: it.id, kind: 'ok', text: t('sn.sentTo', { name: it.title }) };
        statusTimer = setTimeout(() => {
          if (replyStatus?.id === it.id && replyStatus.kind === 'ok') replyStatus = null;
        }, 3200);
      } else {
        const msg =
          res.reason === 'ambiguous_chat'
            ? t('sn.replyAmbiguous')
            : res.copied
              ? t('sn.replyFallback')
              : t('sn.replyFallbackNoCopy');
        replyStatus = { id: it.id, kind: 'fallback', text: msg };
      }
    } catch {
      replyStatus = { id: it.id, kind: 'err', text: t('sn.replyErr') };
    } finally {
      sending = false;
    }
  }

  function onPageKey(e: KeyboardEvent) {
    if (store.view === 'expanded' && store.activePage === 'notifications' && e.key === 'Escape' && replyId !== null) {
      e.preventDefault();
      closeReply();
    }
  }

  function refresh() {
    spinning = true;
    store.refreshSysNotif();
    if (tab === 'apps') void loadApps();
    setTimeout(() => (spinning = false), 700);
  }

  const filteredApps = $derived.by(() => {
    const q = query.trim().toLowerCase();
    const list = apps.map((a) => ({ ...a, important: importantKeys.includes(a.key) }));
    if (!q) return list;
    return list.filter(
      (a) => a.name.toLowerCase().includes(q) || a.exe.toLowerCase().includes(q) || a.key.includes(q),
    );
  });
  const secImp = $derived(filteredApps.filter((a) => a.important));
  const secRun = $derived(filteredApps.filter((a) => !a.important && a.running));
  const secSeen = $derived(filteredApps.filter((a) => !a.important && !a.running));

  const PALETTE = ['#0d9488', '#0284c7', '#4f46e5', '#9333ea', '#db2777', '#d97706', '#16a34a', '#e11d48'];
  function badgeColor(key: string): string {
    let h = 0;
    for (let i = 0; i < key.length; i++) h = (h * 31 + key.charCodeAt(i)) >>> 0;
    return PALETTE[h % PALETTE.length];
  }
  function initial(name: string): string {
    return (name.trim()[0] ?? '?').toUpperCase();
  }

  function ago(at: number): string {
    if (!at) return '';
    const d = store.now - at;
    if (d < 60_000) return t('notif.justNow');
    if (d < 3_600_000) return t('notif.minAgo', { n: Math.floor(d / 60_000) });
    if (d < 86_400_000) return t('notif.hourAgo', { n: Math.floor(d / 3_600_000) });
    return fmtWhen(store.lang, at, store.now);
  }
</script>

<svelte:window onkeydown={onPageKey} />

{#snippet appRow(a: RunningApp)}
  <div class="arow" class:imp={a.important}>
    <span class="av" style:--bg={badgeColor(a.key || a.name)}>
      {#if a.icon}
        <img src={a.icon} alt="" draggable="false" />
      {:else}
        <b>{initial(a.name)}</b>
      {/if}
      {#if a.running}<i class="rdot" class:bg={!a.hasWindow} title={a.hasWindow ? t('sn.running') : t('sn.bg')}></i>{/if}
    </span>
    <span class="amain">
      <span class="attl ellipsis">{a.name}</span>
      <span class="ameta ellipsis">
        {#if a.running}
          <span class="st on">{a.hasWindow ? t('sn.running') : t('sn.bg')}</span>
        {:else}
          <span class="st">{t('sn.closed')}</span>
        {/if}
        {#if a.exe && a.exe.toLowerCase() !== a.name.toLowerCase()}
          · {a.exe}.exe
        {/if}
        {#if a.notifCount > 0}
          · <span class="nc num">{a.notifCount}</span>
        {/if}
      </span>
    </span>
    <button
      type="button"
      class="star"
      class:on={a.important}
      title={a.important ? t('sn.unmarkImp') : t('sn.markImp')}
      aria-label={a.important ? t('sn.unmarkImp') : t('sn.markImp')}
      aria-pressed={a.important}
      onclick={() => void store.toggleImportantApp(a.key)}
    >
      <Icon name={a.important ? 'starFill' : 'star'} size={13} stroke={2.1} />
    </button>
  </div>
{/snippet}

<div class="page">
  <header class="ph">
    <span class="pt">
      {t('sn.title')}
      {#if allowed && allItems.length}
        <span class="sub num">{allItems.length}</span>
      {/if}
    </span>
    <span class="acts">
      {#if tab === 'feed' && allowed && allItems.length}
        <button type="button" class="pill" onclick={() => void store.clearSysNotif()}>
          {t('sn.clearAll')}
        </button>
      {/if}
      <IconButton icon="sync" title={t('sn.refresh')} size={26} spin={spinning || loadingApps} onclick={refresh} />
    </span>
  </header>

  <div class="tabs">
    <div class="seg" role="tablist">
      <button type="button" role="tab" aria-selected={tab === 'feed'} class:on={tab === 'feed'} onclick={() => (tab = 'feed')}>
        <Icon name="inbox" size={11} stroke={2.3} />{t('sn.tabFeed')}<b class="cnt num">{allItems.length}</b>
      </button>
      <button type="button" role="tab" aria-selected={tab === 'apps'} class="ap" class:on={tab === 'apps'} onclick={() => (tab = 'apps')}>
        <Icon name="star" size={11} stroke={2.3} />{t('sn.tabApps')}<b class="cnt num">{importantKeys.length}</b>
      </button>
    </div>
    <span class="sp"></span>
    {#if tab === 'feed' && allowed}
      <button
        type="button"
        class="pill fbtn"
        class:on={onlyImportant}
        onclick={() => (onlyImportant = !onlyImportant)}
      >
        <Icon name={onlyImportant ? 'starFill' : 'star'} size={10} stroke={2.3} />
        {onlyImportant ? t('sn.important') : t('sn.all')}{#if impCount > 0}<span class="num">· {impCount}</span>{/if}
      </button>
    {:else if tab === 'apps'}
      <button type="button" class="pill mode {popupMode}" onclick={() => void cyclePopupMode()}>
        {popupMode === 'imp' ? t('sn.modeImp') : popupMode === 'all' ? t('sn.modeAll') : t('sn.modeOff')}
      </button>
    {/if}
  </div>

  {#if tab === 'feed'}
    {#if !allowed}
      <div class="perm">
        <span class="pic"><Icon name="inbox" size={18} stroke={2} /></span>
        <div class="t-body-b">{t('sn.needAccess')}</div>
        <div class="t-small msg">{t('sn.needAccessDesc')}</div>
        <div class="pbtns">
          <button type="button" class="btn-grad allow" onclick={() => void store.requestSysNotifAccess()}>
            {t('sn.allow')}
          </button>
          <button type="button" class="btn" onclick={() => store.openUrl('ms-settings:privacy-notifications')}>
            {t('sn.openWinSet')}<Icon name="ext" size={10} stroke={2.3} />
          </button>
        </div>
      </div>
    {:else}
      <div class="scroll list">
        {#each items as it (it.id)}
          <div class="card-n" class:imp={it.important} class:ropen={replyId === it.id} out:noticeOut|global>
            <div class="crow">
              <button
                type="button"
                class="nhit"
                onclick={() => store.focusSysNotifApp(it.appKey, it.appName)}
              >
                <span class="av" style:--bg={badgeColor(it.appKey || it.appName)}>
                  {#if it.icon}
                    <img src={it.icon} alt="" draggable="false" />
                  {:else}
                    <b>{initial(it.appName)}</b>
                  {/if}
                  {#if it.running}<i class="rdot" title={t('sn.running')}></i>{/if}
                </span>
                <span class="nmain">
                  <span class="ntop">
                    <span class="napp ellipsis">{it.appName}</span>
                    {#if it.createdAt}<span class="ntime num">{ago(it.createdAt)}</span>{/if}
                  </span>
                  <span class="nttl ellipsis">{it.title}</span>
                  {#if it.body}
                    <span class="nbody">{it.body}</span>
                  {/if}
                </span>
              </button>
              <span class="nacts">
                {#if it.appKey === 'whatsapp'}
                  <button
                    type="button"
                    class="rchip"
                    class:on={replyId === it.id}
                    title={t('sn.replyPh', { name: it.title })}
                    onclick={() => void toggleReply(it)}
                  >
                    <Icon name="reply" size={10} stroke={2.4} />{t('sn.reply')}
                  </button>
                {/if}
                {#if it.appKey}
                  <button
                    type="button"
                    class="star sm"
                    class:on={it.important}
                    title={it.important ? t('sn.unmarkImp') : t('sn.markImp')}
                    aria-label={it.important ? t('sn.unmarkImp') : t('sn.markImp')}
                    aria-pressed={it.important}
                    onclick={() => void store.toggleImportantApp(it.appKey)}
                  >
                    <Icon name={it.important ? 'starFill' : 'star'} size={11} stroke={2.2} />
                  </button>
                {/if}
                <button
                  type="button"
                  class="nx"
                  title={t('notif.dismiss')}
                  aria-label={t('notif.dismiss')}
                  onclick={() => void store.dismissSysNotif(it.id)}
                >
                  <Icon name="close" size={10} stroke={2.6} />
                </button>
              </span>
            </div>
            {#if replyId === it.id}
              <div class="rwrap">
                <div class="rbox" class:busy={sending}>
                  <input
                    bind:this={replyInput}
                    class="rinp"
                    type="text"
                    autocomplete="off"
                    maxlength="2000"
                    disabled={sending}
                    placeholder={t('sn.replyPh', { name: it.title })}
                    bind:value={replyText}
                    onkeydown={(e: KeyboardEvent) => {
                      if (e.key === 'Enter' && !e.shiftKey) {
                        e.preventDefault();
                        void sendReply(it);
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
                    onclick={() => void sendReply(it)}
                  >
                    <Icon name="send" size={11} stroke={2.4} />
                    <span>{sending ? '…' : t('sn.send')}</span>
                  </button>
                </div>
              </div>
            {/if}
            {#if replyStatus?.id === it.id}
              <div class="rst {replyStatus.kind}">
                <span class="rst-txt">{replyStatus.text}</span>
                {#if replyStatus.kind === 'fallback'}
                  <button
                    type="button"
                    class="rst-open"
                    onclick={() => store.focusSysNotifApp(it.appKey, it.appName)}
                  >
                    {t('sn.openWa')}<Icon name="ext" size={9} stroke={2.5} />
                  </button>
                {/if}
                <button type="button" class="nx rst-x" aria-label={t('notif.dismiss')} onclick={() => (replyStatus = null)}>
                  <Icon name="close" size={9} stroke={2.6} />
                </button>
              </div>
            {/if}
          </div>
        {:else}
          <div class="empty">
            <span class="eic"><Icon name="inbox" size={17} /></span>
            <div class="t-body-b">{onlyImportant ? t('sn.emptyImp') : t('sn.empty')}</div>
            <div class="t-small msg">{t('sn.emptyHint')}</div>
            <button type="button" class="pill pickbtn" onclick={() => (tab = 'apps')}>
              <Icon name="star" size={11} stroke={2.3} />{t('sn.pickApps')}
            </button>
          </div>
        {/each}
      </div>
    {/if}
  {:else}
    <div class="sbar">
      <span class="sic"><Icon name="search" size={12} stroke={2.3} /></span>
      <input
        class="sinp"
        type="text"
        spellcheck="false"
        autocomplete="off"
        placeholder={t('sn.searchPh')}
        bind:value={query}
        onfocus={() => (searchFocused = true)}
        onblur={() => (searchFocused = false)}
      />
      {#if query}
        <button type="button" class="nx" aria-label={t('set.clear')} onclick={() => (query = '')}>
          <Icon name="close" size={10} stroke={2.6} />
        </button>
      {/if}
    </div>
    <div class="hint">{t('sn.appsHint')}</div>
    <div class="scroll list">
      {#if secImp.length}
        <div class="sec tag imp">{t('sn.secImp')} · {secImp.length}</div>
        {#each secImp as a (a.key)}{@render appRow(a)}{/each}
      {/if}
      {#if secRun.length}
        <div class="sec tag">{t('sn.secRun')} · {secRun.length}</div>
        {#each secRun as a (a.key)}{@render appRow(a)}{/each}
      {/if}
      {#if secSeen.length}
        <div class="sec tag">{t('sn.secSeen')} · {secSeen.length}</div>
        {#each secSeen as a (a.key)}{@render appRow(a)}{/each}
      {/if}
      {#if !filteredApps.length && !loadingApps}
        <div class="none t-small">{t('sn.noApps')}</div>
      {/if}
      <button type="button" class="pill bgbtn" class:on={showBg} onclick={() => (showBg = !showBg)}>
        {t('sn.showBg')}
      </button>
    </div>
  {/if}
</div>

<style>
  .sub {
    margin-left: 6px;
    padding: 2px 6px;
    border-radius: 8px;
    background: var(--surface-hi);
    font: 700 10.5px/1 var(--font);
    color: var(--txt2);
  }
  .acts {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .tabs {
    display: flex;
    align-items: center;
    gap: 8px;
    flex: none;
  }
  .seg {
    display: inline-flex;
    gap: 3px;
    padding: 3px;
    border-radius: 15px;
    background: var(--surface);
  }
  .seg button {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 26px;
    padding: 0 10px 0 9px;
    border-radius: 12px;
    font: 600 12px/1 var(--font);
    color: var(--txt2);
    transition:
      background 0.16s,
      color 0.16s;
  }
  .seg button:hover:not(.on) {
    background: var(--surface-hi);
  }
  .seg button.on {
    background: var(--grad);
    color: var(--on-grad);
    font-weight: 700;
  }
  .seg button.ap.on {
    background: linear-gradient(135deg, #facc15, #f59e0b);
    color: #1c1400;
  }
  .cnt {
    min-width: 16px;
    padding: 2px 5px;
    border-radius: 8px;
    background: rgba(255, 255, 255, 0.1);
    font: 700 10px/1 var(--font);
    text-align: center;
  }
  .on .cnt {
    background: rgba(0, 0, 0, 0.2);
  }
  .sp {
    flex: 1;
  }
  .fbtn.on {
    background: rgba(250, 204, 21, 0.14);
    box-shadow: inset 0 0 0 1px rgba(250, 204, 21, 0.36);
    color: #fde68a;
  }
  .mode.imp {
    background: rgba(250, 204, 21, 0.14);
    box-shadow: inset 0 0 0 1px rgba(250, 204, 21, 0.32);
    color: #fde68a;
  }
  .mode.all {
    background: rgba(45, 212, 191, 0.14);
    box-shadow: inset 0 0 0 1px rgba(45, 212, 191, 0.32);
    color: #5eead4;
  }
  .mode.off {
    color: var(--dim);
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 5px;
    flex: 0 1 auto;
    min-height: 0;
    padding-right: 2px;
    overflow-x: hidden;
  }
  .card-n {
    display: flex;
    flex-direction: column;
    flex: none;
    border-radius: 13px;
    background: var(--surface);
    transition: background 0.15s;
  }
  .crow {
    display: flex;
    align-items: flex-start;
    gap: 4px;
    min-width: 0;
  }
  .card-n.imp {
    background: #17150c;
    box-shadow: inset 0 0 0 1px rgba(250, 204, 21, 0.22);
  }
  .card-n.ropen {
    box-shadow: inset 0 0 0 1px rgba(74, 222, 128, 0.34);
  }
  .card-n:hover {
    background: var(--surface-hi);
  }
  .card-n.imp:hover {
    background: #1e1b0f;
  }
  .nhit {
    display: flex;
    align-items: flex-start;
    gap: 9px;
    flex: 1;
    min-width: 0;
    padding: 8px 4px 8px 9px;
    text-align: left;
  }
  .av {
    position: relative;
    display: grid;
    place-items: center;
    flex: none;
    width: 28px;
    height: 28px;
    margin-top: 1px;
    border-radius: 8px;
    background: color-mix(in srgb, var(--bg) 28%, #111115);
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--bg) 42%, transparent);
    color: #fff;
    font: 700 12px/1 var(--font);
  }
  .av img {
    width: 22px;
    height: 22px;
    border-radius: 5px;
    object-fit: contain;
  }
  .rdot {
    position: absolute;
    right: -2px;
    bottom: -2px;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: #4ade80;
    box-shadow: 0 0 0 1.5px #0b0b0e;
  }
  .rdot.bg {
    background: #38bdf8;
  }
  .nmain {
    display: flex;
    flex-direction: column;
    gap: 2px;
    flex: 1;
    min-width: 0;
  }
  .ntop {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .napp {
    font: 600 10.5px/1.1 var(--font);
    color: var(--txt2);
    letter-spacing: 0.01em;
  }
  .card-n.imp .napp {
    color: #fde68a;
  }
  .ntime {
    flex: none;
    margin-left: auto;
    font: 400 10px/1 var(--font);
    color: var(--dim);
  }
  .nttl {
    font: 600 12.5px/1.25 var(--font);
    color: var(--txt);
  }
  .nbody {
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    font: 400 11.5px/1.3 var(--font);
    color: var(--muted);
    word-break: break-word;
  }
  .nacts {
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 6px 6px 6px 0;
    flex: none;
  }
  .rchip {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    height: 22px;
    padding: 0 7px;
    border-radius: 11px;
    background: rgba(34, 197, 94, 0.13);
    box-shadow: inset 0 0 0 1px rgba(74, 222, 128, 0.28);
    color: #86efac;
    font: 600 10.5px/1 var(--font);
    transition: background 0.14s;
  }
  .rchip:hover,
  .rchip.on {
    background: rgba(34, 197, 94, 0.26);
    color: #bbf7d0;
  }
  .rwrap {
    padding: 0 8px 8px;
  }
  .rbox {
    display: flex;
    align-items: center;
    gap: 5px;
    height: 30px;
    padding: 0 3px 0 10px;
    border-radius: 15px;
    background: #0b0b0f;
    box-shadow: inset 0 0 0 1px #262630;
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
    font: 400 12px/1 var(--font);
    color: var(--txt);
  }
  .rinp::placeholder {
    color: var(--dim);
  }
  .rsend {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    flex: none;
    height: 24px;
    padding: 0 9px;
    border-radius: 12px;
    background: #22c55e;
    color: #04210f;
    font: 700 11px/1 var(--font);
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
  .rst {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 0 8px 8px;
    padding: 5px 5px 5px 9px;
    border-radius: 10px;
    font: 400 10.5px/1.25 var(--font);
  }
  .rst.ok {
    background: rgba(34, 197, 94, 0.12);
    box-shadow: inset 0 0 0 1px rgba(74, 222, 128, 0.28);
    color: #86efac;
  }
  .rst.fallback {
    background: rgba(250, 204, 21, 0.11);
    box-shadow: inset 0 0 0 1px rgba(250, 204, 21, 0.26);
    color: #fde68a;
  }
  .rst.err {
    background: rgba(239, 68, 68, 0.12);
    box-shadow: inset 0 0 0 1px rgba(248, 113, 113, 0.28);
    color: #fca5a5;
  }
  .rst-txt {
    flex: 1;
    min-width: 0;
  }
  .rst-open {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    flex: none;
    height: 22px;
    padding: 0 8px;
    border-radius: 11px;
    background: rgba(34, 197, 94, 0.2);
    box-shadow: inset 0 0 0 1px rgba(74, 222, 128, 0.36);
    color: #bbf7d0;
    font: 600 10px/1 var(--font);
    white-space: nowrap;
  }
  .rst-open:hover {
    background: rgba(34, 197, 94, 0.32);
  }
  .rst-x {
    width: 18px;
    height: 18px;
  }
  .star {
    display: grid;
    place-items: center;
    flex: none;
    width: 26px;
    height: 26px;
    border-radius: 50%;
    color: var(--dim);
    transition:
      background 0.14s,
      color 0.14s,
      transform 0.12s;
  }
  .star.sm {
    width: 22px;
    height: 22px;
  }
  .star:hover {
    background: rgba(250, 204, 21, 0.12);
    color: #fde68a;
  }
  .star.on {
    color: var(--yel);
  }
  .star:active {
    transform: scale(0.9);
  }
  .nx {
    display: grid;
    place-items: center;
    flex: none;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    color: var(--dim);
  }
  .nx:hover {
    background: #23232a;
    color: var(--txt);
  }

  /* Apps tab (Task Manager picker) */
  .sbar {
    display: flex;
    align-items: center;
    gap: 6px;
    flex: none;
    height: 30px;
    padding: 0 6px 0 10px;
    border-radius: 11px;
    background: #0e0e12;
    box-shadow: inset 0 0 0 1px #24242c;
  }
  .sbar:focus-within {
    box-shadow: inset 0 0 0 1px var(--teal);
  }
  .sic {
    display: grid;
    color: var(--dim);
    flex: none;
  }
  .sinp {
    flex: 1;
    min-width: 0;
    background: none;
    border: none;
    outline: none;
    font: 400 12px/1 var(--font);
    color: var(--txt);
  }
  .sinp::placeholder {
    color: var(--dim);
  }
  .hint {
    flex: none;
    margin: -4px 2px 0;
    font: 400 10.5px/1.3 var(--font);
    color: var(--dim);
  }
  .sec {
    padding: 6px 4px 1px;
    flex: none;
  }
  .sec:first-child {
    padding-top: 2px;
  }
  .sec.imp {
    color: #fde68a;
  }
  .arow {
    display: flex;
    align-items: center;
    gap: 9px;
    flex: none;
    min-height: 40px;
    padding: 5px 8px 5px 9px;
    border-radius: 12px;
    background: var(--surface);
  }
  .arow.imp {
    background: #17150c;
    box-shadow: inset 0 0 0 1px rgba(250, 204, 21, 0.22);
  }
  .amain {
    display: flex;
    flex-direction: column;
    gap: 1px;
    flex: 1;
    min-width: 0;
  }
  .attl {
    font: 600 12.5px/1.2 var(--font);
    color: var(--txt);
  }
  .ameta {
    font: 400 10.5px/1.2 var(--font);
    color: var(--dim);
  }
  .st.on {
    color: #4ade80;
    font-weight: 500;
  }
  .nc {
    color: var(--txt2);
    font-weight: 600;
  }
  .bgbtn {
    align-self: flex-start;
    margin: 6px 0 2px 2px;
    flex: none;
  }
  .bgbtn.on {
    background: rgba(56, 189, 248, 0.14);
    box-shadow: inset 0 0 0 1px rgba(56, 189, 248, 0.34);
    color: #7dd3fc;
  }
  .none {
    padding: 10px 4px;
    color: var(--dim);
  }

  /* Empty / permission */
  .empty,
  .perm {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    padding: 16px 8px 10px;
    text-align: center;
  }
  .eic,
  .pic {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 50%;
    background: var(--surface);
    color: var(--teal);
  }
  .msg {
    max-width: 310px;
    color: var(--muted);
    line-height: 1.35;
  }
  .pickbtn {
    margin-top: 4px;
  }
  .pbtns {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 6px;
  }
  .allow {
    height: 28px;
    padding: 0 13px;
  }
</style>
