<script lang="ts">
  import type { BoxInfo, NoteMeta } from '../lib/types';
  import {
    activeTab,
    openNote,
    removeBoxUI,
    removeNoteUI,
    refreshNotes,
    reorderNotesUI,
    replaceBoxInfo,
    showHint,
    toggleBox,
  } from '../lib/stores';
  import { api, errMsg } from '../lib/api';
  import { discardPending, flushNow } from '../lib/session';
  import { nextColor } from '../lib/colors';
  import {
    claimDrag,
    clickSuppressed,
    makeGhost,
    nudgeScrollContainer,
    positionGhost,
    releaseDrag,
    removeGhost,
  } from '../lib/dnd';
  import Icon from './Icon.svelte';
  import Modal from './Modal.svelte';

  interface Props {
    box: BoxInfo;
    expanded: boolean;
    notes: NoteMeta[];
    onRenameRequest: (boxId: string, noteId: string) => void;
  }
  let { box, expanded, notes, onRenameRequest }: Props = $props();

  const activeKey = $derived($activeTab ? `${$activeTab.boxId}/${$activeTab.noteId}` : null);

  let busy = $state(false);
  let confirmDelete = $state<string | null>(null);
  /** 待删除花笺（响应式：改名后弹窗里的名字要跟着变） */
  const pendingNote = $derived(
    confirmDelete ? (notes.find((n) => n.id === confirmDelete) ?? null) : null,
  );
  /** 保存失败后仍要删除的花笺：必须由用户再确认一次 */
  let forceDelete = $state<string | null>(null);
  const pendingForceNote = $derived(
    forceDelete ? (notes.find((n) => n.id === forceDelete) ?? null) : null,
  );
  /** 保存失败后仍要关闭花匣：必须由用户再确认一次 */
  let confirmClose = $state(false);
  /** 花笺排序拖拽：拖拽源 + 悬停目标行与插入位置（上缘/下缘） */
  let dragNoteId = $state<string | null>(null);
  let dropTarget = $state<{ id: string; pos: 'above' | 'below' } | null>(null);

  let notesEl: HTMLDivElement | undefined = $state();
  let pending: { note: NoteMeta; startX: number; startY: number } | null = null;
  let ghost: HTMLElement | null = null;
  let grabOff = { x: 0, y: 0 };
  const dragOwner = {};

  async function createNote() {
    const used = notes.map((n) => n.color);
    const color = nextColor(used);
    try {
      const meta = await api.createNote(box.id, '未命名花笺', color);
      await refreshNotes(box.id);
      openNote(box.id, meta.id);
      onRenameRequest(box.id, meta.id);
    } catch (e) {
      alert(errMsg(e));
    }
  }

  async function delNote(noteId: string) {
    confirmDelete = null;
    try {
      // 顺序很重要：必须先落盘，再删后端花笺。反过来的话，removeNoteUI 切走标签时
      // 触发的那次 flush 会写进一篇已经删掉的花笺并报错，用户会看到莫名其妙的「保存失败」。
      if (!(await flushNow())) {
        // 保存失败：删除会把尚未落盘的修改一起丢掉，必须让用户看见并确认
        forceDelete = noteId;
        return;
      }
      await api.deleteNote(box.id, noteId);
      removeNoteUI(box.id, noteId);
    } catch (e) {
      alert(errMsg(e));
    }
  }

  /** 用户已在确认框里选择「仍然删除」：放弃这篇花笺尚未落盘的修改后再删 */
  async function forceDelNote(noteId: string): Promise<void> {
    forceDelete = null;
    try {
      await api.deleteNote(box.id, noteId);
      // 删除成功后才放弃未落盘的修改：删除失败时内容必须原样留在纸面上，不能提前当成已保存。
      // 不这样做的话，随后切走标签的那次 flush 会去写一篇已经删掉的花笺并再次失败，把切换卡死。
      discardPending(box.id, noteId);
      removeNoteUI(box.id, noteId);
    } catch (e) {
      alert(errMsg(e));
    }
  }

  async function close() {
    busy = true;
    try {
      const closed = await removeBoxUI(box.id);
      // 保存失败：不能静默关掉花匣（未落盘的内容会跟着丢），弹确认框让用户决定
      if (!closed) confirmClose = true;
    } catch (e) {
      // 关闭失败时花匣必须留在界面上：后端仍持有它，静默移除会让它下次启动自己回来
      alert(errMsg(e));
    } finally {
      busy = false;
    }
  }

  /** 用户已在确认框里选择「仍然关闭」：放弃这只花匣尚未落盘的修改后再关 */
  async function forceClose() {
    confirmClose = false;
    busy = true;
    try {
      await removeBoxUI(box.id, true);
    } catch (e) {
      alert(errMsg(e));
    } finally {
      busy = false;
    }
  }

  async function forceSave() {
    try {
      await api.saveBox(box.id);
    } catch (e) {
      alert(errMsg(e));
    }
  }

  // ---- 花匣重命名：名字就是磁盘文件名，改名会真改文件 ----

  let editingName = $state(false);
  let nameText = $state('');
  let nameInput: HTMLInputElement | undefined = $state();

  function startRenameBox(): void {
    if (editingName) return;
    nameText = box.name;
    editingName = true;
  }

  $effect(() => {
    if (editingName) {
      nameInput?.focus();
      nameInput?.select();
    }
  });

  async function commitBoxName(): Promise<void> {
    if (!editingName) return;
    editingName = false;
    const next = nameText.trim();
    if (!next || next === box.name) return; // 空名/未改动：静默放弃
    try {
      const info = await api.renameBox(box.id, next);
      replaceBoxInfo(info);
      showHint(`花匣已重命名为「${info.name}」`);
    } catch (e) {
      // 非法名/重名/文件被占用的中文文案都由后端给出
      alert(errMsg(e));
    }
  }

  /** 键盘操作：只有焦点落在行本身时才响应，行内按钮的按键不冒泡到这里 */
  function onRowKey(e: KeyboardEvent, act: () => void): void {
    if (e.target !== e.currentTarget) return;
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      act();
    }
  }

  // ---- 侧边栏花笺拖拽排序（指针事件自实现，仅限同一花匣内；Windows WebView2
  // 在 dragDropEnabled 下禁用 HTML5 DnD，故不能用 draggable 原生拖拽） ----

  function onNotePointerDown(e: PointerEvent, note: NoteMeta): void {
    if (e.button !== 0) return;
    if ((e.target as HTMLElement).closest('button')) return; // 行内按钮不发起拖拽
    try {
      (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    } catch {
      /* 捕获失败不影响后续流程 */
    }
    pending = { note, startX: e.clientX, startY: e.clientY };
  }

  function onWindowPointerMove(e: PointerEvent): void {
    // 指针已无按键（pointerup 丢在窗口外）：丢弃挂起的会话，
    // 否则指针移回窗口时会"凭空"起拖
    if (pending && e.buttons === 0) {
      pending = null;
      return;
    }
    // 以 dragNoteId 判定会话是否已开启：取不到行时没有 ghost，但仍要继续跟踪落点
    if (ghost || dragNoteId !== null) {
      if (ghost) positionGhost(ghost, e.clientX, e.clientY, grabOff.x, grabOff.y);
      // 真正可滚动的是侧栏的 .box-list，不是高度被内容撑开的 .notes
      nudgeScrollContainer(notesEl?.closest('.box-list') as HTMLElement | null, e.clientY);
      updateDropTarget(e.clientX, e.clientY);
      return;
    }
    if (!pending) return;
    if (Math.hypot(e.clientX - pending.startX, e.clientY - pending.startY) < 6) return;
    beginDrag(e);
  }

  function beginDrag(e: PointerEvent): void {
    const note = pending!.note;
    if (!claimDrag(dragOwner)) {
      pending = null;
      return;
    }
    try {
      // note.id 来自 box.json（外部数据），必须转义才能安全拼进属性选择器
      const row = notesEl?.querySelector(
        `[data-note-id="${CSS.escape(note.id)}"]`,
      ) as HTMLElement | null;
      if (row) {
        const rect = row.getBoundingClientRect();
        grabOff = { x: e.clientX - rect.left, y: e.clientY - rect.top };
        ghost = makeGhost(row);
        positionGhost(ghost, e.clientX, e.clientY, grabOff.x, grabOff.y);
      }
      dragNoteId = note.id;
      pending = null;
    } catch (err) {
      // 任何异常都必须归还拖拽权：漏一次，dragOwner 会被永久占用，
      // 整个应用的拖拽排序直到重启都失效（见 dnd.ts 的不变量说明）
      releaseDrag(dragOwner, false);
      pending = null;
      throw err;
    }
  }

  function updateDropTarget(cx: number, cy: number): void {
    const src = dragNoteId;
    if (!src) return;
    const el = document.elementFromPoint(cx, cy)?.closest('.note-row') as HTMLElement | null;
    const id = el && notesEl?.contains(el) ? (el.dataset.noteId ?? null) : null;
    if (!id || id === src) {
      if (dropTarget) dropTarget = null;
      return;
    }
    const rect = el!.getBoundingClientRect();
    const pos: 'above' | 'below' = cy < rect.top + rect.height / 2 ? 'above' : 'below';
    if (dropTarget?.id !== id || dropTarget?.pos !== pos) dropTarget = { id, pos };
  }

  function endDrag(commit: boolean): void {
    const src = dragNoteId;
    const target = dropTarget;
    removeGhost(ghost);
    ghost = null;
    dragNoteId = null;
    dropTarget = null;
    pending = null;
    // 取消型结束（Esc / pointercancel）不设置 click 抑制，避免吞掉紧随其后的正常点击
    releaseDrag(dragOwner, commit);
    if (!commit || !src || !target) return;
    commitOrder(moveNote(notes, src, target.id, target.pos));
  }

  function onWindowPointerUp(): void {
    // 只要会话已开启就必须走 endDrag → releaseDrag，否则 dragOwner 永久占用、
    // 整个应用的拖拽会失效到重启
    if (ghost || dragNoteId !== null) endDrag(true);
    else pending = null;
  }

  function onWindowPointerCancel(): void {
    if (ghost || pending || dragNoteId !== null) endDrag(false);
  }

  function onWindowKeyDown(e: KeyboardEvent): void {
    if (e.key === 'Escape' && (ghost || pending || dragNoteId !== null)) endDrag(false);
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

  /** 把 fromId 的花笺移动到 targetId 的上/下缘，返回新数组（不改动时返回原数组） */
  function moveNote(
    list: NoteMeta[],
    fromId: string,
    targetId: string,
    pos: 'above' | 'below',
  ): NoteMeta[] {
    const from = list.findIndex((n) => n.id === fromId);
    if (from < 0) return list;
    const next = [...list];
    const [moved] = next.splice(from, 1);
    const to = next.findIndex((n) => n.id === targetId);
    if (to < 0) return list;
    next.splice(pos === 'below' ? to + 1 : to, 0, moved);
    return next;
  }

  function commitOrder(next: NoteMeta[]): void {
    const order = next.map((n) => n.id);
    if (order.every((id, i) => id === notes[i]?.id)) return; // 顺序未变化
    reorderNotesUI(box.id, order);
    void api.reorderNotes(box.id, order).catch((e: unknown) => {
      alert(errMsg(e));
      void refreshNotes(box.id);
    });
  }
</script>

<div class="box">
  <div
    class="box-head"
    role="button"
    tabindex="0"
    aria-expanded={expanded}
    onclick={(e) => {
      // 行内按钮（重命名/新建/保存/关闭）自己处理点击，不折叠花匣
      if ((e.target as HTMLElement).closest('.actions')) return;
      if (!clickSuppressed()) toggleBox(box.id);
    }}
    onkeydown={(e) => onRowKey(e, () => toggleBox(box.id))}
    ondblclick={(e) => {
      // 只认双击花匣名：双击箭头/计数等区域仍按折叠处理
      if ((e.target as HTMLElement).closest('.box-name')) startRenameBox();
    }}
  >
    <span class="caret" class:open={expanded}><Icon name="chevronRight" size={13} stroke={2} /></span>
    {#if editingName}
      <input
        bind:this={nameInput}
        bind:value={nameText}
        class="box-name-input"
        title="回车确认，Esc 取消"
        onclick={(e) => e.stopPropagation()}
        ondblclick={(e) => e.stopPropagation()}
        onkeydown={(e) => {
          if (e.key === 'Enter') void commitBoxName();
          if (e.key === 'Escape') editingName = false;
        }}
        onblur={() => void commitBoxName()}
      />
    {:else}
      <span class="box-name" title={box.path}>{box.name}</span>
    {/if}
    <span class="chip">{notes.length}</span>
    <span class="actions">
      <button
        class="icon-btn"
        type="button"
        title="重命名花匣（改文件名）"
        aria-label="重命名花匣"
        onclick={startRenameBox}
      >
        <Icon name="pencil" size={14} />
      </button>
      <button class="icon-btn" type="button" title="新建花笺" aria-label="新建花笺" onclick={createNote}>
        <Icon name="plus" size={15} />
      </button>
      <button
        class="icon-btn"
        type="button"
        title="强制保存花匣"
        aria-label="强制保存花匣"
        onclick={forceSave}
      >
        <Icon name="save" size={14} />
      </button>
      <button
        class="icon-btn"
        type="button"
        title="关闭花匣"
        aria-label="关闭花匣"
        onclick={close}
        disabled={busy}
      >
        <Icon name="close" size={14} />
      </button>
    </span>
  </div>

  {#if expanded}
    <div class="notes" bind:this={notesEl}>
      {#if notes.length === 0}
        <div class="empty">空花匣，点 ＋ 新建花笺</div>
      {:else}
        {#each notes as note (note.id)}
          {@const key = `${box.id}/${note.id}`}
          <div
            class="note-row"
            class:active={activeKey === key}
            class:dragging={dragNoteId === note.id}
            class:drop-above={dropTarget?.id === note.id && dropTarget.pos === 'above'}
            class:drop-below={dropTarget?.id === note.id && dropTarget.pos === 'below'}
            role="button"
            tabindex="0"
            data-note-id={note.id}
            onclick={() => {
              if (clickSuppressed()) return;
              openNote(box.id, note.id);
            }}
            onkeydown={(e) => onRowKey(e, () => openNote(box.id, note.id))}
            ondblclick={() => onRenameRequest(box.id, note.id)}
            onpointerdown={(e) => onNotePointerDown(e, note)}
          >
            <span class="dot" style="background:{note.color}"></span>
            <span class="title" title={note.title}>{note.title || '未命名花笺'}</span>
            <span class="actions">
              <button
                class="icon-btn danger"
                type="button"
                title="删除花笺"
                aria-label="删除花笺"
                onclick={(e) => {
                  e.stopPropagation();
                  confirmDelete = note.id;
                }}
              >
                <Icon name="trash" size={13} />
              </button>
            </span>
          </div>
        {/each}
      {/if}
    </div>
  {/if}
</div>

{#if confirmDelete}
  <Modal title="删除花笺" onClose={() => (confirmDelete = null)}>
    <p>
      确定删除「{pendingNote?.title || '未命名花笺'}」？该花笺会从花匣中移除，快照一并删除。
    </p>
    {#snippet actions()}
      <button class="btn ghost" type="button" onclick={() => (confirmDelete = null)}>取消</button>
      <button
        class="btn danger"
        type="button"
        onclick={() => confirmDelete && delNote(confirmDelete)}
      >
        删除
      </button>
    {/snippet}
  </Modal>
{/if}

{#if forceDelete}
  <Modal title="删除花笺" onClose={() => (forceDelete = null)}>
    <p>
      保存失败：正在编辑的花笺有修改没有写入磁盘。删除「{pendingForceNote?.title ||
        '未命名花笺'}」会丢弃尚未保存的修改。
    </p>
    {#snippet actions()}
      <button class="btn ghost" type="button" onclick={() => (forceDelete = null)}>取消</button>
      <button
        class="btn danger"
        type="button"
        onclick={() => forceDelete && forceDelNote(forceDelete)}
      >
        仍然删除
      </button>
    {/snippet}
  </Modal>
{/if}

{#if confirmClose}
  <Modal title="关闭花匣" onClose={() => (confirmClose = false)}>
    <p>保存失败：正在编辑的花笺有修改没有写入磁盘。关闭花匣会丢弃尚未保存的修改。</p>
    {#snippet actions()}
      <button class="btn ghost" type="button" onclick={() => (confirmClose = false)}>取消</button>
      <button class="btn danger" type="button" onclick={() => forceClose()}>仍然关闭</button>
    {/snippet}
  </Modal>
{/if}

<style>
  .box {
    margin-bottom: 2px;
  }
  .box-head {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 32px;
    padding: 0 6px 0 6px;
    cursor: pointer;
    border-radius: var(--r-sm);
    user-select: none;
  }
  .box-head:hover {
    background: var(--hover);
  }
  .caret {
    display: inline-flex;
    color: var(--ink-3);
    transition: transform var(--dur) var(--ease);
    flex: none;
  }
  .caret.open {
    transform: rotate(90deg);
  }
  .box-name {
    font-weight: 600;
    font-size: 13.5px;
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  /* 花匣名原地编辑（交互与标签栏的花笺改名一致） */
  .box-name-input {
    flex: 1;
    min-width: 0;
    height: 24px;
    padding: 0 6px;
    border: 1px solid var(--accent);
    border-radius: var(--r-xs);
    background: var(--paper);
    color: var(--ink);
    outline: none;
    font: inherit;
    font-weight: 600;
  }
  .actions {
    display: none;
    align-items: center;
    gap: 1px;
    flex: none;
  }
  .box-head:hover .actions,
  .box-head:focus-within .actions {
    display: inline-flex;
  }
  /* 行内按钮比独立按钮小一号，避免挤掉标题 */
  .actions :global(.icon-btn) {
    width: 22px;
    height: 22px;
  }
  .notes {
    padding: 1px 0 4px;
  }
  .note-row {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 30px;
    padding: 0 6px 0 24px;
    cursor: pointer;
    border-radius: var(--r-sm);
    user-select: none;
    position: relative;
    color: var(--ink-2);
  }
  .note-row:hover {
    background: var(--hover);
    color: var(--ink);
  }
  .note-row.active {
    background: var(--accent-soft);
    color: var(--ink);
    font-weight: 600;
  }
  /* 选中行左侧的强调色竖条：与纸面上的朱印呼应 */
  .note-row.active::before {
    content: '';
    position: absolute;
    left: 8px;
    top: 7px;
    bottom: 7px;
    width: 2px;
    border-radius: 2px;
    background: var(--accent);
  }
  .note-row.dragging {
    opacity: 0.4;
  }
  /* 落点指示线：悬停目标行的上/下缘 */
  .note-row.drop-above::after,
  .note-row.drop-below::after {
    content: '';
    position: absolute;
    left: 8px;
    right: 6px;
    height: 2px;
    border-radius: 2px;
    background: var(--accent);
    pointer-events: none;
  }
  .note-row.drop-above::after {
    top: -1px;
  }
  .note-row.drop-below::after {
    bottom: -1px;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    flex: none;
    box-shadow: inset 0 0 0 1px rgba(0, 0, 0, 0.14);
  }
  .title {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 13px;
  }
  .note-row .actions {
    display: none;
  }
  .note-row:hover .actions,
  .note-row:focus-within .actions {
    display: inline-flex;
  }
  .empty {
    color: var(--ink-3);
    font-size: 12px;
    padding: 4px 8px 8px 24px;
  }
</style>
