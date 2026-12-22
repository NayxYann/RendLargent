<script lang="ts">
  import { cap, euros, monthName } from '../lib/format'
  import { act, app } from '../lib/state.svelte'
  const list = $derived(app.view?.missing ?? [])
</script>

<section class="card">
  <h2>{cap(monthName(app.month))} n'est pas encore commencé</h2>
  {#if list.length}
    <p>Ces opérations récurrentes seront reprises, chacune une seule fois. Vous pourrez ensuite corriger les montants.</p>
    <ul>{#each list as l (l.seriesId)}<li><span class="grow">{l.name}</span><span class="num">{euros(l.amount)}</span></li>{/each}</ul>
  {:else}
    <p>Il sera vide : aucune opération récurrente n'existe avant ce mois.</p>
  {/if}
  <button type="button" class="btn main" onclick={() => act('month_create', { month: app.month }, `${cap(monthName(app.month))} est prêt.`)}>Commencer {monthName(app.month)}</button>
</section>

<style>
  section { max-width: 620px; display: grid; gap: 14px; justify-items: start; }
  ul { width: 100%; list-style: none; margin: 0; padding: 0; columns: 2; column-gap: 34px; }
  li { display: flex; gap: 10px; padding: 5px 0; border-bottom: 1px solid var(--line); break-inside: avoid; font-size: 14px; }
</style>
