<script lang="ts">
  // Attachments in the form: a horizontal mini slider of cards (‹ ›, wheel /
  // touchpad, fade on the right while there is more, dots below).
  import { store, t } from '../../lib/state.svelte';
  import { fmtSize, linkLabel } from '../../lib/attach';
  import Icon from '../../ui/Icon.svelte';
  import FileBadge from '../../ui/FileBadge.svelte';

  const files = $derived(store.rf.files);

  let strip: HTMLDivElement | undefined = $state();
  let start = $state(true);
  let end = $state(true);
  let pages = $state(1);
  let pageIdx = $state(0);

  function update() {
    const el = strip;
    if (!el) return;
    start = el.scrollLeft <= 2;
    end = el.scrollLeft + el.clientWidth >= el.scrollWidth - 2;
    pages = Math.max(1, Math.ceil(el.scrollWidth / Math.max(1, el.clientWidth) - 0.05));
    pageIdx = Math.min(pages - 1, Math.round(el.scrollLeft / Math.max(1, el.clientWidth)));
  }

  $effect(() => {
    void files.length;
    requestAnimationFrame(update);
  });

  function by(dir: 1 | -1) {
    strip?.scrollBy({ left: dir * 188, behavior: 'smooth' });
  }

  function onWheel(e: WheelEvent) {
    if (!strip) return;
    strip.scrollLeft += Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.deltaY;
  }

  const meta = (f: (typeof files)[number]) =>
    f.missing
      ? t('form.missing')
      : f.kind === 'folder'
        ? t('form.folder')
        : f.kind === 'link'
          ? linkLabel(f.target)
          : fmtSize(f.size, store.lang);
</script>

<div class="att">
  <div class="ah">
    <span class="tag">{t('form.attachments', { n: files.length })}</span>
    {#if !(start && end)}
      <span class="nav">
        <button type="button" class="nb" disabled={start} aria-label={t('form.scrollLeft')} onclick={() => by(-1)}>
          <Icon name="back" size={11} stroke={2.4} />
        </button>
        <button type="button" class="nb" disabled={end} aria-label={t('form.scrollRight')} onclick={() => by(1)}>
          <Icon name="chevron" size={11} stroke={2.4} />
        </button>
      </span>
    {/if}
  </div>
  <div class="wrap" class:fade={!end}>
    <div class="strip" bind:this={strip} onscroll={update} onwheel={onWheel}>
      {#each files as f (f.key)}
        <div class="card" class:missing={f.missing}>
          <!-- Click = open it, to check it is the right file / link. -->
          <button type="button" class="open" title={`${t('att.open')} · ${f.target}`} onclick={() => store.openDraft(f)}>
            <FileBadge kind={f.kind} target={f.target} size={28} missing={f.missing} />
            <span class="txt">
              <span class="nm ellipsis">{f.name || f.target}</span>
              <span class="mt ellipsis">{meta(f)}</span>
            </span>
          </button>
          <button
            type="button"
            class="rm"
            title={t('form.removeFile')}
            aria-label={t('form.removeFile')}
            onclick={() => store.formRemoveFile(f.key)}
          >
            <Icon name="close" size={11} stroke={2.4} />
          </button>
        </div>
      {/each}
    </div>
  </div>
  {#if pages > 1}
    <div class="dots">
      {#each Array.from({ length: pages }, (_, i) => i) as i (i)}
        <i class:on={i === pageIdx}></i>
      {/each}
    </div>
  {/if}
</div>

<style>
  .att {
    display: flex;
    flex-direction: column;
    gap: 7px;
  }
  .ah {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 22px;
  }
  .nav {
    display: flex;
    gap: 5px;
  }
  .nb {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    background: #111115;
    box-shadow: inset 0 0 0 1px #2b2b33;
    color: #d4d4d8;
  }
  .nb:disabled {
    color: #3f3f46;
    cursor: default;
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
    width: 52px;
    border-radius: 0 12px 12px 0;
    background: linear-gradient(90deg, rgba(0, 0, 0, 0), #000);
    pointer-events: none;
  }
  .strip {
    display: flex;
    gap: 6px;
    overflow-x: auto;
    scroll-snap-type: x proximity;
    scrollbar-width: none;
  }
  .strip::-webkit-scrollbar {
    display: none;
  }
  .card {
    display: flex;
    align-items: center;
    gap: 8px;
    flex: none;
    width: 182px;
    padding: 6px 4px 6px 6px;
    border-radius: 12px;
    background: #111115;
    box-shadow: inset 0 0 0 1px #22222a;
    scroll-snap-align: start;
  }
  .card.missing {
    box-shadow: inset 0 0 0 1px #854d0e;
  }
  .card:hover {
    background: #16161b;
  }
  .open {
    display: flex;
    align-items: center;
    gap: 8px;
    flex: 1;
    min-width: 0;
    text-align: left;
  }
  .txt {
    display: flex;
    flex-direction: column;
    gap: 1px;
    flex: 1;
    min-width: 0;
  }
  .nm {
    font: 500 12px/1.2 var(--font);
    color: var(--txt);
  }
  .mt {
    font: 400 10.5px/1.2 var(--font);
    color: #5a5a63;
  }
  .missing .mt {
    color: #fde68a;
  }
  .rm {
    display: grid;
    place-items: center;
    flex: none;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    color: #5a5a63;
  }
  .rm:hover {
    background: #2a1416;
    color: var(--red-soft);
  }
  .dots {
    display: flex;
    justify-content: center;
    gap: 4px;
    margin-top: -1px;
  }
  .dots i {
    width: 4px;
    height: 4px;
    border-radius: 2px;
    background: #3f3f46;
    transition: width 0.2s;
  }
  .dots i.on {
    width: 14px;
    background: #a1a1aa;
  }
</style>
