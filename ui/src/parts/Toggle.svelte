<script lang="ts">
  let { checked, label, hint = '', disabled = false, onchange }: {
    checked: boolean; label: string; hint?: string; disabled?: boolean; onchange: (v: boolean) => void
  } = $props()
</script>

<button type="button" role="switch" aria-checked={checked} {disabled} onclick={() => onchange(!checked)}>
  <span class="track"><span class="knob"></span></span>
  <span class="text">{label}{#if hint}<small>{hint}</small>{/if}</span>
</button>

<style>
  button { display: flex; align-items: flex-start; gap: 11px; padding: 5px 0; border: 0; background: none; text-align: left; }
  .track { flex: none; width: 38px; height: 22px; margin-top: 1px; border-radius: 11px; background: color-mix(in srgb, var(--ink2) 55%, transparent); transition: background 0.15s; }
  .knob { display: block; width: 16px; height: 16px; margin: 3px; border-radius: 50%; background: #fff; transition: transform 0.15s; }
  [aria-checked='true'] .track { background: var(--accent, var(--couple)); }
  :global([data-theme='sombre']) [aria-checked='true'] .track { filter: brightness(1.5); }
  [aria-checked='true'] .knob { transform: translateX(16px); }
  .text { display: grid; }
  small { font-size: 13.5px; color: var(--ink2); }
</style>
