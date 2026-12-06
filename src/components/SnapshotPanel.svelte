<script lang="ts">
  import { api, errMsg } from '../lib/api';
  import type { SnapshotMeta } from '../lib/types';
  import Icon from './Icon.svelte';
  import Modal from './Modal.svelte';

  interface Props {
    /** 面板始终作用在「它正在显示的这篇花笺」上，由父组件把当前标签传进来 */
    boxId: string;
    noteId: string;
    /** 复制快照（父组件负责 flush + 调后端），返回后本组件重新拉列表 */
    onCreateSnapshot: () => Promise<void>;
    onCompare: (meta: SnapshotMeta) => void;
    onRestored: (meta: SnapshotMeta) => Promise<void>;
    onClose: () => void;
  }
  let { boxId, noteId, onCreateSnapshot, onCompare, onRestored, onClose }: Props = $props();

  let snapshots = $state<SnapshotMeta[]>([]);
  let loading = $state(true);
  let confirmRestore = $state<SnapshotMeta | null>(null);
  let confirmDelete = $state<SnapshotMeta | null>(null);
  let busy = $state(false);

  async function refresh(): Promise<void> {
    if (!boxId || !noteId) {
      snapshots = [];
      loading = false;
      return;
    }
    loading = true;
    try {
      snapshots = (await api.listSnapshots(boxId, noteId)).reverse();
    } catch (e) {
      snapshots = [];
      alert(errMsg(e));
    } finally {
      loading = false;
    }
  }

  // 显式读取 boxId/noteId 建立依赖：切换花笺时重新拉取，
  // 否则面板里显示的还是上一篇的快照，操作会打到错误的 id 上
  $effect(() => {
    if (!boxId || !noteId) {
      snapshots = [];
      loading = false;
      return;
    }
    void refresh();
  });

  async function create(): Promise<void> {
    busy = true;
    try {
      await onCreateSnapshot();
      // 新建后必须重拉列表，否则用户以为没创建成功、会重复点击
      await refresh();
    } finally {
      busy = false;
    }
  }

  async function restore(meta: SnapshotMeta): Promise<void> {
    confirmRestore = null;
    busy = true;
    try {
      await onRestored(meta);
      await refresh();
    } finally {
      busy = false;
    }
  }

  async function remove(meta: SnapshotMeta): Promise<void> {
    confirmDelete = null;
    busy = true;
    try {
      await api.deleteSnapshot(boxId, noteId, meta.id);
      await refresh();
    } catch (e) {
      alert(errMsg(e));
    } finally {
      busy = false;
    }
  }

  function fmtTime(iso: string): string {
    const d = new Date(iso);
    if (Number.isNaN(d.getTime())) return iso;
    const pad = (n: number) => String(n).padStart(2, '0');
    return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
  }
</script>

