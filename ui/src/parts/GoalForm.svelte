<script lang="ts">
  import { untrack } from 'svelte'
  import { input } from '../lib/format'
  import { app, fieldsOf, isMe, name, toast, write } from '../lib/state.svelte'
  import type { Goal } from '../lib/types'
  import Field from './Field.svelte'
  import Modal from './Modal.svelte'
  import Segmented from './Segmented.svelte'

  let { goal }: { goal?: Goal } = $props()
  let f = $state(untrack(() => ({
    name: goal?.name ?? '',
    owner: goal?.owner ?? 0,
    target: goal?.target ? input(goal.target) : '',
    deadline: goal?.deadline ?? '',
    initial: goal?.initial ? input(goal.initial) : '',
  })))
  let errors = $state<Record<string, string>>({})
  const owners = $derived([
    { value: 0, label: 'Commun' },
    ...[1, 2].filter((p) => isMe(p) || app.boot!.settings.partner).map((p) => ({ value: p, label: name(p), color: `var(--p${p})` })),
  ])
  async function save() {
    try {
      await write('goal_save', { ...$state.snapshot(f), id: goal?.id })
      toast(goal ? 'Objectif modifié.' : 'Objectif créé.')
      app.modal = null
    } catch (e) {
      errors = fieldsOf(e)
    }
  }
</script>

<Modal title={goal ? `Modifier « ${goal.name} »` : 'Nouvel objectif'} width={480} onclose={() => (app.modal = null)}>
  <form class="stack" onsubmit={(e) => { e.preventDefault(); save() }}>
    <Field label="Nom" error={errors.name}><input class="input" maxlength="60" placeholder="Voyage, fonds de précaution…" aria-invalid={!!errors.name} bind:value={f.name} /></Field>
    {#if !goal}
      <div class="line"><span class="label">À qui</span><Segmented label="À qui" value={f.owner} options={owners} onchange={(v) => (f.owner = v)} /></div>
    {/if}
    <div class="two">
      <Field label="Montant visé (€)" error={errors.target} hint="Facultatif"><input class="input num" inputmode="decimal" aria-invalid={!!errors.target} bind:value={f.target} /></Field>
      <Field label="Pour le" error={errors.deadline} hint="Facultatif"><input class="input" type="date" aria-invalid={!!errors.deadline} bind:value={f.deadline} /></Field>
    </div>
    <Field label="Déjà mis de côté (€)" error={errors.initial} hint="Avant d'utiliser RendLargent."><input class="input num" inputmode="decimal" aria-invalid={!!errors.initial} bind:value={f.initial} /></Field>
    {#if errors._ || errors.owner}<p class="bad" role="alert">{errors._ ?? errors.owner}</p>{/if}
    <button class="btn main">{goal ? 'Enregistrer' : "Créer l'objectif"}</button>
  </form>
</Modal>

<style>
  .two { display: grid; grid-template-columns: 1fr 1fr; gap: 14px; }
  .line { display: grid; gap: 6px; justify-items: start; }
  .label { font-weight: 600; font-size: 14px; }
</style>
