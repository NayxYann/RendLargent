<script lang="ts" generics="T extends string | number | boolean">
  let { value, options, label, onchange, onband = false }: {
    value: T; options: { value: T; label: string; color?: string }[]; label: string; onchange: (v: T) => void; onband?: boolean
  } = $props()
</script>

<div class={{ onband }} role="radiogroup" aria-label={label}>
  {#each options as o (o.value)}
    <button type="button" role="radio" aria-checked={o.value === value} onclick={() => onchange(o.value)}>
      {#if o.color}<span class="dot round" style:background={o.color}></span>{/if}{o.label}
    </button>
  {/each}
</div>

<style>
  div { display: inline-flex; gap: 3px; padding: 3px; border-radius: 11px; background: var(--soft); border: 1px solid var(--line); }
  button { display: inline-flex; align-items: center; gap: 7px; flex: 1; justify-content: center; min-height: 32px; padding: 0 13px; border: 0; border-radius: 8px; background: none; font-weight: 600; font-size: 14px; white-space: nowrap; color: var(--ink2); }
  button:hover { color: var(--ink); }
  [aria-checked='true'] { background: var(--card); color: var(--ink); box-shadow: 0 1px 3px rgb(0 0 0 / 0.18); }
  .onband { background: rgb(255 255 255 / 0.14); border-color: transparent; }
  .onband button { color: rgb(255 255 255 / 0.86); }
  .onband button:hover:not([aria-checked='true']) { color: #fff; }
  .onband [aria-checked='true'] { background: #fff; color: #1b2133; }
</style>
