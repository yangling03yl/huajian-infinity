<script lang="ts">
  import { editorSel } from '../lib/stores';
  import { FONT_SIZES, DEFAULT_FONT_SIZE } from '../lib/font-size';
  import type { EditorInstance } from '../lib/editor';
  import Icon from './Icon.svelte';

  interface Props {
    editor: EditorInstance | null;
    /** 是否可退回（存在更早的修改记录） */
    canBack: boolean;
    /** 是否可前进（退回后可撤回退回） */
    canForward: boolean;
    /** 退回/前进移动进行中（按钮置灰防连点） */
    historyBusy: boolean;
    snapshotsOpen: boolean;
    onCreateSnapshot: () => void;
    onToggleSnapshots: () => void;
    onExport: (kind: 'md' | 'pdf') => void;
    onHistoryBack: () => void;
    onHistoryForward: () => void;
  }
  let {
    editor,
    canBack,
    canForward,
    historyBusy,
    snapshotsOpen,
    onCreateSnapshot,
    onToggleSnapshots,
    onExport,
    onHistoryBack,
    onHistoryForward,
  }: Props = $props();

  // 直接读 store（runes 模式下的自动订阅），不再手写 subscribe/unsubscribe
  const sel = $derived($editorSel);
  let showCustom = $state(false);
  let customSize = $state('');
  let exportOpen = $state(false);

  /** 标题字号由级别决定，光标在标题内时不允许调字号 */
  const headingLocked = $derived(sel.heading !== 0);
  const isCustom = $derived(
    sel.fontSize != null && !(FONT_SIZES as readonly number[]).includes(sel.fontSize),
  );
  /** 下拉当前值：未设置字号时选中「默认」，自定义字号时选中自定义项 */
  const sizeValue = $derived(
    sel.fontSize == null ? '__default__' : isCustom ? '__custom__' : String(sel.fontSize),
  );

  function onHeadingChange(e: Event): void {
    editor?.setHeading(Number((e.target as HTMLSelectElement).value));
  }

  function onSizeChange(e: Event): void {
    const v = (e.target as HTMLSelectElement).value;
    if (v === '__custom__' || v === '__custom_edit__') {
      showCustom = true;
      return;
    }
    showCustom = false;
    if (v === '__default__') {
      editor?.setFontSize(null);
      return;
    }
    editor?.setFontSize(Number(v));
  }

  function applyCustom(): void {
    const n = Math.round(Number(customSize));
    if (Number.isFinite(n) && n >= 8 && n <= 96) {
      editor?.setFontSize(n);
      showCustom = false;
    }
  }

  function pickExport(kind: 'md' | 'pdf'): void {
    exportOpen = false;
    onExport(kind);
  }
</script>

<!--
  工具条横贯整个编辑区（顶栏之下、纸面之上），底色同顶栏；左右内缩与正文一致，
  所以控件仍与正文左缘对齐。
  图标按钮统一 28×28，说明由 title 悬停提示 + aria-label 承担；
  允许折行：系统/界面整体放大时视口变窄，宁可折成两行也不能把右侧按钮挤出可视区。
