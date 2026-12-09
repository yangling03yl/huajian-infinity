<script lang="ts">
  import { computeDiff, diffStats } from '../lib/diff';
  import { renderSafeMarkdown } from '../lib/sanitize';
  import type { SnapshotMeta } from '../lib/types';

  interface Props {
    meta: SnapshotMeta;
    /** 快照内容（基准） */
    snapshotMd: string;
    /** 当前正文（实时变化） */
    currentMd: string;
    /** 是否为“复制快照”会话（显示合并/放弃） */
    canMerge: boolean;
    onMerge: () => void;
    onDiscard: () => void;
    onClose: () => void;
  }
  let { meta, snapshotMd, currentMd, canMerge, onMerge, onDiscard, onClose }: Props = $props();

  let mode = $state<'diff' | 'preview'>('diff');

  const lines = $derived(computeDiff(snapshotMd, currentMd));
  const stats = $derived(diffStats(lines));
  // 快照内容来自 .hxl 文件（可能由他人分享），必须走安全渲染器：
  // 直接 {@html marked.parse(...)} 会让 <img onerror=…> 在应用内执行
  const previewHtml = $derived(renderSafeMarkdown(snapshotMd));

  function fmtTime(iso: string): string {
    const d = new Date(iso);
    if (Number.isNaN(d.getTime())) return iso;
    const pad = (n: number) => String(n).padStart(2, '0');
    return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
  }
</script>

