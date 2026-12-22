<script lang="ts">
  import { icons, type IconName } from '../lib/icons'
  let { name, size = 18 }: { name: IconName; size?: number } = $props()
</script>

<span style:--s="{size}px" aria-hidden="true">{@html icons[name]}</span>

<style>
  span { display: inline-grid; flex: none; }
  span :global(svg) { width: var(--s); height: var(--s); stroke-width: 1.9; }
</style>
