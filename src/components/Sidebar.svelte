<script lang="ts">
  import { boxes, showHint } from '../lib/stores';
  import { api, errMsg } from '../lib/api';
  import {
    claimDrag,
    makeGhost,
    nudgeScrollContainer,
    positionGhost,
    releaseDrag,
    removeGhost,
  } from '../lib/dnd';
  import BoxItem from './BoxItem.svelte';
  import Icon from './Icon.svelte';

  interface Props {
    onNewBox: () => void;
    onOpenBox: () => void;
    onRenameRequest: (boxId: string, noteId: string) => void;
  }
  let { onNewBox, onOpenBox, onRenameRequest }: Props = $props();

  // ---- 花匣排序拖拽（指针事件自实现；Windows WebView2 在 dragDropEnabled 下
  // 禁用 HTML5 DnD，故不能用 draggable 原生拖拽） ----
  let dragIdx = $state(-1); // 正在拖拽的花匣
  let overIdx = $state(-1); // 悬停目标槽位（插入到它之前）
  let boxListEl: HTMLDivElement | undefined = $state();
  let pending: { idx: number; startX: number; startY: number } | null = null;
  let ghost: HTMLElement | null = null;
  let grabOff = { x: 0, y: 0 };
  const dragOwner = {};

  function onSlotPointerDown(e: PointerEvent, idx: number): void {
    if (e.button !== 0) return;
    const t = e.target as HTMLElement;
    // 只有花匣标题栏能发起拖拽；行内按钮、花笺行（由 BoxItem 自己处理）除外
    const head = t.closest('.box-head');
    if (t.closest('button') || !head) return;
    // 捕获在 box-head 上：保证指针移出窗口外也能收到 pointerup，
    // 同时 click 仍落在 head 上，不破坏折叠/展开
    try {
      (head as HTMLElement).setPointerCapture(e.pointerId);
    } catch {
      /* 捕获失败不影响后续流程 */
    }
    pending = { idx, startX: e.clientX, startY: e.clientY };
  }

  function onWindowPointerMove(e: PointerEvent): void {
    // pointerup 丢在窗口外时按键已松开：丢弃挂起会话，避免指针移回就凭空起拖
    if (pending && e.buttons === 0) {
      pending = null;
      return;
    }
    // 以 dragIdx 判定会话已开启：即使没有 ghost 也要继续跟踪落点
    if (ghost || dragIdx !== -1) {
      if (ghost) positionGhost(ghost, e.clientX, e.clientY, grabOff.x, grabOff.y);
      nudgeScrollContainer(boxListEl ?? null, e.clientY);
      updateOverIdx(e.clientX, e.clientY);
      return;
    }
    if (!pending) return;
    if (Math.hypot(e.clientX - pending.startX, e.clientY - pending.startY) < 6) return;
    beginDrag(e);
  }

  function beginDrag(e: PointerEvent): void {
    const idx = pending!.idx;
    if (!claimDrag(dragOwner)) {
      pending = null;
      return;
    }
    const head = boxListEl?.children[idx]?.querySelector('.box-head') as HTMLElement | null;
    if (head) {
      const rect = head.getBoundingClientRect();
      grabOff = { x: e.clientX - rect.left, y: e.clientY - rect.top };
      ghost = makeGhost(head);
      positionGhost(ghost, e.clientX, e.clientY, grabOff.x, grabOff.y);
    }
    dragIdx = idx;
    pending = null;
  }

  function updateOverIdx(cx: number, cy: number): void {
    const el = document.elementFromPoint(cx, cy)?.closest('.box-slot') as HTMLElement | null;
    if (!el || !boxListEl?.contains(el)) {
      if (overIdx !== -1) overIdx = -1;
      return;
    }
    const idx = Array.prototype.indexOf.call(boxListEl.children, el);
    if (idx === dragIdx) {
      if (overIdx !== -1) overIdx = -1;
    } else if (overIdx !== idx) {
      overIdx = idx;
    }
  }

  function endDrag(commit: boolean): void {
    const from = dragIdx;
    const to = overIdx;
    removeGhost(ghost);
    ghost = null;
    dragIdx = -1;
    overIdx = -1;
    pending = null;
    // 取消型结束不设置 click 抑制
    releaseDrag(dragOwner, commit);
    if (!commit || from < 0 || to < 0 || from === to) return;

    // 按 boxId 重算顺序：拖拽期间列表可能因 refreshNotes/开关花匣而变化，
    // 用拖拽开始时的下标会插错位置
    const snapshot = $boxes;
    const moved = snapshot[from];
    if (!moved) return;
    const targetId = snapshot[to]?.info.id ?? null;
    const rest = snapshot.filter((b) => b.info.id !== moved.info.id);
    const insertAt = targetId === null ? rest.length : rest.findIndex((b) => b.info.id === targetId);
    if (insertAt < 0) return;
    const next = [...rest.slice(0, insertAt), moved, ...rest.slice(insertAt)];
    const order = next.map((b) => b.info.id);
    if (order.every((id, i) => id === snapshot[i]?.info.id)) return; // 顺序未变

    boxes.set(next); // 乐观更新
    void api.reorderBoxes(order).catch((e: unknown) => {
      boxes.set(snapshot); // 失败回滚，保证界面与磁盘一致
      showHint(`花匣排序保存失败：${errMsg(e)}`);
    });
  }

  function onWindowPointerUp(): void {
    // 只要会话已开启就必须 releaseDrag，否则拖拽权永久泄漏
    if (ghost || dragIdx !== -1) endDrag(true);
    else pending = null;
  }

  function onWindowPointerCancel(): void {
    if (ghost || pending || dragIdx !== -1) endDrag(false);
  }

  function onWindowKeyDown(e: KeyboardEvent): void {
    if (e.key === 'Escape' && (ghost || pending || dragIdx !== -1)) endDrag(false);
  }

  $effect(() => {
    window.addEventListener('pointermove', onWindowPointerMove);
    window.addEventListener('pointerup', onWindowPointerUp);
    window.addEventListener('pointercancel', onWindowPointerCancel);
    window.addEventListener('keydown', onWindowKeyDown);
    return () => {
      window.removeEventListener('pointermove', onWindowPointerMove);
      window.removeEventListener('pointerup', onWindowPointerUp);
      window.removeEventListener('pointercancel', onWindowPointerCancel);
      window.removeEventListener('keydown', onWindowKeyDown);
    };
  });
