<script lang="ts">
  import { get } from 'svelte/store';
  import { tabs, activeTab, openNote, closeTab, patchNote, boxes, refreshNotes } from '../lib/stores';
  import { api, errMsg } from '../lib/api';
  import { nextColor } from '../lib/colors';
  import type { NoteMeta } from '../lib/types';
  import ColorPicker from './ColorPicker.svelte';
  import Icon from './Icon.svelte';

  interface Props {
    renameTarget: { boxId: string; noteId: string } | null;
    onRenameDone: () => void;
  }
  let { renameTarget, onRenameDone }: Props = $props();

  let editing = $state<{ boxId: string; noteId: string } | null>(null);
  let editText = $state('');
  let colorFor = $state<{ boxId: string; noteId: string } | null>(null);
  /** 调色盘弹出位置：贴着被点的那颗色点，而不是永远停在标签栏最左 */
  let anchorX = $state(0);
  let titleInput: HTMLInputElement | undefined = $state();
  let barEl: HTMLDivElement | undefined = $state();

  /**
   * 花笺元信息的响应式索引。
   *
   * 不能再用 `boxById()`（内部是 `get(boxes)`）：`get()` 不参与 Svelte 的依赖收集，
   * 于是改名/改色后标签栏不会重渲染，用户会看到侧栏已更新、标签还是旧标题。
   * 这里显式读 `$boxes`，任何一次 patchNote 都能驱动更新。
   */
  const noteMap = $derived(
    new Map<string, NoteMeta>(
      $boxes.flatMap((b) => b.notes.map((n) => [`${b.info.id}/${n.id}`, n] as const)),
    ),
  );

  function noteOf(boxId: string, noteId: string): NoteMeta | undefined {
    return noteMap.get(`${boxId}/${noteId}`);
  }

  /**
   * 取标题但**不建立响应式依赖**：改名输入框正在编辑时，如果 boxes 因刷新而变化
   * 重新触发这个 effect，就会把用户正在输入的内容重置掉。
   */
  function snapshotTitle(boxId: string, noteId: string): string {
    return (
      get(boxes).find((b) => b.info.id === boxId)?.notes.find((n) => n.id === noteId)?.title ?? ''
    );
  }

  $effect(() => {
    if (renameTarget) {
      editing = { ...renameTarget };
      editText = snapshotTitle(renameTarget.boxId, renameTarget.noteId);
    }
  });

  $effect(() => {
    if (editing) titleInput?.focus();
  });

  async function commitRename(): Promise<void> {
    const target = editing;
    editing = null;
    onRenameDone();
    if (!target) return;
    const title = editText.trim();
    if (!title) return;
    if (title === noteOf(target.boxId, target.noteId)?.title) return;
    try {
      await api.renameNote(target.boxId, target.noteId, title);
      patchNote(target.boxId, target.noteId, { title });
    } catch (e) {
      alert(errMsg(e));
    }
  }

  async function changeColor(boxId: string, noteId: string, color: string): Promise<void> {
    colorFor = null;
    try {
      await api.setNoteColor(boxId, noteId, color);
      patchNote(boxId, noteId, { color });
    } catch (e) {
      alert(errMsg(e));
    }
  }

  async function newNote(): Promise<void> {
    const tab = $activeTab;
    if (!tab) return;
    const box = $boxes.find((b) => b.info.id === tab.boxId);
    if (!box) return;
    const color = nextColor(box.notes.map((n) => n.color));
    try {
      const meta = await api.createNote(tab.boxId, '未命名花笺', color);
      await refreshNotes(tab.boxId);
      openNote(tab.boxId, meta.id);
      onRenameDone();
      editing = { boxId: tab.boxId, noteId: meta.id };
      editText = '未命名花笺';
    } catch (e) {
      alert(errMsg(e));
    }
  }

  function closeCurrentTab(t: { boxId: string; noteId: string }): void {
    if (editing && editing.boxId === t.boxId && editing.noteId === t.noteId) {
      editing = null;
      onRenameDone();
    }
    closeTab(t);
  }

  function pickColor(c: string): void {
    const target = colorFor;
    colorFor = null;
    if (target) void changeColor(target.boxId, target.noteId, c);
  }

  function openColorPicker(e: MouseEvent, boxId: string, noteId: string): void {
    if (!noteOf(boxId, noteId)) return;
    const dot = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const bar = barEl?.getBoundingClientRect();
    anchorX = bar ? Math.max(0, dot.left - bar.left - 40) : 0;
    colorFor = { boxId, noteId };
  }

  function onTabKey(e: KeyboardEvent, t: { boxId: string; noteId: string }): void {
    if (e.target !== e.currentTarget) return;
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      openNote(t.boxId, t.noteId);
    }
  }
</script>

