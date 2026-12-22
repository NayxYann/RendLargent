<script lang="ts">
  import { peopleColors } from '../lib/people'
  import Icon from './Icon.svelte'
  let { value, taken, label, onchange }: { value: string; taken: string; label: string; onchange: (c: string) => void } = $props()
</script>

<div role="radiogroup" aria-label={label}>
  {#each peopleColors as c (c.key)}
    {const used = $derived(c.key === taken)}
    <button type="button" role="radio" aria-checked={c.key === value} disabled={used} aria-label={c.label} title={used ? `${c.label}, déjà prise` : c.label}
      style:background={c.clair.main} style:color={c.clair.on} onclick={() => onchange(c.key)}>{#if c.key === value}<Icon name="check" size={16} />{/if}</button>
  {/each}
</div>

<style>
  div { display: grid; grid-template-columns: repeat(6, 30px); gap: 7px; }
  button { display: grid; place-items: center; width: 30px; height: 30px; border: 0; border-radius: 9px; padding: 0; }
  [aria-checked='true'] { box-shadow: 0 0 0 2px var(--card), 0 0 0 4px var(--ink); }
  button:disabled { opacity: 0.22; }
</style>
