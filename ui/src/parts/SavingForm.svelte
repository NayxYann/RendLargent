<script lang="ts">
  import { untrack } from 'svelte'
  import { euros, lastDay, monthName } from '../lib/format'
  import { app, fieldsOf, name, toast, write } from '../lib/state.svelte'
  import type { Goal } from '../lib/types'
  import Field from './Field.svelte'
  import Modal from './Modal.svelte'
  import Segmented from './Segmented.svelte'

  let { goal, withdraw }: { goal: Goal; withdraw: boolean } = $props()
  const today = app.boot!.today
  let person = $state(untrack(() => goal.owner || app.boot!.settings.me))
  let amount = $state('')
  let date = $state(today.startsWith(app.month) ? today : `${app.month}-01`)
  let errors = $state<Record<string, string>>({})
  async function save() {
    try {
      await write('saving_add', { goalId: goal.id, month: app.month, person, amount, withdraw, date })
      toast(withdraw ? 'Somme reprise.' : 'Somme mise de côté.')
      app.modal = null
    } catch (e) {
      errors = fieldsOf(e)
    }
  }
</script>

<Modal title={withdraw ? `Reprendre sur « ${goal.name} »` : `Mettre de côté pour « ${goal.name} »`} width={470} onclose={() => (app.modal = null)}>
  <form class="stack" onsubmit={(e) => { e.preventDefault(); save() }}>
    <p class="muted">Compté en {monthName(app.month)}. Déjà sur cet objectif : {euros(goal.saved)}.</p>
    {#if goal.owner === 0}
      <Segmented label="Personne" value={person} onchange={(v) => (person = v)} options={[1, 2].map((p) => ({ value: p, label: name(p), color: `var(--p${p})` }))} />
    {/if}
    <div class="two">
      <Field label="Montant (€)" error={errors.amount}>
        <!-- svelte-ignore a11y_autofocus -->
        <input class="input num" autofocus inputmode="decimal" aria-invalid={!!errors.amount} bind:value={amount} />
      </Field>
      <Field label="Date" error={errors.date}><input class="input" type="date" min="{app.month}-01" max={lastDay(app.month)} aria-invalid={!!errors.date} bind:value={date} /></Field>
    </div>
    {#if errors._ || errors.person}<p class="bad" role="alert">{errors._ ?? errors.person}</p>{/if}
    <button class="btn main">{withdraw ? 'Reprendre' : 'Mettre de côté'}</button>
  </form>
</Modal>

<style>
  .two { display: grid; grid-template-columns: 1fr 1fr; gap: 14px; }
</style>
