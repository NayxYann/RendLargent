<script lang="ts">
  import { untrack } from 'svelte'
  import { euros, input, monthOnly, ofMonth } from '../lib/format'
  import { app, fieldsOf, name, toast, write } from '../lib/state.svelte'
  import type { Transfer } from '../lib/types'
  import Field from './Field.svelte'
  import Modal from './Modal.svelte'
  import Segmented from './Segmented.svelte'

  const due = untrack(() => app.view!.couple.remaining)
  let from = $state(due < 0 ? 1 : 2)
  let amount = $state(due ? input(Math.abs(due)) : '')
  let date = $state(app.boot!.today)
  let errors = $state<Record<string, string>>({})

  async function save() {
    try {
      const t = await write<Transfer>('transfer_add', { month: app.month, from, amount, date })
      toast(`Virement de ${euros(t.amount)} noté.`)
      app.modal = null
    } catch (e) {
      errors = fieldsOf(e)
    }
  }
</script>

<Modal title="Noter un virement pour {monthOnly(app.month)}" width={470} onclose={() => (app.modal = null)}>
  <form class="stack" onsubmit={(e) => { e.preventDefault(); save() }}>
    <p class="muted">À noter une fois le virement fait depuis votre banque. Il règle le solde {ofMonth(app.month)} ; ce n'est ni un revenu ni une dépense.</p>
    <div class="line">
      <span class="label">Viré par</span>
      <Segmented label="Viré par" value={from} onchange={(v) => (from = v)}
        options={[1, 2].map((p) => ({ value: p, label: `${name(p)} à ${name(3 - p)}`, color: `var(--p${p})` }))} />
    </div>
    <div class="two">
      <Field label="Montant (€)" error={errors.amount}><input class="input num" inputmode="decimal" aria-invalid={!!errors.amount} bind:value={amount} /></Field>
      <Field label="Date" error={errors.date}><input class="input" type="date" aria-invalid={!!errors.date} bind:value={date} /></Field>
    </div>
    {#if errors._}<p class="bad" role="alert">{errors._}</p>{/if}
    <button class="btn main">Noter le virement</button>
  </form>
</Modal>

<style>
  .two { display: grid; grid-template-columns: 1fr 1fr; gap: 14px; }
  .line { display: grid; gap: 6px; justify-items: start; }
  .label { font-weight: 600; font-size: 14px; }
</style>
