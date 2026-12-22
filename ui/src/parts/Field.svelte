<script lang="ts">
  import type { Snippet } from 'svelte'
  let { label, error = '', hint = '', children }: { label: string; error?: string; hint?: string; children: Snippet } = $props()
</script>

<label class="field">
  <span class="label">{label}</span>
  {@render children()}
  {#if error}<span class="error" role="alert">{error}</span>{:else if hint}<span class="hint">{hint}</span>{/if}
</label>

<style>
  .field { display: grid; gap: 5px; align-content: start; }
  .label { font-weight: 600; font-size: 14px; }
  .hint { font-size: 13.5px; color: var(--ink2); }
  .error { font-size: 13.5px; font-weight: 600; color: var(--bad); }
</style>
