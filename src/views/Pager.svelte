<script lang="ts">
  // Expanded notch: pages you slide through ("dot scroll") — mouse wheel or
  // touchpad swipe, ‹ › buttons, the dots, or ← / → keys.
  import { store, t } from '../lib/state.svelte';
  import { pageIn, pageOut } from '../lib/transitions';
  import { WheelPager } from '../lib/wheel';
  import Icon from '../ui/Icon.svelte';
  import Home from '../pages/Home.svelte';
  import Notifications from '../pages/Notifications.svelte';
  import Reminders from '../pages/Reminders.svelte';
  import Calendar from '../pages/Calendar.svelte';
  import Media from '../pages/Media.svelte';
  import Timer from '../pages/Timer.svelte';
  import Speed from '../pages/Speed.svelte';

  let root: HTMLDivElement | undefined = $state();

  /** Can a list under the pointer still scroll vertically that way? */
  function listCanScroll(target: EventTarget | null, dir: 1 | -1): boolean {
    for (let el = target instanceof Element ? target : null; el && el !== root; el = el.parentElement) {
      if (el instanceof HTMLElement && el.scrollHeight > el.clientHeight + 2) {
        const oy = getComputedStyle(el).overflowY;
        if (oy !== 'auto' && oy !== 'scroll') continue;
        const room = dir > 0 ? el.scrollHeight - el.clientHeight - el.scrollTop : el.scrollTop;
        if (room > 1) return true;
      }
    }
    return false;
  }

  /** A scrollable list sits under the pointer but has no room left that way. */
  function listAtEdge(target: EventTarget | null, dir: 1 | -1): boolean {
    for (let el = target instanceof Element ? target : null; el && el !== root; el = el.parentElement) {
      if (el instanceof HTMLElement && el.scrollHeight > el.clientHeight + 2) {
        const oy = getComputedStyle(el).overflowY;
        if (oy === 'auto' || oy === 'scroll') return true;
      }
    }
    return false;
  }

  // Non-passive wheel listener; the gesture logic lives in lib/wheel.ts.
  $effect(() => {
    const el = root;
    if (!el) return;
    const pager = new WheelPager();
    const onWheel = (e: WheelEvent) => {
      // A form / editor is open: pages stay put (lists still scroll natively).
      if (store.navLocked) return;
      const out = pager.feed(
        { dx: e.deltaX, dy: e.deltaY, mode: e.deltaMode, t: performance.now(), shift: e.shiftKey },
        (dir) => listCanScroll(e.target, dir),
        (dir) => listAtEdge(e.target, dir),
      );
      if (!out.consume) return;
      e.preventDefault();
      // stepPage refuses while a form / editor is open.
      if (out.turn) store.stepPage(out.turn);
    };
    el.addEventListener('wheel', onWheel, { passive: false });
    return () => el.removeEventListener('wheel', onWheel);
  });
</script>

<div class="pager" bind:this={root}>
  <div class="track">
    <!-- Keyed each: a page sliding out keeps its own content (a {#key} block
         re-read activePage and switched the leaving page too, which broke the
         layout on fast scrolling). -->
    {#each [store.activePage] as page (page)}
      <div class="pg" in:pageIn={{ dir: store.pageDir }} out:pageOut={{ dir: store.pageDir }}>
        {#if page === 'home'}
          <Home />
        {:else if page === 'notifications'}
          <Notifications />
        {:else if page === 'reminders'}
          <Reminders />
        {:else if page === 'calendar'}
          <Calendar />
        {:else if page === 'media'}
          <Media />
        {:else if page === 'timer'}
          <Timer />
        {:else}
          <Speed />
        {/if}
      </div>
    {/each}
  </div>

  {#if store.pages.length > 1}
    <nav class="dots" aria-label={t(`page.${store.activePage}`)}>
      <button
        type="button"
        class="arr"
        title={t('pager.prev')}
        aria-label={t('pager.prev')}
        disabled={store.navLocked}
        onclick={() => store.stepPage(-1)}
      >
        <Icon name="back" size={11} stroke={2.4} />
      </button>
      {#each store.pages as p (p)}
        <button
          type="button"
          class="dot"
          class:on={p === store.activePage}
          title={t(`page.${p}`)}
          aria-label={t(`page.${p}`)}
          disabled={store.navLocked}
          onclick={() => store.goPage(p)}
        ></button>
      {/each}
      <button
        type="button"
        class="arr"
        title={t('pager.next')}
        aria-label={t('pager.next')}
        disabled={store.navLocked}
        onclick={() => store.stepPage(1)}
      >
        <Icon name="chevron" size={11} stroke={2.4} />
      </button>
    </nav>
  {/if}
</div>

<style>
  .pager {
    display: flex;
    flex-direction: column;
    max-height: 420px;
  }
  .track {
    position: relative;
    display: flex;
    flex-direction: column;
    flex: 0 1 auto;
    min-height: 0;
  }
  .pg {
    display: flex;
    flex-direction: column;
    flex: 0 1 auto;
    min-height: 0;
  }
  .dots {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    flex: none;
    height: 30px;
    padding-bottom: 10px;
  }
  .dot {
    width: 5px;
    height: 5px;
    border-radius: 3px;
    background: var(--faint);
    transition:
      width 0.28s cubic-bezier(0.3, 0.7, 0.3, 1.1),
      background 0.2s;
  }
  .dot:hover:not(:disabled) {
    background: var(--dim);
  }
  .dot:disabled {
    cursor: default;
    opacity: 0.45;
  }
  .dot.on {
    width: 18px;
    background: var(--txt);
  }
  .arr {
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    margin: 0 4px;
    border-radius: 50%;
    color: var(--txt2);
    transition:
      background 0.16s,
      color 0.16s;
  }
  .arr:hover:not(:disabled) {
    background: #18181c;
    color: var(--txt);
  }
  .arr:disabled {
    color: #2a2a30;
    cursor: default;
  }
</style>