<aside class="snap-panel">
  <header class="panel-head">
    <span class="title">快照记录</span>
    <button class="icon-btn" type="button" title="关闭" aria-label="关闭快照记录" onclick={onClose}>
      <Icon name="close" size={15} />
    </button>
  </header>

  <div class="panel-actions">
    <button
      class="btn primary block"
      type="button"
      title="把当前正文保存为一个新快照"
      disabled={busy}
      onclick={() => void create()}
    >
      <Icon name="snapshot" size={14} />
      复制当前快照
    </button>
  </div>

  <div class="list">
    {#if loading}
      <div class="hint">载入中…</div>
    {:else if snapshots.length === 0}
      <div class="hint">
        <p>还没有快照</p>
        <p class="sub">点上方按钮，把当前正文存成第一个版本</p>
      </div>
    {:else}
      {#each snapshots as s (s.id)}
        <div class="snap-item">
          <span class="rail" aria-hidden="true"><i class="node"></i></span>
          <div class="texts">
            <span class="label"><b class="ver">v{s.version}</b>{s.label}</span>
            <span class="time">{fmtTime(s.created_at)}</span>
          </div>
          <div class="snap-actions">
            <button
              class="icon-btn"
              type="button"
              title="与当前正文对比"
              aria-label="与当前正文对比"
              onclick={() => onCompare(s)}
            >
              <Icon name="compare" size={14} />
            </button>
            <button
              class="icon-btn"
              type="button"
              title="恢复此版本为正文"
              aria-label="恢复此版本为正文"
              onclick={() => (confirmRestore = s)}
            >
              <Icon name="restore" size={14} />
            </button>
            <button
              class="icon-btn danger"
              type="button"
              title="删除此快照"
              aria-label="删除此快照"
              onclick={() => (confirmDelete = s)}
            >
              <Icon name="trash" size={14} />
            </button>
          </div>
        </div>
      {/each}
    {/if}
  </div>

  {#if busy}
    <div class="hint busy">处理中…</div>
  {/if}
</aside>

{#if confirmRestore}
  <Modal title="恢复快照" onClose={() => (confirmRestore = null)}>
    <p>
      将正文恢复为「{confirmRestore.label}」（v{confirmRestore.version}）？当前正文将被覆盖，该快照本身保留。
    </p>
    {#snippet actions()}
      <button class="btn ghost" type="button" onclick={() => (confirmRestore = null)}>取消</button>
      <button class="btn primary" type="button" onclick={() => restore(confirmRestore!)}>恢复</button>
    {/snippet}
  </Modal>
{/if}

{#if confirmDelete}
  <Modal title="删除快照" onClose={() => (confirmDelete = null)}>
    <p>确定删除「{confirmDelete.label}」（v{confirmDelete.version}）？删除后不可恢复。</p>
    {#snippet actions()}
      <button class="btn ghost" type="button" onclick={() => (confirmDelete = null)}>取消</button>
      <button class="btn danger" type="button" onclick={() => remove(confirmDelete!)}>删除</button>
    {/snippet}
  </Modal>
{/if}

<style>
  /* 与纸面并排的一栏（不覆盖纸面）：打开时纸面收窄，工具条与正文仍可点 */
  .snap-panel {
    flex: none;
    width: 312px;
    display: flex;
    flex-direction: column;
    background: var(--paper);
    border-left: 1px solid var(--line);
    box-shadow: var(--shadow-2);
    animation: panel-in 180ms var(--ease);
  }
  .panel-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 42px;
    padding: 0 8px 0 16px;
    border-bottom: 1px solid var(--line);
    flex: none;
  }
  .title {
    font-size: 13px;
    font-weight: 700;
    letter-spacing: 0.04em;
    color: var(--ink);
  }
  .panel-actions {
    padding: 12px 14px;
    border-bottom: 1px solid var(--line);
    flex: none;
  }
  .list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 8px 8px 14px 10px;
  }
  /* 时间线：一条竖线串起所有版本，节点落在每条记录的中线上 */
  .snap-item {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 4px 8px 0;
    border-radius: var(--r-sm);
  }
  .snap-item:hover {
    background: var(--hover);
  }
  .rail {
    position: relative;
    width: 16px;
    align-self: stretch;
    flex: none;
  }
  .rail::before {
    content: '';
    position: absolute;
    left: 7px;
    top: -8px;
    bottom: -8px;
    width: 1px;
    background: var(--line);
  }
  .list > .snap-item:first-child .rail::before {
    top: 50%;
  }
  .list > .snap-item:last-child .rail::before {
    bottom: 50%;
  }
  .node {
    position: absolute;
    left: 4px;
    top: 50%;
    transform: translateY(-50%);
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--paper);
    border: 1.5px solid var(--accent);
  }
  .texts {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
    overflow: hidden;
  }
  .label {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
    color: var(--ink);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .ver {
    flex: none;
    font-size: 11px;
    font-weight: 700;
    color: var(--accent);
    font-variant-numeric: tabular-nums;
  }
  .time {
    font-size: 11.5px;
    color: var(--ink-3);
    font-variant-numeric: tabular-nums;
  }
  .snap-actions {
    display: none;
    gap: 1px;
    flex: none;
  }
  .snap-item:hover .snap-actions,
  .snap-item:focus-within .snap-actions {
    display: inline-flex;
  }
  .hint {
    padding: 30px 14px;
    text-align: center;
    color: var(--ink-3);
    font-size: 12.5px;
    line-height: 1.8;
  }
  .hint p {
    margin: 0;
  }
  .hint .sub {
    font-size: 12px;
    opacity: 0.85;
  }
  .hint.busy {
    padding: 6px;
    border-top: 1px solid var(--line);
  }
  @keyframes panel-in {
    from {
      opacity: 0;
      transform: translateX(10px);
    }
  }
</style>
