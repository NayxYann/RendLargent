<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon from './Icon.svelte'
  let { title, onclose, children, width = 520 }: { title: string; onclose: () => void; children: Snippet; width?: number } = $props()
  let el: HTMLDialogElement
  $effect(() => { el.showModal() })
</script>

<dialog bind:this={el} style:width="{width}px" aria-label={title} oncancel={(e) => { e.preventDefault(); onclose() }}>
  <header>
    <h2>{title}</h2>
    <button type="button" class="icon-btn" aria-label="Fermer" onclick={onclose}><Icon name="close" /></button>
  </header>
  {@render children()}
</dialog>

<style>
  dialog { max-width: calc(100vw - 40px); max-height: calc(100vh - 40px); padding: 22px 24px 24px; border: 0; border-radius: 18px; background: var(--card); color: var(--ink); box-shadow: 0 30px 80px -20px rgb(0 0 0 / 0.5); overflow: auto; }
  dialog::backdrop { background: rgb(18 22 36 / 0.5); }
  header { display: flex; justify-content: space-between; align-items: center; gap: 12px; margin-bottom: 16px; }
</style>