</script>

<aside class="sidebar">
  <div class="side-head">
    <span class="side-title">花匣</span>
    <div class="side-actions">
      <button class="icon-btn" type="button" title="新建花匣" aria-label="新建花匣" onclick={onNewBox}>
        <Icon name="plus" />
      </button>
      <button
        class="icon-btn"
        type="button"
        title="打开花匣（.hxl）"
        aria-label="打开花匣"
        onclick={onOpenBox}
      >
        <Icon name="folder" />
      </button>
    </div>
  </div>

  <div class="box-list" bind:this={boxListEl}>
    {#each $boxes as b, i (b.info.id)}
      <div
        class="box-slot"
        role="presentation"
        class:dragging={dragIdx === i}
        class:drag-over={overIdx === i && dragIdx !== i}
        onpointerdown={(e) => onSlotPointerDown(e, i)}
      >
        <BoxItem
          box={b.info}
          expanded={b.expanded}
          notes={b.notes}
          {onRenameRequest}
        />
      </div>
    {:else}
      <div class="hint">
        <Icon name="folder" size={26} stroke={1.3} />
        <p>还没有打开的花匣</p>
        <p class="sub">点右上角 ＋ 新建，或打开一个 .hxl 文件</p>
      </div>
    {/each}
  </div>
</aside>

<style>
  .sidebar {
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--desk);
    overflow: hidden;
  }
  .side-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 36px;
    padding: 0 8px 0 14px;
    flex: none;
  }
  .side-title {
    font-size: 11.5px;
    font-weight: 700;
    letter-spacing: 0.14em;
    color: var(--ink-3);
  }
  .side-actions {
    display: flex;
    gap: 2px;
  }
  .box-list {
    flex: 1;
    overflow-y: auto;
    padding: 2px 6px 14px;
  }
  .box-slot {
    position: relative;
    border-radius: var(--r-md);
  }
  .box-slot.dragging {
    opacity: 0.4;
  }
  /* 落点指示：目标花匣上方一条强调色细线 */
  .box-slot.drag-over::before {
    content: '';
    position: absolute;
    left: 6px;
    right: 6px;
    top: -2px;
    height: 2px;
    border-radius: 2px;
    background: var(--accent);
    z-index: 2;
  }
  .hint {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    padding: 48px 16px;
    color: var(--ink-3);
    text-align: center;
  }
  .hint p {
    margin: 0;
    font-size: 13px;
  }
  .hint .sub {
    font-size: 12px;
    opacity: 0.85;
  }
</style>
