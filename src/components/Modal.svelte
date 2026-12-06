<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    title: string;
    onClose: () => void;
    /** 正文内容 */
    children?: Snippet;
    /** 底部按钮组 */
    actions?: Snippet;
  }
  let { title, onClose, children, actions }: Props = $props();
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && onClose()} />

<div class="modal-layer">
  <button type="button" class="modal-mask" aria-label="关闭对话框" onclick={onClose}></button>
  <div class="modal" role="dialog" aria-modal="true" aria-label={title}>
    <h3>{title}</h3>
    {@render children?.()}
    <div class="modal-actions">{@render actions?.()}</div>
  </div>
</div>
