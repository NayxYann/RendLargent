<script lang="ts">
  // Montant modifiable sur place : clic, saisie, Entrée.
  import { euros, input } from '../lib/format'
  import { fieldsOf, write } from '../lib/state.svelte'
  import type { Op } from '../lib/types'
  let { op, locked }: { op: Op; locked: boolean } = $props()
  let editing = $state(false)
  let text = $state('')
  let error = $state('')

  function start() {
    text = input(op.amount)
    error = ''
    editing = true
  }
  async function save() {
    if (!editing) return
    if (text.trim() === input(op.amount)) return void (editing = false)
    try {
      await write('op_save', { id: op.id, amount: text })
      editing = false
    } catch (e) {
      const f = fieldsOf(e)
      error = f.amount ?? Object.values(f)[0]
    }
  }
  const focus = (n: HTMLInputElement) => n.select()
</script>

{#if editing}
  <span class="edit">
    <input {@attach focus} class="input compact num" inputmode="decimal" aria-label="Montant de {op.name}" aria-invalid={!!error}
      bind:value={text} onblur={save}
      onkeydown={(e) => { if (e.key === 'Enter') save(); if (e.key === 'Escape') { e.stopPropagation(); editing = false } }} />
    {#if error}<span class="error" role="alert">{error}</span>{/if}
  </span>
{:else if locked}
  <span class="num">{euros(op.amount)}</span>
{:else}
  <button type="button" class="num" title="Cliquer pour modifier le montant" onclick={start}>{euros(op.amount)}</button>
{/if}

<style>
  button { border: 1px solid transparent; background: none; border-radius: 8px; padding: 4px 8px; margin-right: -9px; font-weight: 600; }
  button:hover { border-color: var(--line); background: var(--soft); }
  span.num { font-weight: 600; }
  .edit { position: relative; display: inline-block; }
  .edit input { width: 116px; text-align: right; }
  .error { position: absolute; right: 0; top: 38px; z-index: 5; width: max-content; max-width: 260px; padding: 7px 11px; border-radius: 9px; background: var(--bad-soft); color: var(--bad); font-size: 13.5px; font-weight: 600; text-align: left; box-shadow: var(--shadow); }
</style>
