<script lang="ts">
  import { save } from '@tauri-apps/plugin-dialog';
  import { api, errMsg } from '../lib/api';
  import { openBox, showHint } from '../lib/stores';
  import Modal from './Modal.svelte';

  interface Props {
    onClose: () => void;
  }
  let { onClose }: Props = $props();

  let name = $state('新花匣');
  let busy = $state(false);
  let inputEl = $state<HTMLInputElement>();

  // 打开即选中默认名：直接回车就能建，不用先手动清空
  $effect(() => {
    inputEl?.focus();
    inputEl?.select();
  });

  async function create(): Promise<void> {
    const boxName = name.trim() || '新花匣';
    busy = true;
    try {
      const path = await save({
        title: '保存花匣',
        defaultPath: `${boxName}.hxl`,
        filters: [{ name: '花匣', extensions: ['hxl'] }],
      });
      if (!path) return;
      // 花匣名只由文件名决定：用户在保存对话框里改了文件名，就以新文件名为准
      const info = await api.createBox(path);
      await openBox(info);
      showHint(`已创建花匣「${info.name}」`);
      onClose();
    } catch (e) {
      alert(errMsg(e));
    } finally {
      busy = false;
    }
  }
</script>

<Modal title="新建花匣" onClose={() => !busy && onClose()}>
  <input
    bind:this={inputEl}
    class="field"
    type="text"
    placeholder="花匣名称"
    bind:value={name}
    onkeydown={(e) => {
      if (e.key === 'Enter') void create();
    }}
  />
  <p class="modal-note">花匣名就是文件名；若在保存对话框里改了文件名，将以文件名为准。</p>
  {#snippet actions()}
    <button class="btn ghost" type="button" onclick={onClose} disabled={busy}>取消</button>
    <button class="btn primary" type="button" onclick={() => void create()} disabled={busy}>
      {busy ? '创建中…' : '创建'}
    </button>
  {/snippet}
</Modal>
