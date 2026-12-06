/**
 * 界面主题：「纸墨」令牌体系。
 *
 * 每套主题只提供**基础色**（表面 / 线 / 墨 / 强调 / 语义 / 阴影色），
 * 派生令牌（悬停、选中、强调淡底、阴影层级）由 `app.css` 用 `color-mix` 统一算出，
 * 因此新增主题只需要调色，不必重复推导。
 *
 * 浅色与深色是同一套令牌的两次取值：深色不是「反色」，而是把纸换成深色笺、
 * 墨换成浅色，保证正文对比度与浅色一致。
 *
 * 兼容：Milkdown 的 nord 主题仍在用 `--color-nord*` / `--color-gray-*`，
 * 这里按同一套色板回填，避免编辑器里的代码块、表格、列表符号与界面脱节。
 */

/** 主题提供的基础令牌；派生令牌见 app.css */
export interface ThemeVars {
  /** 侧栏（最沉的一层，像桌面） */
  '--desk': string;
  /** 顶栏、工具条、面板 */
  '--chrome': string;
  /** 纸面之外的桌面（正文栏留白处） */
  '--canvas': string;
  /** 笺纸：正文所在的面 */
  '--paper': string;
  /** 发丝线 */
  '--line': string;
  /** 需要强调的分隔线 */
  '--line-strong': string;
  /** 墨：正文 */
  '--ink': string;
  /** 次要文字 */
  '--ink-2': string;
  /** 弱化文字、占位符 */
  '--ink-3': string;
  /** 强调色（朱印、选中、链接） */
  '--accent': string;
  /** 压在强调色上的文字 */
  '--accent-ink': string;
  '--danger': string;
  '--ok': string;
  /** 阴影基色（浅色偏暖、深色纯黑），阴影层级由它派生 */
  '--shadow': string;
  '--color-nord8': string;
  '--color-nord10': string;
  '--color-gray-50': string;
  '--color-gray-100': string;
  '--color-gray-200': string;
  '--color-gray-600': string;
  '--color-gray-700': string;
  '--color-gray-800': string;
  '--color-gray-900': string;
}

export interface Theme {
  id: string;
  name: string;
  /** 一句话气质描述，显示在主题选择器里 */
  blurb: string;
  light: ThemeVars;
  dark: ThemeVars;
}

/** 一套色板：只写基础色，其余由 `toVars` 补齐 */
interface Palette {
  desk: string;
  chrome: string;
  canvas: string;
  paper: string;
  line: string;
  lineStrong: string;
  ink: string;
  ink2: string;
  ink3: string;
  accent: string;
  accentInk: string;
  danger: string;
  ok: string;
  shadow: string;
  /** nord 的两个强调色：引用竖线 / 代码 / 列表符号 */
  nord8: string;
  nord10: string;
}

function toVars(p: Palette): ThemeVars {
  return {
    '--desk': p.desk,
    '--chrome': p.chrome,
    '--canvas': p.canvas,
    '--paper': p.paper,
    '--line': p.line,
    '--line-strong': p.lineStrong,
    '--ink': p.ink,
    '--ink-2': p.ink2,
    '--ink-3': p.ink3,
    '--accent': p.accent,
    '--accent-ink': p.accentInk,
    '--danger': p.danger,
    '--ok': p.ok,
    '--shadow': p.shadow,
    '--color-nord8': p.nord8,
    '--color-nord10': p.nord10,
    // 灰阶按「由浅到深」的语义映射到同一套色板，深色模式自然反转
    '--color-gray-50': p.canvas,
    '--color-gray-100': p.chrome,
    '--color-gray-200': p.line,
    '--color-gray-600': p.ink3,
    '--color-gray-700': p.ink2,
    '--color-gray-800': p.ink,
    '--color-gray-900': p.ink,
  };
}

const warmPaper: Palette = {
  desk: '#e8e3d9',
  chrome: '#f1ede5',
  canvas: '#f5f1ea',
  paper: '#fffdf8',
  line: '#e1dbd0',
  lineStrong: '#d0c8ba',
  ink: '#221f1b',
  ink2: '#5a5349',
  ink3: '#8c8478',
  accent: '#a8632f',
  accentInk: '#ffffff',
  danger: '#c0392b',
  ok: '#4f8a5b',
  shadow: 'rgba(70, 48, 22, 0.14)',
  nord8: '#88c0d0',
  nord10: '#a8632f',
};

const warmPaperDark: Palette = {
  desk: '#141311',
  chrome: '#1a1917',
  canvas: '#0f0e0d',
  paper: '#1b1a18',
  line: '#2a2724',
  lineStrong: '#3a3631',
  ink: '#ece6dc',
  ink2: '#b2a99c',
  ink3: '#7d7569',
  accent: '#d9975f',
  accentInk: '#1c1410',
  danger: '#e0695c',
  ok: '#6fa878',
  shadow: 'rgba(0, 0, 0, 0.55)',
  nord8: '#88c0d0',
  nord10: '#d9975f',
};

const bamboo: Palette = {
  desk: '#e3eae1',
  chrome: '#ecf1e9',
  canvas: '#f1f5ee',
  paper: '#fdfffa',
  line: '#d7e1d3',
  lineStrong: '#c1cfbc',
  ink: '#1e2921',
  ink2: '#4e5e51',
  ink3: '#7e8e81',
  accent: '#4c8656',
  accentInk: '#ffffff',
  danger: '#c0392b',
  ok: '#4c8656',
  shadow: 'rgba(28, 60, 34, 0.14)',
  nord8: '#8fbcbb',
  nord10: '#4c8656',
};

