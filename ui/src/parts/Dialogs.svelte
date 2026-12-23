<script lang="ts">
  import { app, type Action } from '../lib/state.svelte'
  import Conflicts from './Conflicts.svelte'
  import GoalForm from './GoalForm.svelte'
  import Modal from './Modal.svelte'
  import OpForm from './OpForm.svelte'
  import ResetForm from './ResetForm.svelte'
  import SavingForm from './SavingForm.svelte'
  import TransferForm from './TransferForm.svelte'

  const m = $derived(app.modal)
  function run(a: Action) {
    app.modal = null
    a.run?.()
  }
</script>

{#if m?.type === 'op'}
  {#key m}<OpForm op={m.op} kind={m.kind} month={m.month} person={m.person} />{/key}
{:else if m?.type === 'transfer'}
  <TransferForm />
{:else if m?.type === 'goal'}
  <GoalForm goal={m.goal} />
{:else if m?.type === 'saving'}
  <SavingForm goal={m.goal} withdraw={m.withdraw} />
{:else if m?.type === 'conflicts'}
  <Conflicts />
{:else if m?.type === 'reset'}
  <ResetForm />
{:else if m?.type === 'confirm'}
  <Modal title={m.title} width={480} onclose={() => (app.modal = null)}>
    <p class="text">{m.text}</p>
    <div class="row wrap end">
      <button type="button" class="btn" onclick={() => (app.modal = null)}>Annuler</button>
      {#each m.actions as a (a.label)}
        <button type="button" class="btn {a.look ?? 'main'}" onclick={() => run(a)}>{a.label}</button>
      {/each}
    </div>
  </Modal>
{/if}

<style>
  .text { white-space: pre-line; margin-bottom: 20px; }
  .end { justify-content: flex-end; }
</style>
