import { diffLines } from 'diff';

export interface DiffLine {
  type: 'add' | 'del' | 'ctx';
  text: string;
}

export interface DiffStats {
  added: number;
  removed: number;
}

/**
 * 把 diffLines 给出的块文本拆成行。
 * 块文本以 `\n` 结尾时 `split` 会多吐一个空串，那是分隔符的残影而不是一个空行，只去掉它；
 * 块中间的空串是正文里真实的空行（段落间距），必须原样保留。
 */
function splitLines(value: string): string[] {
  if (value === '') return [];
  const out = value.split('\n');
  if (out[out.length - 1] === '') out.pop();
  return out;
}

/**
 * 行级差异（快照 → 当前正文）
 * add  = 当前正文相对快照新增的行（绿色）
 * del  = 快照中被删除/修改的行（红色）
 */
export function computeDiff(base: string, current: string): DiffLine[] {
  const parts = diffLines(base, current, { newlineIsToken: false });
  const lines: DiffLine[] = [];
  for (const part of parts) {
    const type = part.added ? 'add' : part.removed ? 'del' : 'ctx';
    for (const line of splitLines(part.value)) {
      lines.push({ type, text: line });
    }
  }
  return lines;
}

export function diffStats(lines: DiffLine[]): DiffStats {
  let added = 0;
  let removed = 0;
  for (const l of lines) {
    if (l.type === 'add') added += 1;
    else if (l.type === 'del') removed += 1;
  }
  return { added, removed };
}
