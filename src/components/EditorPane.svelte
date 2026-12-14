<script lang="ts">
  import { onMount } from 'svelte';
  import { get } from 'svelte/store';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { save as saveDialog } from '@tauri-apps/plugin-dialog';
  import { activeTab, saveState, boxById, showHint, wordCount, editorSel, tabs } from '../lib/stores';
  import {
    initHistory,
    recordModification,
    replaceCurrent,
    historyPeek,
    historySeek,
    publishHistoryState,
    noteHistoryState,
  } from '../lib/note-history';
  import { api, errMsg } from '../lib/api';
  import { createEditor, type EditorInstance } from '../lib/editor';
  import { buildPdf, bytesToBase64, strToBase64, safeFileName } from '../lib/export';
  import { registerDiscard, registerFlush } from '../lib/session';
  import type { SnapshotMeta } from '../lib/types';
  import Toolbar from './Toolbar.svelte';
  import DiffPane from './DiffPane.svelte';
  import SnapshotPanel from './SnapshotPanel.svelte';

  interface SplitSession {
    meta: SnapshotMeta;
    snapshotMd: string;
    /** 复制快照会话可合并/放弃；查看历史差异时只读对比 */
    canMerge: boolean;
  }

  let container = $state<HTMLDivElement>();
  let editor = $state<EditorInstance | null>(null);
  let activeKey = '';
  /** 当前编辑器所属的标签（与 activeKey 同生共死）：落盘失败时用它把 activeTab 恢复回去 */
  let loadedTab: { boxId: string; noteId: string } | null = null;
  /** 当前已持久化的 md（以 activeKey 为键，切换标签时仍可正确 flush） */
  let savedMdRef = '';
  let loading = $state(false);
  /** 载入失败的花笺与错误文案：渲染错误面板，让用户可以重试而不是只能重启 */
  let loadError = $state<{ tab: { boxId: string; noteId: string }; message: string } | null>(null);
  let split = $state<SplitSession | null>(null);
  let showSnapshots = $state(false);
  /** 编辑器当前内容（节流更新），用于实时差异 */
  let liveMd = $state('');
  let liveTimer: ReturnType<typeof setTimeout> | null = null;
  let historyMoving = $state(false);
  /**
   * 标签切换序列号。
   *
   * `handleTabChange` 是一条有 4 个 await 点的长异步链（flush → destroy → readNote →
   * createEditor），而 activeTab 的订阅不等待它。快速连点两个标签时，两次调用会交错，
   * 出现「activeKey 指向 B、editor 却是 C 的实例」——之后任意一次 flush 都会把 C 的
   * 正文写进 B。每个 await 之后用序列号判定自己是否已过期，过期就直接退出。
   */
  let tabSeq = 0;

  /**
   * 标签切换串行链。
   *
   * `handleTabChange` 有 4 个 await 点，而 activeTab 的订阅不等待它。「A→B→A」这种
   * 连点会让第二次调用撞上 `key === activeKey` 提前返回（那时 activeKey 还是 A），
   * 于是第一次调用照常跑完：activeKey 落到 B，activeTab 却已经是 A。
   * 后果是自动保存写错花笺、`restoreSnapshot` 把 A 的快照内容写进 B 的正文。
   *
   * 这里把切换排成串行，并在入口按「最新请求的 key」判过期：被取代的调用直接放弃，
   * 连一次 readNote + createEditor 都不跑。
   */
  let tabChain: Promise<void> = Promise.resolve();
  let pendingKey = '';

  function queueTabChange(tab: { boxId: string; noteId: string } | null): void {
    const key = tab ? `${tab.boxId}/${tab.noteId}` : '';
    pendingKey = key;
    // catch 必须挂上：链上任意一环抛错会让后续所有 .then 被跳过，标签切换从此永久失效
    tabChain = tabChain
      .then(() => (key === pendingKey ? handleTabChange(tab) : undefined))
      .catch((e: unknown) => {
        alert(`切换花笺失败: ${errMsg(e)}`);
      });
  }

  /**
   * 写入序号与串行队列。
   *
   * 自动保存（1.2s 去抖）与切换标签/关窗时的 flush 会并发触发写盘；此前没有排序，
   * 两次 IPC 的完成顺序不保证，先发起的旧内容可能后落盘，把新内容覆盖掉。
   * 现在所有写入串行执行（盘上的最后一次一定是最新排队的），且只有**最新序号**
   * 才允许更新保存基线与状态栏，旧写入不会把「已保存」倒拨回去。
   */
  let writeSeq = 0;
  let writeChain: Promise<void> = Promise.resolve();

  /** 只负责写盘与基线更新，返回是否写成功 */
  async function write(key: string, md: string): Promise<boolean> {
    const [boxId, noteId] = key.split('/');
    if (!boxId || !noteId) return false;

    const seq = ++writeSeq;
    saveState.set('saving');
    let ok = true;

    writeChain = writeChain.then(async () => {
      try {
        await api.writeNote(boxId, noteId, md);
        if (seq === writeSeq) {
          if (activeKey === key) savedMdRef = md;
          saveState.set('saved');
        }
      } catch (e) {
        ok = false;
        // 只有最新一次写入失败才报错，避免旧请求的失败覆盖掉已成功的新状态
        if (seq === writeSeq) {
          saveState.set('error');
          showHint(`保存失败：${errMsg(e)}`);
        }
      }
    });

    await writeChain;
    // 只有最新一次写入才算「这次保存成功」：旧写入不该再产生修改历史记录
    return ok && seq === writeSeq;
  }

  /** 保存一次内容并计入修改历史（内容与已保存的一致时什么都不做），返回是否落盘成功 */
  async function saveContent(key: string, md: string): Promise<boolean> {
    if (md === savedMdRef) return true;
    if (!(await write(key, md))) return false;
    // 写盘成功后才记入历史：写失败却留下记录会造出"从没落过盘"的幽灵版本
    recordModification(key, md);
    if (activeKey === key) publishHistoryState(key);
    return true;
  }

  /** 把编辑器当前内容写回后端；上下文由参数显式给出，不读全局。返回是否落盘成功 */
  async function flush(key: string, ed: EditorInstance | null): Promise<boolean> {
    if (!ed || !key) return true;
    // 丢弃排队中的去抖保存：它携带的是更早的内容，若在 flush 之后入队会覆盖新内容
    ed.cancelPendingSave();
    return saveContent(key, ed.getMarkdown());
  }

  /**
   * 用户已明确选择放弃尚未落盘的修改（保存失败后仍然关闭花匣 / 删除花笺）。
   *
   * 把当前内容记成保存基线但不写盘：之后切走标签的那次 flush 就不会再写一只已经关闭的
   * 花匣 / 一篇已经删掉的花笺，也不会因为那次注定失败的写盘而卡住切换。
   * 只作用于属于该花匣（noteId 非空时再限定到那一篇）的编辑上下文。
   */
  function discardUnsaved(boxId: string, noteId: string | null): void {
    const ed = editor;
    const key = activeKey;
    if (!ed || !key) return;
    const [edBox, edNote] = key.split('/');
    if (edBox !== boxId) return;
    if (noteId !== null && edNote !== noteId) return;
    ed.cancelPendingSave();
    savedMdRef = ed.getMarkdown();
    // 这个上下文已被放弃：状态栏不该继续挂着上一次失败留下的「保存失败」
    saveState.set('idle');
  }

  /** 编辑器内容即时回调（节流 200ms），驱动右侧实时差异 */
  function onLive(md: string): void {
    if (liveTimer) clearTimeout(liveTimer);
    liveTimer = setTimeout(() => {
      liveMd = md;
    }, 200);
  }

  function exitSplit(): void {
    split = null;
    showSnapshots = false;
    if (liveTimer) clearTimeout(liveTimer);
  }

  async function handleTabChange(tab: { boxId: string; noteId: string } | null): Promise<void> {
    const key = tab ? `${tab.boxId}/${tab.noteId}` : '';
    if (key === activeKey) return;
    const seq = ++tabSeq;
    loadError = null;

    // 1) 先在旧上下文里落盘
    const oldEditor = editor;
    const oldKey = activeKey;
    const oldTab = loadedTab;
    const saved = await flush(oldKey, oldEditor);
    if (seq !== tabSeq) return;
    if (!saved) {
      // 落盘失败必须放弃切换：旧编辑器一旦 destroy()，里面未落盘的输入就彻底没了。
      // 此时 activeKey 仍是旧 key，把 activeTab 恢复成原标签会因 key === activeKey
      // 提前返回，不会重复触发切换；旧编辑器原样保留，用户仍可继续写或导出。
      if (oldTab) {
        // 关闭标签时落盘失败：标签栏里已经没有它了，纸面却还留着内容，必须放回去，
        // 否则会出现「纸面有内容、标签栏没有这个标签」的界面不一致
        if (!get(tabs).some((t) => t.boxId === oldTab.boxId && t.noteId === oldTab.noteId)) {
          tabs.update((list) => [...list, oldTab]);
        }
        activeTab.set(oldTab);
      }
      showHint('保存失败，未切换花笺；未保存的内容仍留在纸面上');
      return;
    }

    // 2) 让旧上下文立即失效（顺序很重要：先清 activeKey，旧编辑器的去抖回调才会放弃）
    editor = null;
    activeKey = '';
    loadedTab = null;
    wordCount.set(null);
    editorSel.set({ heading: 0, fontSize: null });
    publishHistoryState('');
    if (oldEditor) {
      try {
        await oldEditor.destroy();
      } catch {
        // 编辑器已销毁：忽略
      }
    }
    if (seq !== tabSeq) return;

    container?.replaceChildren();
    exitSplit();
    liveMd = '';
    if (!tab) return;

    // 3) 载入新花笺
    const target = tab;
    loading = true;
    try {
      const md = await api.readNote(target.boxId, target.noteId);
      if (seq !== tabSeq) return;
      if (!container) return;
      const myKey = key;
      const ed = await createEditor(
        container,
        md,
        async (newMd) => {
          // 去抖触发的自动保存：写入目标由 myKey 固定，绝不使用会变化的全局 activeKey
          if (activeKey !== myKey) return;
          await saveContent(myKey, newMd);
        },
        onLive,
      );
      // 创建期间又切走了：丢弃这个编辑器，绝不能挂到当前上下文上
      if (seq !== tabSeq) {
        await ed.destroy();
        return;
      }
      editor = ed;
      activeKey = key;
      loadedTab = target;
      liveMd = md;
      // 以「编辑器序列化后的结果」作为保存基线：磁盘原文与 Milkdown 的归一化输出
      // 可能不同（列表序号、标题风格等），拿原文当基线会导致"切一次标签就改一次盘"
      savedMdRef = ed.getMarkdown();
      initHistory(key, savedMdRef);
      publishHistoryState(key);
      saveState.set('saved');
    } catch (e) {
      if (seq === tabSeq) {
        publishHistoryState('');
        // 不用 alert：纸面永久空白、工具栏全禁用时用户只能重启，这里给出可重试的面板
        loadError = { tab: target, message: errMsg(e) };
      }
    } finally {
      if (seq === tabSeq) loading = false;
    }
  }

  /** 载入失败后重试：重新走一遍切换流程（此时 activeKey 为空，会正常进入载入分支） */
  function retryLoad(): void {
    const err = loadError;
    if (!err) return;
    queueTabChange(err.tab);
  }

  /** 复制当前正文为快照并进入二分屏对比 */
  async function createSnapshot(): Promise<void> {
    const tab = get(activeTab);
    const ed = editor;
    const key = activeKey;
    if (!tab || !ed || !key) return;
    try {
      // 落盘失败就不建快照：否则快照里存的是后端内存里的旧正文，用户以为存下了当前内容
      if (!(await flush(key, ed))) return;
      // IPC 期间可能已切换标签：绝不能把新花笺的正文当成这份快照的基准
      if (activeKey !== key || editor !== ed) return;
      const md = ed.getMarkdown();
      const meta = await api.createSnapshot(tab.boxId, tab.noteId, null);
      split = { meta, snapshotMd: md, canMerge: true };
      liveMd = md;
      // 对比与快照记录都是并排的一栏：三栏同时开着会把纸面挤到没法写字
      showSnapshots = false;
    } catch (e) {
      alert(`复制快照失败: ${errMsg(e)}`);
    }
  }

  /** 查看某个快照与当前正文的差异 */
  async function compareSnapshot(meta: SnapshotMeta): Promise<void> {
    const tab = get(activeTab);
    const ed = editor;
    const key = activeKey;
    if (!tab || !ed || !key) return;
    try {
      const md = await api.readSnapshot(tab.boxId, tab.noteId, meta.id);
      if (activeKey !== key || editor !== ed) return;
      split = { meta, snapshotMd: md, canMerge: false };
      liveMd = ed.getMarkdown();
      showSnapshots = false;
    } catch (e) {
      alert(`读取快照失败: ${errMsg(e)}`);
    }
  }

  /** 恢复快照版本为正文 */
  async function restoreSnapshot(meta: SnapshotMeta): Promise<void> {
    const tab = get(activeTab);
    const ed = editor;
    if (!tab || !ed || historyMoving) return;
    const key = activeKey;
    try {
      // 先落盘：否则 1.2s 去抖里排队的那次自动保存会在恢复之后触发，
      // 把刚恢复的正文又覆盖回去
      // 落盘失败就不能恢复：快照内容会覆盖掉尚未落盘的输入
      if (!(await flush(key, ed))) return;
      if (activeKey !== key || editor !== ed) return;
      const body = await api.applySnapshot(tab.boxId, tab.noteId, meta.id);
      // IPC 期间可能已切换标签，防止把旧笔记的快照内容写进新笔记
      if (activeKey !== key || editor !== ed) return;
      ed.setMarkdown(body);
      const normalized = ed.getMarkdown();
      liveMd = normalized;
      if (!(await write(key, normalized))) return;
      // 快照恢复也是一次内容修改，同样记入退回/前进历史
      recordModification(key, normalized);
      publishHistoryState(key);
      split = null;
      saveState.set('saved');
    } catch (e) {
      alert(errMsg(e));
    }
  }

  /** 合并：保留左侧修改为正文，快照继续保存在历史中 */
  async function mergeSplit(): Promise<void> {
    if (!split || !editor) return;
    split = null;
    await flush(activeKey, editor);
  }

  /** 放弃左侧修改，恢复为快照内容 */
  async function discardSplit(): Promise<void> {
    if (!split || !editor) return;
    const snap = split;
    split = null;
    editor.setMarkdown(snap.snapshotMd);
    liveMd = snap.snapshotMd;
    await flush(activeKey, editor);
  }

  /**
   * 修改历史移动：dir='back' 退回到上一次修改后的内容；dir='forward' 撤回退回。
   * 两者只是同一条历史链上的双向移动（不产生新记录）。移动前先 flush，
   * 把尚未保存的输入落定并记入历史，保证它仍可从反方向找回。
   */
  async function historyGo(dir: 'back' | 'forward'): Promise<void> {
    const key = activeKey;
    const ed = editor;
    if (!ed || !key || historyMoving) return;
    historyMoving = true;
    try {
      // 落盘失败就不移动：尚未保存的输入还没记入历史，退回会把它们丢掉
      if (!(await flush(key, ed))) return;
      if (activeKey !== key || editor !== ed) return;
      const target = historyPeek(key, dir);
      if (target === null) return;
      ed.setMarkdown(target);
      const normalized = ed.getMarkdown();
      liveMd = normalized;
      // 正文已经换成 target，指针必须立刻跟着移动（不等写盘结果）：
      // 方向移动不产生新记录，只把当前位置的记录同步成"实际落盘的文本"，
      // 否则下次重开该花笺会因归一化差异而整条历史被重建。
      historySeek(key, dir);
      replaceCurrent(key, normalized);
      publishHistoryState(key);
      await write(key, normalized);
    } finally {
      historyMoving = false;
    }
  }

  function toggleSnapshots(): void {
    showSnapshots = !showSnapshots;
  }

  /** 导出：仅正文，丢弃快照与目录 */
  async function exportNote(kind: 'md' | 'pdf'): Promise<void> {
    const tab = get(activeTab);
    const ed = editor;
    const key = activeKey;
    if (!tab || !ed || !key) return;
    try {
      await flush(key, ed);
      // IPC 期间可能已切换标签：导出的必须是刚才落盘的那一篇
      if (activeKey !== key || editor !== ed) return;
      const md = ed.getMarkdown();
      const box = boxById(tab.boxId);
      const title = box?.notes.find((n) => n.id === tab.noteId)?.title || '未命名花笺';
      const base = safeFileName(title);
      if (kind === 'md') {
        const path = await saveDialog({
          title: '导出 Markdown（仅正文）',
          defaultPath: `${base}.md`,
          filters: [{ name: 'Markdown', extensions: ['md'] }],
        });
        if (!path) return;
        await api.writeBytes(path, strToBase64(md));
        showHint(`已导出 Markdown：${path}`);
      } else {
        const path = await saveDialog({
          title: '导出 PDF（仅正文）',
          defaultPath: `${base}.pdf`,
          filters: [{ name: 'PDF', extensions: ['pdf'] }],
        });
        if (!path) return;
        // buildPdf 首行会 await 字体加载，提示能先绘制出来
        showHint('正在生成 PDF…');
        const bytes = await buildPdf(md, title);
        await api.writeBytes(path, bytesToBase64(bytes));
        showHint(`已导出 PDF：${path}`);
      }
    } catch (e) {
      alert(`导出失败: ${errMsg(e)}`);
    }
  }

  onMount(() => {
    const unsub = activeTab.subscribe((tab) => {
      queueTabChange(tab);
    });

    // 供「关闭花匣」调用：先落盘再关后端花匣
    const unregister = registerFlush(() => flush(activeKey, editor));
    // 供「保存失败后仍然关闭花匣 / 删除花笺」调用：用户已确认放弃未落盘的修改
    const unregisterDiscard = registerDiscard(discardUnsaved);

    // 关窗握手：Rust 侧拦截 CloseRequested 并发这个事件，等 ack 决定销毁还是保留窗口
    let unlisten: (() => void) | undefined;
    void getCurrentWindow()
      .listen('flush-request', () => {
        void (async () => {
          let ok = true;
          try {
            ok = await flush(activeKey, editor);
          } catch {
            ok = false;
          } finally {
            // 必须回 ack：Rust 侧靠它区分「已落盘可以销毁」与「失败要保留窗口」
            void api.flushAck(ok);
          }
        })();
      })
      .then((un) => {
        unlisten = un;
      })
      .catch(() => {
        // 事件监听挂不上时由 Rust 侧超时兜底，不影响关闭窗口
      });

    return () => {
      unsub();
      unregister();
      unregisterDiscard();
      unlisten?.();
      if (liveTimer) clearTimeout(liveTimer);
      void flush(activeKey, editor);
      void editor?.destroy();
    };
  });
