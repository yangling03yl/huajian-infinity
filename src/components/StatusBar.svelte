<script lang="ts">
  import { onMount } from 'svelte';
  import { getVersion } from '@tauri-apps/api/app';
  import { activeTab, boxes, saveState, statusMsg, statusHint, wordCount, wordCountRule } from '../lib/stores';

  /**
   * 直接读 `$boxes` 而不是 `boxById()`：后者内部是 `get(boxes)`，不参与依赖收集，
   * 改名/新建/删除花笺后状态栏会一直显示旧数据。
   */
  const activeBox = $derived(
    $activeTab ? ($boxes.find((b) => b.info.id === $activeTab!.boxId) ?? null) : null,
  );
  const activeNote = $derived(
    $activeTab ? (activeBox?.notes.find((n) => n.id === $activeTab!.noteId) ?? null) : null,
  );
  const noteCount = $derived(activeBox?.info.note_count ?? 0);
  const saveText = $derived(
    $saveState === 'saving'
      ? '保存中…'
      : $saveState === 'saved'
        ? '已保存'
        : $saveState === 'error'
          ? '保存失败'
          : '',
  );
  const countTip = $derived(
    $wordCountRule === 'word2'
      ? '汉字与标点各计 1，字母数字每 2 个计 1，不含空格换行'
      : '汉字、字母、数字、标点各计 1，不含空格换行',
  );

  let ver = $state('');

  onMount(() => {
    void getVersion()
      .then((v) => (ver = `V${v}`))
      .catch(() => {
        // 取不到版本号时保持空白，不影响其它信息
      });
  });
</script>

<footer class="statusbar">
  <span class="left" title={activeBox?.info.path}>
    {#if activeBox}
      <span class="dot" style="background:{activeNote?.color ?? '#888'}"></span>
      <span class="name">{activeBox.info.name}</span>
      <span class="dim">· {noteCount} 篇花笺</span>
    {:else if $boxes.length > 0}
      <span class="dim">已打开 {$boxes.length} 个花匣</span>
    {:else}
      <span class="dim">未打开花匣</span>
    {/if}
  </span>

  <span class="mid">
    {#if $statusHint}
      <span class="hint" title={$statusHint}>{$statusHint}</span>
    {/if}
  </span>

  <span class="right">
    {#if $statusMsg}
      <span class="msg" title={$statusMsg}>{$statusMsg}</span>
    {/if}
    {#if $activeTab}
      {#if $wordCount !== null}
        <span class="count" title={countTip}>{$wordCount} 字</span>
      {:else}
        <span class="count" title="正在载入花笺…">- 字</span>
      {/if}
    {:else}
      <span class="count" title="未打开花笺">- 字</span>
    {/if}
    {#if saveText}
      <span class="save-text {$saveState}"><i class="save-dot"></i>{saveText}</span>
    {/if}
    <span class="dim ver">花笺infinity {ver}</span>
  </span>
</footer>

<style>
  .statusbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    height: 28px;
    padding: 0 14px;
    font-size: 12px;
    background: var(--chrome);
    border-top: 1px solid var(--line);
    flex: none;
    user-select: none;
    color: var(--ink-2);
  }
  .left {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    flex: none;
  }
  .dim {
    color: var(--ink-3);
  }
  /* 中段：通用状态提示（进度类），无内容时不显示任何东西 */
  .mid {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    overflow: hidden;
  }
  .hint {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--ink-3);
  }
  .msg {
    max-width: 320px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--accent);
  }
  .right {
    display: flex;
    align-items: center;
    gap: 12px;
    flex: none;
  }
  .count {
    color: var(--ink-3);
    font-variant-numeric: tabular-nums;
  }
  .save-text {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    color: var(--ink-3);
  }
  .save-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: currentColor;
  }
  .save-text.saving {
    color: var(--accent);
  }
  .save-text.saved {
    color: var(--ok);
  }
  .save-text.error {
    color: var(--danger);
  }
  .ver {
    font-variant-numeric: tabular-nums;
  }
</style>
