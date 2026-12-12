<script lang="ts">
  // Settings in six tabs. Edits a copy (`store.sform`): Discard / Save with
  // saving → saved states, and a confirm before leaving with unsaved changes.
  // Every switch has a one-line explanation under it. Quit and import act at once.
  import { onDestroy } from 'svelte';
  import { store, t } from '../lib/state.svelte';
  import { api } from '../lib/ipc';
  import { googleErrorText } from '../lib/i18n';
  import { clamp, fmtClock } from '../lib/format';
  import type { IconName } from '../lib/icons';
  import type {
    CalendarInfo,
    FaceLeft,
    FaceRight,
    FullscreenMode,
    Lang,
    LyricsSource,
    AmbientId,
    PageId,
    Settings,
    SpeedUnit,
  } from '../lib/types';
  import GoogleButton from '../ui/GoogleButton.svelte';
  import HomeBgSettings from '../ui/HomeBgSettings.svelte';
  import IcalSettings from '../modules/calendar/IcalSettings.svelte';
  import Icon from '../ui/Icon.svelte';
  import IconButton from '../ui/IconButton.svelte';
  import Keycap from '../ui/Keycap.svelte';
  import LeadEditor from '../ui/LeadEditor.svelte';
  import Segmented from '../ui/Segmented.svelte';
  import Toggle from '../ui/Toggle.svelte';

  type Tab = Store['settingsTab'];
  type Store = typeof store;
  type BoolKey = { [K in keyof Settings]: Settings[K] extends boolean ? K : never }[keyof Settings];
  type NumKey = 'pomodoroFocus' | 'pomodoroBreak' | 'pomodoroLongBreak' | 'pomodoroRounds';
  type ShortcutKey = 'shortcutQuick';

  const TABS: Tab[] = ['general', 'look', 'reminders', 'calendar', 'media', 'speed'];
  const AMBIENT_ALL: AmbientId[] = ['song', 'clock', 'agenda', 'weather', 'speed', 'today'];
  const AMBIENT_ICON: Record<AmbientId, IconName> = {
    song: 'music',
    clock: 'timer',
    agenda: 'calendar',
    weather: 'sun',
    speed: 'bolt',
    today: 'data',
  };
  const ALL_PAGES: PageId[] = ['home', 'notifications', 'reminders', 'calendar', 'media', 'timer', 'speed'];
  const PAGE_ICON: Record<PageId, IconName> = {
    home: 'home',
    notifications: 'inbox',
    reminders: 'bell',
    calendar: 'calendar',
    media: 'music',
    timer: 'timer',
    speed: 'bolt',
  };
  const UNITS: SpeedUnit[] = ['KB/s', 'MB/s', 'Kbps', 'Mbps'];
  const unitOpts = UNITS.map((u) => ({ value: u, label: u }));
  const langOpts: { value: Lang; label: string }[] = [
    { value: 'id', label: 'Indonesia' },
    { value: 'en', label: 'English' },
  ];

  /** Fixed choices, plus the current value when it is something else. */
  const withValue = (list: number[], v: number) => [...new Set([...list, v])].sort((a, b) => a - b);
  const minOpts = (list: number[], v: number) => withValue(list, v).map((n) => ({ value: n, label: t('set.min', { n }) }));

  const snoozeOpts = $derived(minOpts([5, 10, 15, 30], store.sform.snoozeMinutes));
  const leadOpts = $derived(minOpts([5, 10, 15, 30], store.sform.calendarLeadMinutes));
  const joinOpts = $derived(minOpts([1, 2, 5, 10], store.sform.joinLeadMinutes));
  const srcOpts = $derived<{ value: LyricsSource; label: string }[]>([
    { value: 'both', label: t('src.both') },
    { value: 'lrclib', label: t('src.lrclib') },
    { value: 'local', label: t('src.local') },
  ]);
  const leftOpts = $derived<{ value: FaceLeft; label: string }[]>([
    { value: 'clockDate', label: t('face.clockDate') },
    { value: 'clock', label: t('face.clock') },
    { value: 'speed', label: t('face.speed') },
    { value: 'today', label: t('face.todayData') },
  ]);
  const rightOpts = $derived<{ value: FaceRight; label: string }[]>([
    { value: 'next', label: t('face.next') },
    { value: 'speed', label: t('face.speed') },
    { value: 'today', label: t('face.todayData') },
    { value: 'none', label: t('face.none') },
  ]);
  const fsOpts = $derived<{ value: FullscreenMode; label: string }[]>([
    { value: 'indicator', label: t('set.fsIndicator') },
    { value: 'hide', label: t('set.fsHide') },
    { value: 'keep', label: t('set.fsKeep') },
  ]);
  const fsDesc = $derived(
    store.sform.fullscreenMode === 'hide'
      ? t('set.fsDescHide')
      : store.sform.fullscreenMode === 'keep'
        ? t('set.fsDescKeep')
        : t('set.fsDescIndicator'),
  );

  const tab = $derived(store.settingsTab);
  const updText = $derived.by(() => {
    const u = store.update;
    const v = store.info.version;
    switch (u.status) {
      case 'checking':
        return t('upd.checking');
      case 'latest':
        return t('upd.latest', { v });
      case 'available':
        return t('upd.available', { v: u.info?.version ?? '', cur: v });
      case 'download':
        return u.percent >= 0 ? t('upd.downloadingP', { n: u.percent }) : t('upd.downloading');
      case 'install':
        return t('upd.installing');
      case 'error':
        return u.info ? t('upd.failed') : t('upd.error');
      default:
        return t('upd.idle', { v });
    }
  });
  /** The weather fields shown are the ones in effect (not edited yet). */
  const wxSaved = $derived(
    store.sform.weatherEnabled === store.settings.weatherEnabled &&
      store.sform.weatherAuto === store.settings.weatherAuto &&
      store.sform.weatherCity.trim() === store.settings.weatherCity.trim(),
  );
  const g = $derived(store.google);
  const credsDirty = $derived(
    store.sform.googleClientId.trim() !== store.settings.googleClientId ||
      store.sform.googleClientSecret.trim() !== store.settings.googleClientSecret,
  );
  let adv = $state(false);
  let body: HTMLDivElement | undefined = $state();

  $effect(() => {
    void tab;
    body?.scrollTo({ top: 0 });
  });

  // ---------------------------------------------------------- pages

  const pageRows = $derived([...store.sform.pages, ...ALL_PAGES.filter((p) => !store.sform.pages.includes(p))]);

  function togglePage(p: PageId) {
    const list = store.sform.pages;
    if (list.includes(p)) {
      if (list.length > 1) store.sform.pages = list.filter((x) => x !== p);
    } else {
      store.sform.pages = [...list, p];
    }
  }

  // ---------------------------------------------------------- notch while music plays

  const ambientRows = $derived([
    ...store.sform.mediaRotateItems,
    ...AMBIENT_ALL.filter((a) => !store.sform.mediaRotateItems.includes(a)),
  ]);
  const rotOpts = $derived(
    withValue([15, 30, 60, 120, 300], store.sform.mediaRotateSec).map((n) => ({
      value: n,
      label: n >= 60 && n % 60 === 0 ? t('set.min', { n: n / 60 }) : t('set.sec', { n }),
    })),
  );

  const holdOpts = $derived(withValue([4, 6, 10, 15, 30], store.sform.mediaRotateHoldSec).map((n) => ({ value: n, label: t('set.sec', { n }) })));

  function toggleAmbient(a: AmbientId) {
    if (a === 'song') return;
    const list = store.sform.mediaRotateItems;
    store.sform.mediaRotateItems = list.includes(a) ? list.filter((x) => x !== a) : [...list, a];
  }

  function moveAmbient(a: AmbientId, d: -1 | 1) {
    const list = [...store.sform.mediaRotateItems];
    const i = list.indexOf(a);
    const j = i + d;
    if (i < 0 || j < 0 || j >= list.length) return;
    [list[i], list[j]] = [list[j], list[i]];
    store.sform.mediaRotateItems = list;
  }

  function movePage(p: PageId, d: -1 | 1) {
    const list = [...store.sform.pages];
    const i = list.indexOf(p);
    const j = i + d;
    if (i < 0 || j < 0 || j >= list.length) return;
    [list[i], list[j]] = [list[j], list[i]];
    store.sform.pages = list;
  }

  // ---------------------------------------------------------- calendars

  /** Holiday calendars follow their own switch, so they are not in the picker. */
  const pickable = $derived(store.gdata.calendars.filter((c) => !c.holiday));
  const primaryId = $derived(store.gdata.calendars.find((c) => c.primary)?.id ?? '');
  const calSet = $derived(store.sform.calendarIds.length ? store.sform.calendarIds : primaryId ? [primaryId] : []);

  function toggleCal(c: CalendarInfo) {
    const next = calSet.includes(c.id) ? calSet.filter((id) => id !== c.id) : [...calSet, c.id];
    store.sform.calendarIds = next.length === 1 && next[0] === primaryId ? [] : next;
  }

  // ---------------------------------------------------------- numbers

  function bump(key: NumKey, d: number, min: number, max: number) {
    store.sform[key] = clamp(store.sform[key] + d, min, max);
  }

  function bumpOffset(d: number) {
    store.sform.lyricsOffsetMs = clamp(store.sform.lyricsOffsetMs + d, -10_000, 10_000);
  }

  const offsetText = $derived.by(() => {
    const v = store.sform.lyricsOffsetMs;
    const s = (Math.abs(v) / 1000).toFixed(2);
    return `${v > 0 ? '+' : v < 0 ? '−' : ''}${store.lang === 'id' ? s.replace('.', ',') : s} s`;
  });

  /** `C:\Users\me\Music\Lyrics` → `…\Music\Lyrics`. */
  function shortPath(p: string): string {
    const parts = p.split(/[\\/]+/).filter(Boolean);
    return parts.length > 2 ? `…\\${parts.slice(-2).join('\\')}` : p;
  }

  // ---------------------------------------------------------- shortcut recorder
  // While it listens, the global shortcuts are released (so the keys reach this
  // window and nothing fires). Esc cancels, Backspace clears.

  let recording = $state<ShortcutKey | null>(null);
  let recPreview = $state('');
  let recError = $state('');
  const MOD_KEYS = new Set(['Control', 'Alt', 'Shift', 'Meta', 'OS', 'AltGraph']);

  const keyParts = (s: string) => s.replace(/\bSuper\b/g, 'Win').split('+').filter(Boolean);

  function mods(e: KeyboardEvent): string[] {
    const m: string[] = [];
    if (e.ctrlKey) m.push('Ctrl');
    if (e.altKey) m.push('Alt');
    if (e.shiftKey) m.push('Shift');
    if (e.metaKey) m.push('Super');
    return m;
  }

  /** Physical key → global-shortcut name (layout independent). */
  function keyName(code: string): string | null {
    let m = /^Key([A-Z])$/.exec(code);
    if (m) return m[1];
    m = /^Digit(\d)$/.exec(code);
    if (m) return m[1];
    m = /^F(\d{1,2})$/.exec(code);
    if (m && Number(m[1]) >= 1 && Number(m[1]) <= 24) return `F${m[1]}`;
    return code === 'Space' ? 'Space' : null;
  }

  function startRecord(which: ShortcutKey) {
    if (recording === which) {
      stopRecord();
      return;
    }
    if (!recording) {
      store.pauseShortcuts(true);
      // Stay open while listening, even if the cursor wanders off.
      store.hold(true);
    }
    recording = which;
    recPreview = '';
    recError = '';
    api.notchFocus().catch(() => {});
  }

  function stopRecord() {
    if (!recording) return;
    recording = null;
    recPreview = '';
    store.pauseShortcuts(false);
    store.hold(false);
  }

  function onRecordKey(e: KeyboardEvent) {
    const which = recording;
    if (!which) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.repeat) return;
    const m = mods(e);
    if (!m.length && e.key === 'Escape') {
      stopRecord();
      return;
    }
    if (!m.length && (e.key === 'Backspace' || e.key === 'Delete')) {
      store.sform[which] = '';
      stopRecord();
      return;
    }
    if (MOD_KEYS.has(e.key)) {
      recPreview = m.join('+');
      recError = '';
      return;
    }
    const k = keyName(e.code);
    if (!k) {
      recError = t('set.shortcutHint');
      return;
    }
    const lonelyOk = /^F(1[3-9]|2[0-4])$/.test(k);
    if (!lonelyOk && !m.some((x) => x !== 'Shift')) {
      recPreview = [...m, k].join('+');
      recError = t('set.shortcutNeedMod');
      return;
    }
    store.sform[which] = [...m, k].join('+');
    stopRecord();
  }

  function onRecordKeyUp(e: KeyboardEvent) {
    if (!recording) return;
    e.preventDefault();
    e.stopPropagation();
    if (MOD_KEYS.has(e.key)) recPreview = mods(e).join('+');
  }

  $effect(() => {
    if (!recording) return;
    const blur = () => stopRecord();
    window.addEventListener('keydown', onRecordKey, true);
    window.addEventListener('keyup', onRecordKeyUp, true);
    window.addEventListener('blur', blur);
    return () => {
      window.removeEventListener('keydown', onRecordKey, true);
      window.removeEventListener('keyup', onRecordKeyUp, true);
      window.removeEventListener('blur', blur);
    };
  });

  onDestroy(() => {
    if (!recording) return;
    store.pauseShortcuts(false);
    store.hold(false);
  });

  function shortcutError(which: ShortcutKey): string {
    if (recording === which) return recError;
    const v = store.sform[which];
    if (v && store.info.shortcutErrors.includes('quick') && v === store.settings[which]) return t('set.shortcutTaken');
    return '';
  }

