<script lang="ts">
  // Google Tasks item (read-only scope: shown, not ticked off here).
  import { store, t } from '../../lib/state.svelte';
  import { fmtDayLabel } from '../../lib/i18n';
  import { parseDayKey } from '../../lib/format';
  import type { TaskItem } from '../../lib/types';
  import Icon from '../../ui/Icon.svelte';

  interface Props {
    task: TaskItem;
  }

  let { task }: Props = $props();

  const due = $derived(task.due ? fmtDayLabel(store.lang, parseDayKey(task.due.slice(0, 10)).getTime(), store.now) : '');
</script>

<div class="tk" class:overdue={task.overdue}>
  <span class="ic"><Icon name="task" size={15} stroke={2} /></span>
  <span class="main">
    <span class="ttl ellipsis">{task.title}</span>
    <span class="meta ellipsis">
      {#if task.overdue}<b>{t('cal.overdue')}</b> · {/if}{due}{due && task.list ? ' · ' : ''}{task.list}
    </span>
  </span>
</div>

<style>
  .tk {
    display: flex;
    align-items: center;
    gap: 9px;
    height: 38px;
    padding: 0 8px 0 2px;
  }
  .ic {
    display: grid;
    place-items: center;
    width: 38px;
    flex: none;
    justify-items: end;
    color: var(--muted);
  }
  .overdue .ic {
    color: var(--red-soft);
  }
  .main {
    display: flex;
    flex-direction: column;
    min-width: 0;
    flex: 1;
    padding-left: 12px;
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
</style>
