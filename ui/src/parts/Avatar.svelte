<script lang="ts">
  import { name } from '../lib/state.svelte'
  let { person, size = 28 }: { person: number; size?: number } = $props()
</script>

<span aria-hidden="true" style:width="{size}px" style:height="{size}px" style:font-size="{size * 0.46}px" style:background="var(--p{person})" style:color="var(--on-p{person})">{name(person).charAt(0).toUpperCase()}</span>

<style>
  span { display: inline-grid; flex: none; place-items: center; border-radius: 50%; font-family: var(--display); font-weight: 700; line-height: 1; }
</style>
