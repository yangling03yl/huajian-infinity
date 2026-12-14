<script lang="ts">
  import { THEMES } from '../lib/themes';
  import Icon from './Icon.svelte';
  import type { WordCountRule } from '../lib/types';

  interface Props {
    theme: string;
    rule: WordCountRule;
    onPickTheme: (id: string) => void;
    onPickRule: (rule: WordCountRule) => void;
    onClose: () => void;
  }
  let { theme, rule, onPickTheme, onPickRule, onClose }: Props = $props();

  const RULES: { id: WordCountRule; name: string; blurb: string }[] = [
    { id: 'char', name: '每个字符记 1 字', blurb: '汉字、字母、数字、标点各记 1 字' },
    {
      id: 'word2',
      name: '两个字母数字记 1 字',
      blurb: '汉字与标点各记 1 字，字母数字每 2 个记 1 字',
    },
  ];
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && onClose()} />

<!-- 定位由父组件的弹出锚点负责，这里只画内容；选中后不关闭，方便连续改两项 -->
<div class="menu" role="menu" aria-label="设置">
  <div class="section">
    <div class="title">界面样式</div>
    <div class="list">
      {#each THEMES as t (t.id)}
        {@const on = theme === t.id}
        <button
          class="card"
          class:on
          type="button"
          aria-pressed={on}
          onclick={() => onPickTheme(t.id)}
        >
          <span class="mocks" aria-hidden="true">
            {#each [t.light, t.dark] as vars (vars['--paper'])}
              <span class="mock" style="background:{vars['--desk']}">
                <span
                  class="page"
                  style="background:{vars['--paper']};box-shadow:inset 0 0 0 1px {vars['--line']}"
                >
                  <i class="bar" style="background:{vars['--accent']}"></i>
                  <i class="ln" style="background:{vars['--ink']}"></i>
                  <i class="ln short" style="background:{vars['--ink-3']}"></i>
                </span>
              </span>
            {/each}
          </span>
          <span class="texts">
            <span class="name">{t.name}</span>
            <span class="blurb">{t.blurb}</span>
          </span>
          {#if on}
            <Icon name="check" size={14} class="mark" />
          {/if}
        </button>
      {/each}
    </div>
  </div>

  <div class="section">
    <div class="title">字数统计规则</div>
    <div class="list">
      {#each RULES as r (r.id)}
        {@const on = rule === r.id}
        <button
          class="card plain"
          class:on
          type="button"
          aria-pressed={on}
          onclick={() => onPickRule(r.id)}
        >
          <span class="texts">
            <span class="name">{r.name}</span>
            <span class="blurb">{r.blurb}</span>
          </span>
          {#if on}
            <Icon name="check" size={14} class="mark" />
          {/if}
        </button>
      {/each}
    </div>
  </div>
</div>

<style>
  .menu {
    width: 318px;
    max-height: calc(100vh - 64px);
    overflow: auto;
    padding: 12px;
    background: var(--paper);
    border: 1px solid var(--line);
    border-radius: var(--r-md);
    box-shadow: var(--shadow-3);
    animation: pop-in 140ms var(--ease);
  }
  .section + .section {
    margin-top: 12px;
    padding-top: 12px;
    border-top: 1px solid var(--line);
  }
  .title {
    font-size: 11.5px;
    font-weight: 700;
    letter-spacing: 0.14em;
    color: var(--ink-3);
    padding: 0 2px 8px;
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .card {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    padding: 7px 8px;
    border-radius: var(--r-sm);
    border: 1px solid transparent;
    text-align: left;
    transition: background var(--dur) var(--ease), border-color var(--dur) var(--ease);
  }
  .card:hover {
    background: var(--hover);
  }
  .card.on {
    background: var(--accent-soft);
    border-color: var(--accent-line);
  }
  /* 一套主题的浅色与深色并排：像把两张小纸叠在一起看 */
  .mocks {
    display: flex;
    gap: 3px;
    flex: none;
  }
  .mock {
    width: 40px;
    height: 32px;
    padding: 4px 4px 0 9px;
    border-radius: 5px;
    box-shadow: inset 0 0 0 1px rgba(0, 0, 0, 0.12);
  }
  .page {
    display: flex;
    flex-direction: column;
    gap: 3px;
    height: 100%;
    padding: 4px 4px 0;
    border-radius: 3px 3px 0 0;
  }
  .bar {
    width: 9px;
    height: 3px;
    border-radius: 2px;
  }
  .ln {
    height: 2px;
    border-radius: 2px;
    opacity: 0.85;
  }
  .ln.short {
    width: 60%;
  }
  .texts {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .name {
    font-size: 13px;
    font-weight: 600;
    color: var(--ink);
  }
  .blurb {
    font-size: 11.5px;
    color: var(--ink-3);
  }
  .card :global(.mark) {
    flex: none;
    color: var(--accent);
  }
  @keyframes pop-in {
    from {
      opacity: 0;
      transform: translateY(-4px);
    }
  }
</style>
