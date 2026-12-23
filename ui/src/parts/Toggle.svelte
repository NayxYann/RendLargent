<script lang="ts">
  import Icon from './Icon.svelte'
  let { checked, label, hint = '', disabled = false, onchange }: {
    checked: boolean; label: string; hint?: string; disabled?: boolean; onchange: (v: boolean) => void
  } = $props()
</script>

<button type="button" role="switch" aria-checked={checked} {disabled} onclick={() => onchange(!checked)}>
  <span class="track"><span class="knob">{#if checked}<Icon name="check" size={12} />{/if}</span></span>
  <span class="text">{label}{#if hint}<small>{hint}</small>{/if}</span>
</button>

<style>
  button { display: flex; align-items: flex-start; gap: 11px; padding: 5px 0; border: 0; background: none; text-align: left; }
  .track { flex: none; width: 42px; height: 24px; margin-top: 0; border-radius: 12px; background: color-mix(in srgb, var(--ink2) 45%, var(--card)); transition: background 0.15s; }
  .knob { display: grid; place-items: center; width: 18px; height: 18px; margin: 3px; color: var(--switch); border-radius: 50%; background: #fff; transition: transform 0.15s; }
  [aria-checked='true'] .track { background: var(--switch); }
  .knob :global(svg) { stroke-width: 3.4; }
  [aria-checked='true'] .knob { transform: translateX(18px); }
  .text { display: grid; }
  small { font-size: 13.5px; color: var(--ink2); }
</style>