<div class="tabbar" bind:this={barEl}>
  <div class="tabs">
    {#each $tabs as t (t.boxId + t.noteId)}
      {@const isActive = $activeTab?.boxId === t.boxId && $activeTab?.noteId === t.noteId}
      {@const isEditing = editing?.boxId === t.boxId && editing?.noteId === t.noteId}
      {@const note = noteOf(t.boxId, t.noteId)}
      <div
        class="tab"
        class:active={isActive}
        role="button"
        tabindex="0"
        aria-current={isActive ? 'page' : undefined}
        onclick={() => openNote(t.boxId, t.noteId)}
        onkeydown={(e) => onTabKey(e, t)}
        ondblclick={(e) => {
          if ((e.target as HTMLElement).closest('button')) return;
          editing = { boxId: t.boxId, noteId: t.noteId };
          editText = note?.title ?? '';
        }}
      >
        <button
          class="dot-btn"
          type="button"
          title="修改花笺颜色"
          aria-label="修改花笺颜色"
          onclick={(e) => {
            e.stopPropagation();
            openColorPicker(e, t.boxId, t.noteId);
          }}
        >
          <span class="tabs-dot" style="background:{note?.color || '#888'}"></span>
        </button>
        {#if isEditing}
          <input
            bind:this={titleInput}
            bind:value={editText}
            class="tab-title-input"
            onkeydown={(e) => {
              if (e.key === 'Enter') void commitRename();
              if (e.key === 'Escape') {
                editing = null;
                onRenameDone();
              }
            }}
            onblur={() => void commitRename()}
          />
        {:else}
          <span class="tab-title">{note?.title || '未命名花笺'}</span>
        {/if}
        <button
          class="icon-btn tab-close"
          type="button"
          title="关闭"
          aria-label="关闭标签"
          onclick={(e) => {
            e.stopPropagation();
            closeCurrentTab(t);
          }}
        >
          <Icon name="close" size={13} />
        </button>
      </div>
    {/each}
    {#if $activeTab}
      <button
        class="icon-btn new-tab"
        type="button"
        title="新建花笺"
        aria-label="新建花笺"
        onclick={() => void newNote()}
      >
        <Icon name="plus" size={15} />
      </button>
    {/if}
  </div>

  {#if colorFor}
    <button
      type="button"
      class="pop-mask"
      aria-label="关闭调色盘"
      onclick={() => (colorFor = null)}
    ></button>
    <div class="pop-anchor" style="left:{anchorX}px">
      <ColorPicker onPick={pickColor} onClose={() => (colorFor = null)} />
    </div>
  {/if}
</div>

<style>
  .tabbar {
    position: relative;
    display: flex;
    align-items: center;
    height: 100%;
    min-width: 0;
    flex: 1;
  }
  .tabs {
    display: flex;
    align-items: center;
    gap: 2px;
    overflow-x: auto;
    flex: 1;
    min-width: 0;
    padding: 0 8px;
    scrollbar-width: none;
  }
  .tabs::-webkit-scrollbar {
    height: 0;
  }
  .tab {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 30px;
    padding: 0 4px 0 8px;
    border-radius: var(--r-sm);
    color: var(--ink-2);
    cursor: pointer;
    max-width: 210px;
    white-space: nowrap;
    user-select: none;
    flex: none;
    transition: background var(--dur) var(--ease), color var(--dur) var(--ease);
  }
  .tab:hover {
    background: var(--hover);
    color: var(--ink);
  }
  /* 选中的标签是顶栏上唯一「浮起来」的一片纸 */
  .tab.active {
    background: var(--paper);
    color: var(--ink);
    font-weight: 600;
    box-shadow: var(--shadow-1), inset 0 0 0 1px var(--line);
  }
  /* 圆点是「改颜色」的入口：单独包一层按钮，点击不会触发切换标签 */
  .dot-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex: none;
    width: 16px;
    height: 16px;
    border-radius: 50%;
  }
  .dot-btn:hover .tabs-dot {
    transform: scale(1.3);
  }
  .tabs-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    box-shadow: inset 0 0 0 1px rgba(0, 0, 0, 0.14);
    transition: transform var(--dur) var(--ease);
  }
  .tab-title {
    overflow: hidden;
    text-overflow: ellipsis;
    font-size: 13px;
  }
  .tab-title-input {
    border: 1px solid var(--accent);
    border-radius: var(--r-xs);
    background: var(--paper);
    color: var(--ink);
    outline: none;
    padding: 1px 6px;
    font-size: 13px;
    width: 136px;
  }
  .tab-close {
    width: 20px;
    height: 20px;
    opacity: 0;
    transition: opacity var(--dur) var(--ease), background var(--dur) var(--ease);
  }
  .tab:hover .tab-close,
  .tab.active .tab-close,
  .tab-close:focus-visible {
    opacity: 1;
  }
  .new-tab {
    flex: none;
    margin-left: 2px;
  }
  .pop-mask {
    position: fixed;
    inset: 0;
    z-index: 49;
    cursor: default;
  }
  .pop-anchor {
    position: absolute;
    top: calc(100% + 6px);
    z-index: 50;
  }
</style>