</script>

{#snippet sw(key: BoolKey, label: string, desc: string)}
  <div class="row">
    <span class="lbl2">
      <span class="t-body lbl">{label}</span>
      {#if desc}<span class="desc">{desc}</span>{/if}
    </span>
    <Toggle bind:checked={store.sform[key]} {label} />
  </div>
{/snippet}

{#snippet stepper(label: string, key: NumKey, min: number, max: number, step: number, minutes: boolean)}
  <div class="row">
    <span class="t-body lbl">{label}</span>
    <span class="step">
      <button type="button" aria-label="−" disabled={store.sform[key] <= min} onclick={() => bump(key, -step, min, max)}
        ><Icon name="minus" size={12} stroke={2.6} /></button
      >
      <span class="sv num">{minutes ? t('set.min', { n: store.sform[key] }) : store.sform[key]}</span>
      <button type="button" aria-label="+" disabled={store.sform[key] >= max} onclick={() => bump(key, step, min, max)}
        ><Icon name="plus" size={12} stroke={2.6} /></button
      >
    </span>
  </div>
{/snippet}

{#snippet shortcut(which: ShortcutKey, label: string, desc: string)}
  {@const err = shortcutError(which)}
  <div class="row">
    <span class="lbl2">
      <span class="t-body lbl">{label}</span>
      <span class="desc">{desc}</span>
    </span>
    <span class="sc">
      {#if recording === which}
        <span class="rec" aria-live="polite">
          {#if recPreview}
            {#each keyParts(recPreview) as k (k)}<Keycap label={k} />{/each}<span class="plus">+ …</span>
          {:else}
            {t('set.record')}
          {/if}
        </span>
        <button type="button" class="btn" onclick={() => stopRecord()}>{t('form.cancel')}</button>
      {:else}
        {#if store.sform[which]}
          <span class="keys">{#each keyParts(store.sform[which]) as k (k)}<Keycap label={k} />{/each}</span>
          <IconButton icon="close" title={t('set.clear')} size={22} onclick={() => (store.sform[which] = '')} />
        {:else}
          <span class="t-small none">{t('set.none')}</span>
        {/if}
        <button type="button" class="btn" onclick={() => startRecord(which)}>{t('set.change')}</button>
      {/if}
    </span>
  </div>
  {#if err}<div class="err" class:soft={recording === which}>{err}</div>{/if}
{/snippet}

<div class="set">
  <header class="fh">
    <IconButton icon="back" title={t('btn.back')} size={26} onclick={() => store.settingsBack()} />
    <div class="fh-title t-title">{t('set.title')}</div>
    {#if store.dirty}
      <button type="button" class="btn soft-danger" onclick={() => store.discardSettings()}>{t('set.discard')}</button>
    {/if}
  </header>

  <div class="tabs" role="tablist">
    {#each TABS as id (id)}
      <button type="button" role="tab" aria-selected={tab === id} class:on={tab === id} onclick={() => (store.settingsTab = id)}
        >{t(`set.tab.${id}`)}</button
      >
    {/each}
  </div>

  <div class="scroll body" bind:this={body}>
    {#if tab === 'general'}
      <div class="grp first">{t('set.account')}</div>
      <section class="card sec">
        {#if g.connected}
          <div class="acct">
            <span class="gdot"></span>
            <span class="t-body ellipsis an">{t('set.connectedAs', { email: g.email ?? 'Google' })}</span>
            <IconButton icon="sync" title={t('set.syncNow')} size={26} spin={store.syncing} onclick={() => store.syncGoogle()} />
            <button type="button" class="btn soft-danger" onclick={() => store.askDisconnectGoogle()}>{t('set.disconnect')}</button>
          </div>
          {#if g.lastSync}<div class="note">{t('set.lastSync', { t: fmtClock(g.lastSync) })}</div>{/if}
        {:else}
          <div class="gconnect">
            <GoogleButton busy={g.connecting} disabled={!g.configured || credsDirty} onclick={() => store.connectGoogle()} oncancel={() => store.cancelConnectGoogle()} />
            <span class="t-small dimtxt">
              {g.connecting
                ? t('set.connecting')
                : !g.configured
                  ? t('set.clientHint')
                  : credsDirty
                    ? t('set.saveFirst')
                    : t('set.scopeNote')}
            </span>
            {#if !g.configured || credsDirty}
              <button type="button" class="btn" onclick={() => { adv = true; store.settingsTab = 'calendar'; }}>{t('set.openClient')}</button>
            {/if}
          </div>
        {/if}
        {#if g.error && !g.connected}<div class="err">{googleErrorText(store.lang, g.error)}</div>{/if}
      </section>

      <section class="card sec">
        <div class="row">
          <span class="t-body lbl">{t('set.language')}</span>
          <Segmented options={langOpts} bind:value={store.sform.language} width={78} />
        </div>
        {@render sw('launchAtLogin', t('set.login'), t('set.loginDesc'))}
        {@render sw('splashEnabled', t('set.splash'), t('set.splashDesc'))}
        {@render shortcut('shortcutQuick', t('set.shortcutQuick'), t('set.shortcutDesc'))}
      </section>

      <section class="card sec">
        {@render sw('weatherEnabled', t('set.weather'), t('set.weatherDesc'))}
        {#if store.sform.weatherEnabled}
          {@render sw('weatherAuto', t('set.weatherAuto'), t('set.weatherAutoDesc'))}
          <div class="row">
            <span class="lbl2">
              <span class="t-body lbl">{t('set.weatherCity')}</span>
              <span class="desc">{store.sform.weatherAuto ? t('set.weatherCityOver') : t('set.weatherCityDesc')}</span>
              {#if wxSaved && store.weatherError}
                <span class="err">{t(store.settings.weatherCity.trim() ? 'set.weatherNotFound' : 'set.weatherNoPlace')}</span>
              {/if}
            </span>
            <input
              class="field city"
              type="text"
              spellcheck="false"
              autocomplete="off"
              maxlength="60"
              placeholder={t('set.weatherPh')}
              bind:value={store.sform.weatherCity}
            />
          </div>
          {#if wxSaved && store.weather && (store.settings.weatherAuto || store.weather.source === 'city')}
            <div class="row">
              <span class="lbl2">
                <span class="t-small dimtxt">
                  {t('set.weatherNow', { place: store.weather.place || t('wx.here') })} · {t(`wx.src.${store.weather.source}`)}
                </span>
                {#if store.weather.source === 'ip'}
                  <span class="desc">{t('set.weatherIpHint')}</span>
                {/if}
              </span>
              {#if store.weather.source === 'ip'}
                <button type="button" class="btn" onclick={() => void api.openUrl('ms-settings:privacy-location')}>
                  {t('set.weatherOpenLoc')}
                </button>
              {/if}
            </div>
          {/if}
        {/if}
      </section>

      <section class="card sec">
        <div class="row">
          <span class="lbl2">
            <span class="t-body lbl">{t('upd.label')}</span>
            <span class="desc" class:bad={store.update.status === 'error'}>{updText}</span>
          </span>
          {#if store.update.status === 'available' && store.update.info}
            <button type="button" class="btn ok" onclick={() => void store.installUpdate()}>
              <Icon name="down" size={13} stroke={2.4} />{t('upd.installV', { v: store.update.info.version })}
            </button>
          {:else}
            <button
              type="button"
              class="btn"
              disabled={['checking', 'download', 'install'].includes(store.update.status)}
              onclick={() => void store.checkUpdate()}
            >
              <Icon name="sync" size={13} />{t('upd.check')}
            </button>
          {/if}
        </div>
        {@render sw('updateAuto', t('upd.auto'), t('upd.autoDesc'))}
      </section>

      <div class="grp">{t('set.data')}</div>
      <section class="card sec">
        <div class="row">
          <span class="t-small dimtxt">{t('set.localNote')}</span>
          <button type="button" class="btn" onclick={() => store.importV3()}>
            <Icon name="export" size={13} />{t('set.import')}
          </button>
        </div>
      </section>
      <div class="quit">
        <button type="button" class="btn soft-danger" onclick={() => store.askQuit()}>
          <Icon name="power" size={13} />{t('set.quit')}
        </button>
      </div>
    {:else if tab === 'look'}
      <section class="card sec">
        {@render sw('hoverExpand', t('set.hover'), t('set.hoverDesc'))}
        {@render sw('edgeGlow', t('set.edgeGlow'), t('set.edgeGlowDesc'))}
        {@render sw('slim', t('set.slim'), t('set.slimDesc'))}
        <div class="row">
          <span class="lbl2">
            <span class="t-body lbl">{t('set.fsMode')}</span>
            <span class="desc">{fsDesc}</span>
          </span>
          <Segmented
            options={fsOpts}
            bind:value={store.sform.fullscreenMode}
            width={64}
            onchange={(v) => (store.sform.tuck = v !== 'keep')}
          />
        </div>
        {@render sw('reduceMotion', t('set.reduceMotion'), t('set.reduceMotionDesc'))}
      </section>

      <div class="grp">{t('bg.group')}</div>
      <HomeBgSettings />

      <div class="grp">{t('set.faceLeft')}</div>
      <div class="chips" role="radiogroup" aria-label={t('set.faceLeft')}>
        {#each leftOpts as o (o.value)}
          <button
            type="button"
            role="radio"
            aria-checked={store.sform.faceLeft === o.value}
            class:on={store.sform.faceLeft === o.value}
            onclick={() => (store.sform.faceLeft = o.value)}>{o.label}</button
          >
        {/each}
      </div>
      <div class="grp">{t('set.faceRight')}</div>
      <div class="chips" role="radiogroup" aria-label={t('set.faceRight')}>
        {#each rightOpts as o (o.value)}
          <button
            type="button"
            role="radio"
            aria-checked={store.sform.faceRight === o.value}
            class:on={store.sform.faceRight === o.value}
            onclick={() => (store.sform.faceRight = o.value)}>{o.label}</button
          >
        {/each}
      </div>

      <div class="grp">{t('set.ambient')}</div>
      <section class="card sec">
        {@render sw('mediaRotate', t('set.mediaRotate'), t('set.mediaRotateDesc'))}
        {#if store.sform.mediaRotate}
          <div class="row">
            <span class="t-body lbl">{t('set.mediaRotateSec')}</span>
            <Segmented options={rotOpts} bind:value={store.sform.mediaRotateSec} width={50} mono />
          </div>
          <div class="row">
            <span class="t-body lbl">{t('set.mediaHoldSec')}</span>
            <Segmented options={holdOpts} bind:value={store.sform.mediaRotateHoldSec} width={50} mono />
          </div>
          {#each ambientRows as a (a)}
            {@const on = store.sform.mediaRotateItems.includes(a)}
            {@const i = store.sform.mediaRotateItems.indexOf(a)}
            <div class="prow" class:off={!on}>
              <span class="pi"><Icon name={AMBIENT_ICON[a]} size={14} stroke={2.2} /></span>
              <span class="t-body pl">{t(`ambient.${a}`)}</span>
              {#if on}
                <IconButton icon="up" title={t('set.moveUp')} size={22} disabled={i === 0} onclick={() => moveAmbient(a, -1)} />
                <IconButton
                  icon="down"
                  title={t('set.moveDown')}
                  size={22}
                  disabled={i === store.sform.mediaRotateItems.length - 1}
                  onclick={() => moveAmbient(a, 1)}
                />
              {/if}
              <Toggle checked={on} label={t(`ambient.${a}`)} disabled={a === 'song'} onchange={() => toggleAmbient(a)} />
            </div>
          {/each}
          <div class="note">{t('set.ambientHint')}</div>
        {/if}
      </section>

      <div class="grp">{t('set.pages')}</div>
      <section class="card sec">
        {#each pageRows as p, i (p)}
          {@const on = store.sform.pages.includes(p)}
          <div class="prow" class:off={!on}>
            <span class="pi"><Icon name={PAGE_ICON[p]} size={14} stroke={2.2} /></span>
            <span class="t-body pl">{t(`page.${p}`)}</span>
            {#if on}
              <IconButton icon="up" title={t('set.moveUp')} size={22} disabled={i === 0} onclick={() => movePage(p, -1)} />
              <IconButton
                icon="down"
                title={t('set.moveDown')}
                size={22}
                disabled={i === store.sform.pages.length - 1}
                onclick={() => movePage(p, 1)}
              />
            {/if}
            <Toggle
              checked={on}
              label={t(`page.${p}`)}
              disabled={on && store.sform.pages.length === 1}
              onchange={() => togglePage(p)}
            />
          </div>
        {/each}
        <div class="note">{t('set.pagesHint')}</div>
      </section>
    {:else if tab === 'reminders'}
      <section class="card sec">
        {@render sw('reminderWindowsNotify', t('set.winNotify'), t('set.winNotifyHint'))}
        {@render sw('reminderLeadPopup', t('set.remLeadPopup'), t('set.remLeadPopupDesc'))}
        <div class="row">
          <span class="t-body lbl">{t('set.snooze')}</span>
          <Segmented options={snoozeOpts} bind:value={store.sform.snoozeMinutes} width={54} mono />
        </div>
      </section>
      <div class="grp">{t('set.remLeads')}</div>
      <section class="card sec rleads">
        <LeadEditor
          bind:leads={store.sform.reminderLeads}
          emptyText={t('form.leadsExact')}
          hint={t('set.remLeadsDesc')}
          fullText={t('form.leadsFull')}
        />
      </section>
      <div class="grp">{t('set.sysNotifGroup')}</div>
      <section class="card sec">
        {@render sw('sysNotifEnabled', t('set.sysNotif'), t('set.sysNotifDesc'))}
        {#if store.sform.sysNotifEnabled}
          {@render sw('sysNotifPopup', t('set.sysNotifPopup'), t('set.sysNotifPopupDesc'))}
          {#if store.sform.sysNotifPopup}
            {@render sw('sysNotifAllPopup', t('set.sysNotifAll'), t('set.sysNotifAllDesc'))}
          {/if}
          <div class="row">
            <span class="t-small dimtxt">{t('sn.appsHint')}</span>
            <button
              type="button"
              class="btn"
              onclick={() => {
                store.openExpanded('notifications');
              }}
            >
              <Icon name="star" size={12} />{t('set.sysNotifManage')}
            </button>
          </div>
        {/if}
      </section>
      <div class="grp">{t('set.pomodoro')}</div>
      <section class="card sec">
        {@render stepper(t('set.pomoFocus'), 'pomodoroFocus', 5, 120, 5, true)}
        {@render stepper(t('set.pomoBreak'), 'pomodoroBreak', 1, 60, 1, true)}
        {@render stepper(t('set.pomoLong'), 'pomodoroLongBreak', 5, 90, 5, true)}
        {@render stepper(t('set.pomoRounds'), 'pomodoroRounds', 2, 8, 1, false)}
      </section>
    {:else if tab === 'calendar'}
      {#if !g.connected}
        <section class="card sec">
          <div class="gconnect">
            <span class="t-small dimtxt">{t('set.signInFirst')}</span>
            <button type="button" class="btn" onclick={() => (store.settingsTab = 'general')}>{t('set.goGeneral')}</button>
          </div>
        </section>
      {/if}

      <section class="card sec">
        {@render sw('calendarEnabled', t('set.calendar'), t('set.calendarDesc'))}
        {@render sw('tasksEnabled', t('set.tasks'), t('set.tasksDesc'))}
        {@render sw('showPastEvents', t('set.pastEvents'), t('set.pastEventsDesc'))}
        {@render sw('showHolidays', t('set.holidays'), t('set.holidaysDesc'))}
      </section>

      <IcalSettings />

      {#if g.connected && pickable.length > 1}
        <div class="grp">{t('set.calendars')}</div>
        <section class="card sec">
          {#each pickable as c (c.id)}
            {@const on = calSet.includes(c.id)}
            <button type="button" class="cal" role="checkbox" aria-checked={on} onclick={() => toggleCal(c)}>
              <span class="box" class:on style:--c={c.color || 'var(--teal)'}
                >{#if on}<Icon name="check" size={10} stroke={3.2} />{/if}</span
              >
              <span class="t-body ellipsis">{c.title}</span>
            </button>
          {/each}
          <div class="note">{t('set.calendarsHint')}</div>
        </section>
      {/if}

      <section class="card sec">
        {@render sw('followGoogleReminders', t('set.followReminders'), t('set.followHint'))}
        <div class="row">
          <span class="t-body lbl">{t('set.lead')}&nbsp;<span class="hint">{t('set.leadHint')}</span></span>
          <Segmented options={leadOpts} bind:value={store.sform.calendarLeadMinutes} width={52} mono />
        </div>
        {@render sw('joinButton', t('set.join'), t('set.joinDesc'))}
        {#if store.sform.joinButton}
          <div class="row sub">
            <span class="t-body lbl">{t('set.joinLead')}</span>
            <Segmented options={joinOpts} bind:value={store.sform.joinLeadMinutes} width={52} mono />
          </div>
        {/if}
      </section>

      <button type="button" class="adv" class:open={adv || !g.configured} onclick={() => (adv = !adv)}>
        <Icon name="chevron" size={12} stroke={2.4} />{t('set.advanced')}
      </button>
      {#if adv || !g.configured}
        <section class="card sec">
          {#if g.embedded}<div class="note">{t('set.builtIn')}</div>{/if}
          <label class="fld">
            <span class="t-small">{t('set.clientId')}</span>
            <input class="field" type="text" spellcheck="false" autocomplete="off" bind:value={store.sform.googleClientId} />
          </label>
          <label class="fld">
            <span class="t-small">{t('set.clientSecret')}</span>
            <input class="field" type="password" autocomplete="off" bind:value={store.sform.googleClientSecret} />
          </label>
          <div class="note split">
            <span>{t('set.clientHint')}</span>
            <button type="button" class="link" onclick={() => store.openUrl('https://console.cloud.google.com/apis/credentials')}
              >{t('set.openConsole')}<Icon name="link" size={11} /></button
            >
          </div>
        </section>
      {/if}
    {:else if tab === 'media'}
      <section class="card sec">
        {@render sw('mediaEnabled', t('set.mediaToggle'), t('set.mediaHint'))}
        {@render sw('lyricsEnabled', t('set.lyrics'), t('set.lyricsHint'))}
        {#if store.sform.lyricsEnabled}<div class="note">{t('set.lyricsNote')}</div>{/if}
      </section>
      {#if store.sform.lyricsEnabled}
        <section class="card sec">
          <div class="row">
            <span class="t-body lbl">{t('set.lyricsSource')}</span>
            <Segmented options={srcOpts} bind:value={store.sform.lyricsSource} width={74} />
          </div>
          {@render sw('lyricsInNotch', t('set.lyricsNotch'), t('set.lyricsNotchDesc'))}
          {#if store.sform.lyricsSource !== 'lrclib'}
            <div class="row">
              <span class="t-body lbl">{t('set.lyricsFolder')}</span>
              <span class="folder">
                <span class="t-small ellipsis fp" title={store.sform.lyricsFolder}
                  >{store.sform.lyricsFolder ? shortPath(store.sform.lyricsFolder) : t('set.folderNone')}</span
                >
                {#if store.sform.lyricsFolder}
                  <IconButton icon="close" title={t('set.clear')} size={22} onclick={() => (store.sform.lyricsFolder = '')} />
                {/if}
                <button type="button" class="btn" onclick={() => store.pickLyricsFolder()}>
                  <Icon name="folder" size={13} />{t('set.pick')}
                </button>
              </span>
            </div>
          {/if}
          <div class="row">
            <span class="t-body lbl">{t('set.lyricsOffset')}</span>
            <span class="step">
              <button type="button" aria-label="−" disabled={store.sform.lyricsOffsetMs <= -10_000} onclick={() => bumpOffset(-250)}
                ><Icon name="minus" size={12} stroke={2.6} /></button
              >
              <span class="sv num">{offsetText}</span>
              <button type="button" aria-label="+" disabled={store.sform.lyricsOffsetMs >= 10_000} onclick={() => bumpOffset(250)}
                ><Icon name="plus" size={12} stroke={2.6} /></button
              >
            </span>
          </div>
        </section>
      {/if}
    {:else}
      <section class="card sec">
        {@render sw('alertPulse', t('set.pulse'), t('set.pulseDesc'))}
        {@render sw('alertPopup', t('set.popup'), t('set.popupDesc'))}
        <div class="row">
          <span class="t-body-b down">{t('set.down')}</span>
          <span class="thr">
            <input class="field num val" type="number" min="0" step="0.5" bind:value={store.sform.downWarnVal} />
            <Segmented options={unitOpts} bind:value={store.sform.downWarnUnit} width={44} mono accent="var(--teal)" />
          </span>
        </div>
        <div class="row">
          <span class="t-body-b up">{t('set.up')}</span>
          <span class="thr">
            <input class="field num val" type="number" min="0" step="0.5" bind:value={store.sform.upWarnVal} />
            <Segmented options={unitOpts} bind:value={store.sform.upWarnUnit} width={44} mono accent="var(--purp)" />
          </span>
        </div>
      </section>
    {/if}
  </div>

  <footer>
    <span class="wm">{t('wm')}</span>
    {#if store.saveState === 'saving'}
      <button type="button" class="btn big busy" disabled>{t('set.saving')}</button>
    {:else if store.saveState === 'saved'}
      <button type="button" class="btn big ok">{t('set.saved')}</button>
    {:else}
      <button type="button" class="btn big primary" disabled={!store.dirty} onclick={() => store.saveSettings()}>
        {t('set.save')}
      </button>
    {/if}
  </footer>
</div>

<style>
  .set {
    display: flex;
    flex-direction: column;
    max-height: 420px;
    padding: 4px 14px 0;
  }
  .tabs {
    display: flex;
    flex: none;
    gap: 2px;
    padding: 3px;
    border-radius: 13px;
    background: #0b0b0d;
    box-shadow: inset 0 0 0 1px #222228;
  }
  .tabs button {
    flex: 1 1 auto;
    height: 26px;
    padding: 0 8px;
    border-radius: 10px;
    font: 500 12px/1 var(--font);
    color: var(--muted);
    white-space: nowrap;
  }
  .tabs button:hover {
    color: var(--txt2);
  }
  .tabs button.on {
    background: #232329;
    color: var(--txt);
    font-weight: 600;
  }
  .body {
    flex: 0 1 auto;
    min-height: 0;
    max-height: 290px;
    margin-top: 8px;
    padding-right: 4px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .sec {
    flex: none;
    padding: 2px 12px;
  }
  .sec.rleads {
    padding: 9px 12px;
  }
  .grp {
    flex: none;
    margin: 4px 0 -2px 4px;
    font: 600 10px/1 var(--font);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: #5f5f68;
  }
  .grp.first {
    margin-top: 0;
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    min-height: 34px;
    padding: 2px 0;
  }
  .row + .row {
    border-top: 1px solid var(--line);
  }
  .row.sub {
    padding-left: 12px;
  }
  .lbl {
    min-width: 0;
    font-size: 13px;
  }
  .lbl2 {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    padding: 4px 0;
  }
  .desc {
    font: 400 11px/1.35 var(--font);
    color: var(--dim);
  }
  .hint {
    font-size: 11.5px;
    color: var(--dim);
  }
  .dimtxt {
    color: var(--muted);
    font-size: 11.5px;
    line-height: 1.35;
  }
  .note {
    margin: 2px 0 6px;
    font: 400 11px/1.35 var(--font);
    color: var(--dim);
  }
  .note.split {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }
  .err {
    margin: -2px 0 6px;
    font: 500 11px/1.3 var(--font);
    color: var(--red-soft);
  }
  .err.soft {
    color: #fbbf24;
  }
  .quit {
    display: flex;
    justify-content: flex-end;
    padding-bottom: 2px;
  }

  /* shortcut recorder */
  .sc {
    display: flex;
    align-items: center;
    gap: 6px;
    flex: none;
  }
  .keys {
    display: inline-flex;
    gap: 3px;
  }
  .none {
    color: var(--dim);
  }
  .rec {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    height: 26px;
    padding: 0 10px;
    border-radius: 9px;
    background: #0b2233;
    box-shadow: inset 0 0 0 1px var(--blue-rim);
    font: 500 11.5px/1 var(--font);
    color: #7dd3fc;
    animation: rec 1.4s ease-in-out infinite;
  }
  .plus {
    margin-left: 2px;
    color: #7dd3fc;
  }
  @keyframes rec {
    50% {
      box-shadow: inset 0 0 0 1px rgba(56, 189, 248, 0.35);
    }
  }

  /* face chips */
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .chips button {
    height: 28px;
    padding: 0 11px;
    border-radius: 14px;
    background: var(--card);
    box-shadow: inset 0 0 0 1px #222228;
    font: 500 12px/1 var(--font);
    color: var(--txt2);
  }
  .chips button:hover {
    background: var(--card-hi);
  }
  .chips button.on {
    background: #0d2422;
    box-shadow: inset 0 0 0 1px var(--teal);
    color: #5eead4;
  }

  /* pages */
  .prow {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 34px;
  }
  .prow + .prow {
    border-top: 1px solid var(--line);
  }
  .pi {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 7px;
    background: #17171c;
    color: var(--txt2);
  }
  .pl {
    flex: 1;
    margin-left: 4px;
  }
  .prow.off .pi,
  .prow.off .pl {
    opacity: 0.45;
  }

  /* steppers */
  .step {
    display: inline-flex;
    align-items: center;
    flex: none;
    height: 28px;
    padding: 2px;
    border-radius: 10px;
    background: #0b0b0d;
    box-shadow: inset 0 0 0 1px #26262c;
  }
  .step button {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 8px;
    color: var(--txt2);
  }
  .step button:hover:not(:disabled) {
    background: #232329;
    color: var(--txt);
  }
  .step button:disabled {
    opacity: 0.3;
  }
  .sv {
    min-width: 64px;
    text-align: center;
    font: 600 12px/1 var(--font);
  }

  /* google */
  .acct {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 42px;
  }
  .gdot {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: #4ade80;
    box-shadow: 0 0 8px rgba(74, 222, 128, 0.6);
  }
  .an {
    flex: 1;
    min-width: 0;
  }
  .gconnect {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 6px;
    padding: 10px 0 8px;
  }
  .cal {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    height: 32px;
    text-align: left;
  }
  .box {
    display: grid;
    place-items: center;
    flex: none;
    width: 16px;
    height: 16px;
    border-radius: 5px;
    box-shadow: inset 0 0 0 1.5px var(--c);
    color: #0b0b0d;
  }
  .box.on {
    background: var(--c);
  }
  .adv {
    display: inline-flex;
    align-items: center;
    align-self: flex-start;
    gap: 6px;
    height: 24px;
    padding: 0 4px;
    font: 600 11.5px/1 var(--font);
    color: var(--muted);
  }
  .adv :global(svg) {
    transition: transform 0.2s;
  }
  .adv.open :global(svg) {
    transform: rotate(90deg);
  }
  .fld {
    display: grid;
    grid-template-columns: 92px 1fr;
    align-items: center;
    gap: 10px;
    margin: 6px 0;
  }
  .link {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex: none;
    font: 600 11.5px/1 var(--font);
    color: var(--blue-rim);
  }
  .link:hover {
    text-decoration: underline;
  }

  /* media */
  .folder {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .fp {
    max-width: 150px;
    color: var(--txt2);
  }

  /* speed */
  .down {
    color: var(--teal);
  }
  .up {
    color: var(--purp);
  }
  .thr {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .val {
    width: 58px;
    height: 24px;
    padding: 0 8px;
    text-align: right;
  }
  .val::-webkit-inner-spin-button {
    opacity: 0.4;
  }

  footer {
    display: flex;
    flex: none;
    align-items: center;
    justify-content: space-between;
    height: 46px;
    padding: 0 2px 0 6px;
  }
  footer .btn {
    min-width: 128px;
  }
  .desc.bad {
    color: var(--red-soft);
  }
  .city {
    flex: none;
    width: 150px;
    height: 28px;
    padding: 0 10px;
  }
</style>
