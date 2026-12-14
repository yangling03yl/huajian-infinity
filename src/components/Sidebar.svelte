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
  //
  // 拖拽源与落点一律按**花匣 id** 记录，绝不用下标：拖拽期间列表可能因
  // refreshNotes / 开关花匣 / 启动恢复而变化，用下标会移动错对象
  // （列表头部插入一个花匣，源下标就指向了别的花匣）。
  let dragBoxId = $state(''); // 正在拖拽的花匣
  let overBoxId = $state(''); // 悬停目标（插入到它之前）
  let boxListEl: HTMLDivElement | undefined = $state();
  let pending: { boxId: string; startX: number; startY: number } | null = null;
  let ghost: HTMLElement | null = null;
  let grabOff = { x: 0, y: 0 };
  const dragOwner = {};

  function onSlotPointerDown(e: PointerEvent, boxId: string): void {
    if (e.button !== 0 || !boxId) return;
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
    pending = { boxId, startX: e.clientX, startY: e.clientY };
  }

  function onWindowPointerMove(e: PointerEvent): void {
    // pointerup 丢在窗口外时按键已松开：丢弃挂起会话，避免指针移回就凭空起拖
    if (pending && e.buttons === 0) {
      pending = null;
      return;
    }
    // 以 dragBoxId 判定会话已开启：即使没有 ghost 也要继续跟踪落点
    if (ghost || dragBoxId) {
      if (ghost) positionGhost(ghost, e.clientX, e.clientY, grabOff.x, grabOff.y);
      nudgeScrollContainer(boxListEl ?? null, e.clientY);
      updateOverBox(e.clientX, e.clientY);
      return;
    }
    if (!pending) return;
    if (Math.hypot(e.clientX - pending.startX, e.clientY - pending.startY) < 6) return;
    beginDrag(e);
  }

  function beginDrag(e: PointerEvent): void {
    const boxId = pending!.boxId;
    if (!claimDrag(dragOwner)) {
      pending = null;
      return;
    }
    try {
      const slot = boxListEl?.querySelector(
        `[data-box-id="${CSS.escape(boxId)}"]`,
      ) as HTMLElement | null;
      const head = slot?.querySelector('.box-head') as HTMLElement | null;
      if (head) {
        const rect = head.getBoundingClientRect();
        grabOff = { x: e.clientX - rect.left, y: e.clientY - rect.top };
        ghost = makeGhost(head);
        positionGhost(ghost, e.clientX, e.clientY, grabOff.x, grabOff.y);
      }
      dragBoxId = boxId;
      pending = null;
    } catch (err) {
      // 任何异常都必须归还拖拽权，否则整个应用的拖拽会永久失效到重启
      releaseDrag(dragOwner, false);
      pending = null;
      throw err;
    }
  }

  function updateOverBox(cx: number, cy: number): void {
    const el = document.elementFromPoint(cx, cy)?.closest('.box-slot') as HTMLElement | null;
    const id = el && boxListEl?.contains(el) ? (el.dataset.boxId ?? '') : '';
    if (!id || id === dragBoxId) {
      if (overBoxId) overBoxId = '';
      return;
    }
    if (overBoxId !== id) overBoxId = id;
  }

  function endDrag(commit: boolean): void {
    const fromId = dragBoxId;
    const toId = overBoxId;
    removeGhost(ghost);
    ghost = null;
    dragBoxId = '';
    overBoxId = '';
    pending = null;
    // 取消型结束不设置 click 抑制
    releaseDrag(dragOwner, commit);
    if (!commit || !fromId || !toId || fromId === toId) return;

    const snapshot = $boxes;
    const moved = snapshot.find((b) => b.info.id === fromId);
    if (!moved) return;
    const rest = snapshot.filter((b) => b.info.id !== fromId);
    const insertAt = rest.findIndex((b) => b.info.id === toId);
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
    if (ghost || dragBoxId) endDrag(true);
    else pending = null;
  }

  function onWindowPointerCancel(): void {
    if (ghost || pending || dragBoxId) endDrag(false);
  }

  function onWindowKeyDown(e: KeyboardEvent): void {
    if (e.key === 'Escape' && (ghost || pending || dragBoxId)) endDrag(false);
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
    {#each $boxes as b (b.info.id)}
      <div
        class="box-slot"
        role="presentation"
        data-box-id={b.info.id}
        class:dragging={dragBoxId === b.info.id}
        class:drag-over={overBoxId === b.info.id && dragBoxId !== b.info.id}
        onpointerdown={(e) => onSlotPointerDown(e, b.info.id)}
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