<section class="diff-pane">
  <header class="diff-head">
    <div class="meta">
      <span class="ver">v{meta.version}</span>
      <span class="label" title={meta.label}>{meta.label}</span>
      <span class="time">{fmtTime(meta.created_at)}</span>
    </div>
    <div class="seg" role="group" aria-label="对比视图">
      <button
        class="seg-btn"
        class:on={mode === 'diff'}
        type="button"
        aria-pressed={mode === 'diff'}
        onclick={() => (mode = 'diff')}
      >
        差异
      </button>
      <button
        class="seg-btn"
        class:on={mode === 'preview'}
        type="button"
        aria-pressed={mode === 'preview'}
        onclick={() => (mode = 'preview')}
      >
        快照预览
      </button>
    </div>
  </header>

  <div class="stats">
    {#if stats.added || stats.removed}
      <span class="add">+{stats.added} 行</span>
      <span class="del">−{stats.removed} 行</span>
      <span class="hint">相对当前正文</span>
    {:else}
      <span class="hint">与当前正文完全一致</span>
    {/if}
  </div>

  {#if mode === 'diff'}
    <div class="diff-body">
      {#each lines as line, i (i)}
        {#if line.type === 'add'}
          <div class="diff-line add"><span class="sign">+</span>{line.text}</div>
        {:else if line.type === 'del'}
          <div class="diff-line del"><span class="sign">−</span>{line.text}</div>
        {:else}
          <div class="diff-line ctx">{line.text}</div>
        {/if}
      {:else}
        <div class="empty">（空快照）</div>
      {/each}
    </div>
  {:else}
    <div class="preview-body">
      {@html previewHtml}
    </div>
  {/if}

  <footer class="diff-foot">
    {#if canMerge}
      <button class="btn primary" type="button" title="左侧当前内容即为合并后的正文" onclick={onMerge}>
        合并（保留左侧修改）
      </button>
      <button class="btn" type="button" title="放弃左侧修改，恢复为快照 v{meta.version} 的内容" onclick={onDiscard}>
        放弃修改
      </button>
    {:else}
      <button class="btn" type="button" title="关闭对比" onclick={onClose}>关闭对比</button>
    {/if}
  </footer>
</section>

<style>
  .diff-pane {
    flex: none;
    width: 44%;
    min-width: 320px;
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--chrome);
    border-left: 1px solid var(--line);
  }
  .diff-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    min-height: 42px;
    padding: 6px 12px;
    border-bottom: 1px solid var(--line);
    flex: none;
  }
  .meta {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    overflow: hidden;
  }
  .ver {
    flex: none;
    padding: 1px 7px;
    border-radius: var(--r-pill);
    background: var(--accent-soft);
    color: var(--accent);
    font-size: 11px;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  .label {
    font-size: 12.5px;
    color: var(--ink);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .time {
    flex: none;
    font-size: 11px;
    color: var(--ink-3);
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
  /* 分段控件：两档视图切换，选中那档浮成一片小纸 */
  .seg {
    display: flex;
    gap: 2px;
    padding: 2px;
    border-radius: var(--r-sm);
    background: var(--hover);
    flex: none;
  }
  .seg-btn {
    padding: 3px 10px;
    border-radius: var(--r-xs);
    font-size: 12px;
    color: var(--ink-3);
    transition: background var(--dur) var(--ease), color var(--dur) var(--ease);
  }
  .seg-btn:hover {
    color: var(--ink);
  }
  .seg-btn.on {
    background: var(--paper);
    color: var(--ink);
    box-shadow: var(--shadow-1);
  }
  .stats {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 12px;
    font-size: 12px;
    color: var(--ink-3);
    border-bottom: 1px solid var(--line);
    flex: none;
  }
  .stats .add {
    color: var(--ok);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .stats .del {
    color: var(--danger);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .diff-body {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: 8px 0 16px;
    font-family: var(--font-mono);
    font-size: 12.5px;
    line-height: 1.75;
    background: var(--paper);
    user-select: text;
  }
  .diff-line {
    display: flex;
    gap: 8px;
    padding: 0 12px;
    /* 空行没有行盒，不给最小高度会被压成 0px，段落间距在差异里就看不见了 */
    min-height: 1.75em;
    white-space: pre-wrap;
    word-break: break-all;
  }
  .diff-line .sign {
    flex: none;
    width: 14px;
    text-align: center;
    user-select: none;
    color: var(--ink-3);
  }
  .diff-line.add {
    background: color-mix(in srgb, var(--ok) 13%, transparent);
    color: var(--ink);
  }
  .diff-line.add .sign {
    color: var(--ok);
    font-weight: 700;
  }
  .diff-line.del {
    background: color-mix(in srgb, var(--danger) 12%, transparent);
    color: var(--ink);
  }
  .diff-line.del .sign {
    color: var(--danger);
    font-weight: 700;
  }
  .diff-line.ctx {
    color: var(--ink-3);
  }
  .empty {
    padding: 24px;
    color: var(--ink-3);
    text-align: center;
  }
  /* 快照预览：与正文同一种纸、同一种衬线，读起来就是「那一版的正文」 */
  .preview-body {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: 18px 20px 24px;
    background: var(--paper);
    color: var(--ink);
    font-family: var(--font-editor);
    font-size: 14.5px;
    line-height: 1.8;
    user-select: text;
  }
  .preview-body :global(h1),
  .preview-body :global(h2),
  .preview-body :global(h3) {
    margin: 0.8em 0 0.4em;
    line-height: 1.4;
  }
  .preview-body :global(h1) {
    font-size: 1.5em;
    padding-bottom: 0.3em;
    border-bottom: 1px solid var(--line);
  }
  .preview-body :global(h2) {
    font-size: 1.28em;
  }
  .preview-body :global(p) {
    margin: 0.45em 0;
  }
  .preview-body :global(a) {
    color: var(--accent);
  }
  .preview-body :global(pre) {
    background: var(--chrome);
    border: 1px solid var(--line);
    border-radius: var(--r-md);
    padding: 12px 14px;
    overflow: auto;
  }
  .preview-body :global(code) {
    font-family: var(--font-mono);
    font-size: 0.88em;
  }
  .preview-body :global(blockquote) {
    border-left: 2px solid var(--accent-line);
    margin: 0.6em 0;
    padding-left: 12px;
    color: var(--ink-2);
  }
  .preview-body :global(table) {
    border-collapse: collapse;
    margin: 0.8em 0;
  }
  .preview-body :global(th),
  .preview-body :global(td) {
    border: 1px solid var(--line);
    padding: 5px 10px;
  }
  .preview-body :global(th) {
    background: var(--chrome);
  }
  .diff-foot {
    display: flex;
    gap: 8px;
    padding: 8px 12px;
    border-top: 1px solid var(--line);
    flex: none;
  }
</style>
