<script lang="ts">
  import { ICONS, type IconName, type IconPart } from '../lib/icons';

  interface Props {
    name: IconName;
    /** 渲染尺寸（px） */
    size?: number;
    /** 描边粗细；小尺寸图标可以调细一点保持清爽 */
    stroke?: number;
    class?: string;
  }
  let { name, size = 16, stroke = 1.7, class: cls = '' }: Props = $props();

  // ICONS 用 `as const` 声明，逐个图标推导出的是字面量联合类型，
  // 这里显式收宽成 IconPart[]，否则只有部分图标带 fill 字段时会取不到
  const parts: readonly IconPart[] = $derived(ICONS[name]);
</script>

<svg
  class="icon {cls}"
  viewBox="0 0 24 24"
  width={size}
  height={size}
  fill="none"
  stroke="currentColor"
  stroke-width={stroke}
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
  focusable="false"
>
  {#each parts as part, i (i)}
    <path d={part.d} fill={part.fill ? 'currentColor' : 'none'} />
  {/each}
</svg>

<style>
  .icon {
    display: block;
    flex: none;
    overflow: visible;
  }
</style>