</script>

<div class="editor-pane">
  <Toolbar
    {editor}
    canBack={$noteHistoryState.canBack}
    canForward={$noteHistoryState.canForward}
    historyBusy={historyMoving}
    snapshotsOpen={showSnapshots}
    onCreateSnapshot={() => void createSnapshot()}
    onToggleSnapshots={toggleSnapshots}
    onExport={(k) => void exportNote(k)}
    onHistoryBack={() => void historyGo('back')}
    onHistoryForward={() => void historyGo('forward')}
  />
  <div class="editor-body" class:has-side={!!split || (showSnapshots && !!$activeTab)}>
    <div class="paper-col">
      <div class="editor-main">
        <div class="sheet">
          <div bind:this={container} class="editor-container prose"></div>
        </div>
        {#if loading}
          <div class="loading-hint">载入中…</div>
        {/if}
        {#if loadError && $activeTab}
          <div class="load-error" role="alert">
            <p class="title">花笺载入失败</p>
            <p class="sub">{loadError.message}</p>
            <button class="btn" type="button" onclick={retryLoad}>重试</button>
          </div>
        {/if}
      </div>
    </div>
    <!-- 空状态挂在编辑区而非纸面列上：纸面列的宽度随正文宽度模式变（75% / 铺满），
         挂在它里面文字会跟着偏移；挂在这里则两种模式下都居中于整块编辑区 -->
    {#if !$activeTab}
      <div class="empty-state">
        <p class="title">还没有打开花笺</p>
        <p class="sub">从左侧花匣里选一篇，或点 ＋ 新建一篇开始写</p>
      </div>
    {/if}
    {#if split}
      <DiffPane
        meta={split.meta}
        snapshotMd={split.snapshotMd}
        currentMd={liveMd}
        canMerge={split.canMerge}
        onMerge={() => void mergeSplit()}
        onDiscard={() => void discardSplit()}
        onClose={() => (split = null)}
      />
    {/if}
    {#if showSnapshots && $activeTab}
      <SnapshotPanel
        boxId={$activeTab.boxId}
        noteId={$activeTab.noteId}
        onCreateSnapshot={createSnapshot}
        onCompare={(m) => void compareSnapshot(m)}
        onRestored={(m) => restoreSnapshot(m)}
        onClose={() => (showSnapshots = false)}
      />
    {/if}
  </div>
</div>

<style>
  .editor-pane {
    flex: 1;
    min-width: 0;
    height: 100%;
    display: flex;
    flex-direction: column;
  }
  .editor-body {
    position: relative;
    flex: 1;
    min-height: 0;
    display: flex;
    /* 纸面之外的桌面：正文栏只占左侧时，右边留白就是这块底色 */
    background: var(--canvas);
  }
  /* 纸面列：正文所在的那片纸；宽度由 App 的宽度模式变量驱动 */
  .paper-col {
    width: var(--paper-fill, 100%);
    min-width: 0;
    display: flex;
    flex-direction: column;
    background: var(--paper);
  }
  /* 旁边多出一栏（对比或快照记录）时让纸面吃满剩余宽度：再套一层 75% 会窄到没法写字 */
  .editor-body.has-side .paper-col {
    width: auto;
    flex: 1 1 0;
  }
  .editor-main {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow: auto;
  }
  .sheet {
    min-height: 100%;
    padding: 36px var(--editor-inset, 20px) 120px;
    user-select: text;
  }
  .loading-hint {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--ink-3);
    background: var(--paper);
    pointer-events: none;
  }
  /* 载入失败：纸面与工具栏都不可用，给出原因与「重试」出口，而不是只能重启 */
  .load-error {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    padding: 24px;
    background: var(--paper);
    color: var(--ink-2);
    text-align: center;
  }
  .load-error .title {
    margin: 0;
    font-size: 15px;
    font-weight: 600;
    color: var(--ink);
  }
  .load-error .sub {
    margin: 0;
    max-width: 420px;
    font-size: 13px;
    color: var(--ink-3);
    line-height: 1.7;
    word-break: break-word;
  }
  /* 未打开花笺：整块桌面留白，不铺一张空纸；铺在编辑区上，两种正文宽度下位置一致 */
  .empty-state {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    background: var(--canvas);
    color: var(--ink-3);
    text-align: center;
    padding: 24px;
    pointer-events: none;
  }
  .empty-state .title {
    margin: 0;
    font-size: 15px;
    font-weight: 600;
    color: var(--ink-2);
  }
  .empty-state .sub {
    margin: 0;
    font-size: 13px;
  }
</style>
