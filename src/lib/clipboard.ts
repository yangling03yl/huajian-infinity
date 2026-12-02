/**
 * 纯文本剪贴板：按「行」输出，而不是按「段 + 空行」。
 *
 * ProseMirror 默认用 `"\n\n"`（空行）连接纯文本剪贴板里的块级节点，
 * 于是「一行一段」的正文复制出去后每行之间都多出一个空行；用户从外部
 * 粘回单换行文本又会被默认解析成多个段落，来回折算都会「长」出空行。
 *
 * 这里只改复制方向：每个块输出一行，与编辑器里看到的行一一对应。
 * 粘贴方向保持 ProseMirror 默认（每行一个段落），与按 Enter 写作的语义一致，
 * 因此「复制 → 粘贴」往返不会改变段落结构。
 *
 * 注意：这只影响 `text/plain` 剪贴板与拖拽文本；`text/html` 仍是标准
 * `<p>` / `<br>`，粘贴到富文本应用不受影响。
 */
import type { Slice } from '@milkdown/prose/model';
import { Plugin } from '@milkdown/prose/state';
import { $prose } from '@milkdown/utils';

/** 块与块之间用单个换行；hardbreak 自带 `leafText: "\n"`，无需单独处理 */
function serializeSliceAsLines(slice: Slice): string {
  return slice.content.textBetween(0, slice.content.size, '\n');
}

export const plainTextLineClipboard = $prose(
  () =>
    new Plugin({
      props: {
        clipboardTextSerializer: (slice) => serializeSliceAsLines(slice),
      },
    }),
);
