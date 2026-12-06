<script lang="ts">
  import { PALETTE } from '../lib/colors';

  interface Props {
    onPick: (color: string) => void;
    onClose: () => void;
  }
  let { onPick, onClose }: Props = $props();
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && onClose()} />

<!-- 定位由父组件的弹出锚点负责，这里只画内容 -->
<div class="picker" role="menu" aria-label="花笺颜色">
  <div class="grid">
    {#each PALETTE as c (c)}
      <button
        class="swatch"
        type="button"
        style="background:{c}"
        title={c}
        aria-label={c}
        onclick={() => onPick(c)}
      ></button>
    {/each}
  </div>
  <label class="custom" title="自定义颜色">
    <input
      type="color"
      value="#b4753f"
      onchange={(e) => onPick((e.currentTarget as HTMLInputElement).value)}
    />
    <span>自定义</span>
  </label>
</div>

<style>
  .picker {
    background: var(--paper);
    border: 1px solid var(--line);
    border-radius: var(--r-md);
    padding: 12px;
    box-shadow: var(--shadow-3);
    display: flex;
    flex-direction: column;
    gap: 10px;
    animation: pop-in 140ms var(--ease);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(6, 22px);
    gap: 8px;
  }
  .swatch {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    box-shadow: inset 0 0 0 1px rgba(0, 0, 0, 0.16);
    transition: transform var(--dur) var(--ease), box-shadow var(--dur) var(--ease);
  }
  .swatch:hover {
    transform: scale(1.18);
    box-shadow: inset 0 0 0 1px rgba(0, 0, 0, 0.16), 0 0 0 3px var(--accent-soft);
  }
  .custom {
    display: flex;
    align-items: center;
    gap: 8px;
    padding-top: 8px;
    border-top: 1px solid var(--line);
    font-size: 12px;
    color: var(--ink-2);
    cursor: pointer;
  }
  .custom input[type='color'] {
    width: 26px;
    height: 22px;
    border: none;
    padding: 0;
    background: none;
    cursor: pointer;
  }
  @keyframes pop-in {
    from {
      opacity: 0;
      transform: translateY(-4px);
    }
  }
</style>