-->
<div class="toolbar">
  <div class="group" role="group" aria-label="修改历史">
    <button
      class="icon-btn"
      type="button"
      aria-label="退回"
      title="退回：回到上一次修改后的内容（最近十次修改，仅本会话内）"
      disabled={!editor || !canBack || historyBusy}
      onclick={onHistoryBack}
    >
      <Icon name="undo" size={16} />
    </button>
    <button
      class="icon-btn"
      type="button"
      aria-label="前进"
      title="前进：撤回退回"
      disabled={!editor || !canForward || historyBusy}
      onclick={onHistoryForward}
    >
      <Icon name="redo" size={16} />
    </button>
  </div>

  <span class="sep" aria-hidden="true"></span>

  <label class="group" title="标题样式（Ctrl+1~6 标题，Ctrl+0 正文）">
    <span class="label">标题</span>
    <!-- value 必须是字符串：选项的 value 是静态字符串，Svelte 用严格相等匹配，
         传数字会让下拉永远选不中任何一项（显示为空白） -->
    <select class="field" disabled={!editor} value={String(sel.heading)} onchange={onHeadingChange}>
      <option value="0">正文 (Ctrl+0)</option>
      <option value="1">标题一 (Ctrl+1)</option>
      <option value="2">标题二 (Ctrl+2)</option>
      <option value="3">标题三 (Ctrl+3)</option>
      <option value="4">标题四 (Ctrl+4)</option>
      <option value="5">标题五 (Ctrl+5)</option>
      <option value="6">标题六 (Ctrl+6)</option>
    </select>
  </label>

  <label
    class="group"
    title={headingLocked
      ? '标题字号由级别决定，只有正文段落可以调字号'
      : '段落字号（整段生效）：默认＝不写字号，由应用统一样式决定；固定＝把 px 写进文档。Ctrl+Alt+1~6 快捷设置，Ctrl+Alt+0 恢复默认'}
  >
    <span class="label">字号</span>
    <select
      class="field"
      disabled={!editor || headingLocked}
      value={sizeValue}
      onchange={onSizeChange}
      aria-label="段落字号"
    >
      {#if isCustom}
        <option value="__custom__">{sel.fontSize}px（自定义）</option>
        <option value="__custom_edit__">自定义…</option>
      {/if}
      <option value="__default__">默认（16px）</option>
      {#each FONT_SIZES as s (s)}
        <option value={String(s)}>{s}px{s === DEFAULT_FONT_SIZE ? '（固定）' : ''}</option>
      {/each}
      {#if !isCustom}
        <option value="__custom__">自定义…</option>
      {/if}
    </select>
  </label>

  {#if showCustom}
    <span class="custom">
      <input
        class="field"
        type="number"
        min="8"
        max="96"
        placeholder="px"
        bind:value={customSize}
        onkeydown={(e) => {
          if (e.key === 'Enter') applyCustom();
        }}
      />
      <button class="btn" type="button" onclick={applyCustom}>确定</button>
    </span>
  {/if}

  <div class="actions" role="group" aria-label="快照与导出">
    <button
      class="icon-btn"
      type="button"
      aria-label="复制快照"
      title="复制快照：保存当前正文为快照并进入对比"
      disabled={!editor}
      onclick={onCreateSnapshot}
    >
      <Icon name="snapshot" size={16} />
    </button>
    <button
      class="icon-btn"
      class:on={snapshotsOpen}
      type="button"
      aria-label="快照记录"
      aria-pressed={snapshotsOpen}
      title="快照记录：查看/恢复不同版本"
      disabled={!editor}
      onclick={onToggleSnapshots}
    >
      <Icon name="history" size={16} />
    </button>
    <div class="export-wrap">
      <button
        class="icon-btn"
        class:on={exportOpen}
        type="button"
        aria-label="导出"
        aria-haspopup="menu"
        aria-expanded={exportOpen}
        title="导出（仅正文）"
        disabled={!editor}
        onclick={() => (exportOpen = !exportOpen)}
      >
        <Icon name="download" size={16} />
      </button>
      {#if exportOpen}
        <button
          type="button"
          class="pop-mask"
          aria-label="关闭导出菜单"
          onclick={() => (exportOpen = false)}
        ></button>
        <div class="export-menu" role="menu">
          <button type="button" role="menuitem" onclick={() => pickExport('md')}>
            导出 Markdown (.md)
          </button>
          <button type="button" role="menuitem" onclick={() => pickExport('pdf')}>
            导出 PDF (.pdf)
          </button>
        </div>
      {/if}
    </div>
  </div>
</div>

<style>
  .toolbar {
    flex: none;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 10px;
    min-height: 42px;
    padding: 6px var(--editor-inset, 20px);
    background: var(--chrome);
    border-bottom: 1px solid var(--line);
    user-select: none;
  }
  .group {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .label {
    font-size: 12px;
    color: var(--ink-3);
    white-space: nowrap;
  }
  .sep {
    width: 1px;
    height: 18px;
    background: var(--line);
    margin: 0 2px;
  }
  .custom {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .custom input {
    width: 76px;
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 2px;
    margin-left: auto;
  }
  .export-wrap {
    position: relative;
  }
  .pop-mask {
    position: fixed;
    inset: 0;
    z-index: 59;
    cursor: default;
  }
  .export-menu {
    position: absolute;
    top: calc(100% + 6px);
    right: 0;
    z-index: 60;
    display: flex;
    flex-direction: column;
    min-width: 196px;
    padding: 5px;
    background: var(--paper);
    border: 1px solid var(--line);
    border-radius: var(--r-md);
    box-shadow: var(--shadow-3);
    animation: pop-in 140ms var(--ease);
  }
  .export-menu button {
    font-size: 13px;
    text-align: left;
    padding: 7px 10px;
    border-radius: var(--r-xs);
    color: var(--ink);
    white-space: nowrap;
  }
  .export-menu button:hover {
    background: var(--hover);
    color: var(--accent);
  }
  @keyframes pop-in {
    from {
      opacity: 0;
      transform: translateY(-4px);
    }
  }
</style>
