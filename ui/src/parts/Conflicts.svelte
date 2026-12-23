<script lang="ts">
  // La même ligne modifiée des deux côtés : on montre les deux versions.
  import { act, app, name } from '../lib/state.svelte'
  import { day, euros } from '../lib/format'
  import type { Conflict } from '../lib/types'
  import Modal from './Modal.svelte'

  const list = $derived(app.boot?.share?.conflicts ?? [])
  $effect(() => { if (!list.length) app.modal = null })
  function describe(c: Conflict, r: Conflict['kept']) {
    if (r.deleted) return 'supprimé'
    const parts = [r.amount != null ? euros(r.amount) : r.name]
    if (c.table === 'ops' && r.kind === 'commune' && r.person) parts.push(`payé par ${name(r.person)}`)
    if (r.date) parts.push(`le ${day(r.date)}`)
    return parts.join(', ')
  }
  const title = (c: Conflict) => c.kept.name ?? c.lost.name ?? (c.table === 'transfers' ? 'Virement' : 'Épargne')
</script>

<Modal title="Modifié des deux côtés" width={560} onclose={() => (app.modal = null)}>
  <p class="muted">Vous avez changé la même ligne chacun sur votre ordinateur. La version la plus récente est gardée.</p>
  {#each list as c (c.id)}
    <section>
      <h3>{title(c)}</h3>
      <p>Gardé, saisi par {c.mine ? 'vous' : name(c.person)} : <b>{describe(c, c.kept)}</b></p>
      <p>Autre version, saisie par {c.mine ? name(c.person) : 'vous'} : <b>{describe(c, c.lost)}</b></p>
      <div class="row wrap">
        <button type="button" class="btn small main" onclick={() => act('share_keep', { id: c.id })}>C'est bon</button>
        <button type="button" class="btn small" onclick={() => act('share_swap', { id: c.id }, 'Autre version reprise.')}>Prendre l'autre version</button>
      </div>
    </section>
  {/each}
</Modal>

<style>
  section { display: grid; gap: 6px; padding: 14px 0; border-bottom: 1px solid var(--line); }
  section:last-child { border: 0; padding-bottom: 0; }
  .row { margin-top: 6px; }
</style>
