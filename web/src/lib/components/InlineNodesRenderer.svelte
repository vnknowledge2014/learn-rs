<script lang="ts">
  import type { InlineNode } from '../curriculum/types';
  import { appStore } from '../state/store.svelte';

  interface Props {
    nodes: InlineNode[];
  }

  let { nodes }: Props = $props();

  function handleInternalLink(e: MouseEvent, href: string) {
    if (href.startsWith('#/')) {
      e.preventDefault();
      window.location.hash = href;
      appStore.announce(href);
    }
  }
</script>

{#each nodes as node, idx (idx)}
  {#if node.kind === 'code'}
    <code class="ast-inline-code">{node.text}</code>
  {:else if node.kind === 'strong'}
    <strong>{node.text}</strong>
  {:else if node.kind === 'em'}
    <em>{node.text}</em>
  {:else if node.kind === 'br'}
    <br />
  {:else if node.kind === 'math'}
    {#if node.mathml}
      <!-- Build-time generated KaTeX MathML from local repo Markdown -->
      <span class="ast-math">{@html node.mathml}</span>
    {:else}
      <code class="ast-inline-code">{node.tex}</code>
    {/if}
  {:else if node.kind === 'link'}
    <a
      href={node.href}
      target={node.external ? '_blank' : undefined}
      rel={node.external ? 'noopener noreferrer' : undefined}
      class="ast-link"
      onclick={(e) => handleInternalLink(e, node.href ?? '#')}
    >
      {node.text}
    </a>
  {:else}
    {node.text}
  {/if}
{/each}

<style>
  .ast-inline-code {
    font-family: var(--font-mono);
    font-size: 0.87em;
    padding: 1px 5px;
    border-radius: 4px;
    background: var(--paper-elevated);
    border: 1px solid var(--rule);
    color: var(--ink);
  }

  .ast-link {
    color: var(--accent);
    text-decoration: underline;
    text-underline-offset: 2px;
  }

  .ast-math {
    display: inline-flex;
    vertical-align: middle;
    padding: 0 2px;
  }
</style>