const bambooDark: Palette = {
  desk: '#111612',
  chrome: '#161c17',
  canvas: '#0d110e',
  paper: '#171e19',
  line: '#252f27',
  lineStrong: '#334137',
  ink: '#e1ebde',
  ink2: '#a8b8a7',
  ink3: '#748375',
  accent: '#86b98a',
  accentInk: '#0f1a11',
  danger: '#e0695c',
  ok: '#86b98a',
  shadow: 'rgba(0, 0, 0, 0.55)',
  nord8: '#8fbcbb',
  nord10: '#86b98a',
};

const indigo: Palette = {
  desk: '#e2e6ee',
  chrome: '#ebeef5',
  canvas: '#f1f3f8',
  paper: '#fcfdff',
  line: '#d5dbe7',
  lineStrong: '#bfc8da',
  ink: '#1c222f',
  ink2: '#4b556a',
  ink3: '#7b859b',
  accent: '#3f63a8',
  accentInk: '#ffffff',
  danger: '#c0392b',
  ok: '#4f8a5b',
  shadow: 'rgba(28, 44, 80, 0.14)',
  nord8: '#81a1c1',
  nord10: '#3f63a8',
};

const indigoDark: Palette = {
  desk: '#10131a',
  chrome: '#151921',
  canvas: '#0c0e13',
  paper: '#161a23',
  line: '#242935',
  lineStrong: '#333948',
  ink: '#dee4f0',
  ink2: '#a3acc1',
  ink3: '#727b91',
  accent: '#86a6e0',
  accentInk: '#0d131f',
  danger: '#e0695c',
  ok: '#6fa878',
  shadow: 'rgba(0, 0, 0, 0.55)',
  nord8: '#81a1c1',
  nord10: '#86a6e0',
};

const ink: Palette = {
  desk: '#e5e5e7',
  chrome: '#ededef',
  canvas: '#f3f3f4',
  paper: '#ffffff',
  line: '#dbdbde',
  lineStrong: '#c5c5c9',
  ink: '#1e1e21',
  ink2: '#54545b',
  ink3: '#84848c',
  accent: '#55555f',
  accentInk: '#ffffff',
  danger: '#c0392b',
  ok: '#4f8a5b',
  shadow: 'rgba(18, 18, 28, 0.14)',
  nord8: '#7f8ba3',
  nord10: '#55555f',
};

const inkDark: Palette = {
  desk: '#111112',
  chrome: '#161617',
  canvas: '#0d0d0e',
  paper: '#19191b',
  line: '#27272a',
  lineStrong: '#37373b',
  ink: '#e3e3e7',
  ink2: '#a8a8b0',
  ink3: '#77777f',
  accent: '#a7a7b4',
  accentInk: '#141416',
  danger: '#e0695c',
  ok: '#6fa878',
  shadow: 'rgba(0, 0, 0, 0.55)',
  nord8: '#9aa3b8',
  nord10: '#a7a7b4',
};

const cinnabar: Palette = {
  desk: '#ebe2de',
  chrome: '#f3ece8',
  canvas: '#f6f0ed',
  paper: '#fffbfa',
  line: '#e5d8d2',
  lineStrong: '#d4c2ba',
  ink: '#231b19',
  ink2: '#5d4e49',
  ink3: '#8e7e78',
  accent: '#c04a2c',
  accentInk: '#ffffff',
  danger: '#a82a45',
  ok: '#4f8a5b',
  shadow: 'rgba(80, 30, 20, 0.14)',
  nord8: '#d08770',
  nord10: '#c04a2c',
};

const cinnabarDark: Palette = {
  desk: '#161110',
  chrome: '#1c1615',
  canvas: '#110d0c',
  paper: '#1e1817',
  line: '#2d2321',
  lineStrong: '#3c2f2c',
  ink: '#eee2dd',
  ink2: '#b7a69f',
  ink3: '#82716b',
  accent: '#e0705a',
  accentInk: '#1f1210',
  danger: '#d95c74',
  ok: '#6fa878',
  shadow: 'rgba(0, 0, 0, 0.55)',
  nord8: '#d08770',
  nord10: '#e0705a',
};

export const THEMES: Theme[] = [
  {
    id: 'warm-paper',
    name: '暖纸',
    blurb: '赭石与米白',
    light: toVars(warmPaper),
    dark: toVars(warmPaperDark),
  },
  {
    id: 'bamboo',
    name: '竹青',
    blurb: '青竹与雾白',
    light: toVars(bamboo),
    dark: toVars(bambooDark),
  },
  {
    id: 'indigo',
    name: '黛蓝',
    blurb: '靛蓝与霜白',
    light: toVars(indigo),
    dark: toVars(indigoDark),
  },
  {
    id: 'ink',
    name: '墨韵',
    blurb: '无彩的灰阶',
    light: toVars(ink),
    dark: toVars(inkDark),
  },
  {
    id: 'cinnabar',
    name: '朱砂',
    blurb: '印泥红与宣纸',
    light: toVars(cinnabar),
    dark: toVars(cinnabarDark),
  },
];

export function themeById(id: string): Theme {
  return THEMES.find((t) => t.id === id) ?? THEMES[0];
}
