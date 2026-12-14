/**
 * 保存协调器。
 *
 * 编辑器的自动保存是 1.2s 去抖，而「关闭花匣」「关闭窗口」这类操作会立刻拆掉编辑器，
 * 于是最后一段输入来不及落盘。这里把「当前编辑上下文的 flush」注册成一个可外部调用的
 * 单点，供两处复用：
 * - 关闭花匣（`stores.removeBoxUI`）在调 `close_box` 之前先 flush；
 * - 关闭窗口时 Rust 侧发 `flush-request` 事件，前端 flush 完再 `flush_ack`。
 *
 * 同一时刻只会有一个编辑器，因此只保留最后一次注册；注销时校验身份，避免旧组件
 * 的卸载把新组件的注册清掉。
 *
 * 另有一个配套的「放弃未落盘修改」注册点：保存失败后用户仍然选择关闭花匣 / 删除花笺时，
 * 编辑区必须停止为那个上下文写盘，否则随后切走标签的那次 flush 会去写一只已经关闭的
 * 花匣（或一篇已经删掉的花笺）并再次失败，把切换卡死。
 */

type FlushFn = () => Promise<boolean>;
type DiscardFn = (boxId: string, noteId: string | null) => void;

let current: FlushFn | null = null;
let currentDiscard: DiscardFn | null = null;

/** 注册当前编辑上下文的保存函数，返回注销函数 */
export function registerFlush(fn: FlushFn): () => void {
  current = fn;
  return () => {
    if (current === fn) current = null;
  };
}

/** 注册「放弃未落盘修改」的函数，返回注销函数 */
export function registerDiscard(fn: DiscardFn): () => void {
  currentDiscard = fn;
  return () => {
    if (currentDiscard === fn) currentDiscard = null;
  };
}

/**
 * 立刻保存当前编辑内容，返回是否落盘成功；没有注册（如未打开花笺）时视为成功。
 *
 * 失败不抛：关窗/关花匣流程不能被阻断，失败由调用方决定是否继续。
 */
export async function flushNow(): Promise<boolean> {
  const fn = current;
  if (!fn) return true;
  try {
    return await fn();
  } catch {
    // 保存失败已在状态栏提示；这里绝不能抛，否则会阻断关窗/关花匣流程
    return false;
  }
}

/**
 * 用户已明确选择放弃尚未落盘的修改（保存失败后仍然关闭花匣 / 删除花笺）。
 *
 * 只丢弃属于该花匣的编辑上下文（noteId 非空时再限定到那一篇花笺），
 * 正在编辑的其它花匣内容不受影响。没有任何注册时什么都不做。
 */
export function discardPending(boxId: string, noteId: string | null = null): void {
  currentDiscard?.(boxId, noteId);
}
