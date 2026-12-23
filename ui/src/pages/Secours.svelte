<script lang="ts">
  // La base est illisible : rien n'est effacé, on propose de revenir en arrière.
  import { api, inApp, native } from '../lib/api'
  import { longDate } from '../lib/format'
  import { app, ask, guard, reload } from '../lib/state.svelte'
  import type { BackupFile } from '../lib/types'
  let backups = $state<BackupFile[]>([])
  $effect(() => { guard(async () => { backups = await api<BackupFile[]>('backups') }) })
  const back = async () => { app.month = ''; await reload() }
</script>

<div class="page">
  <section class="card stack">
    <h1>Votre budget n'a pas pu être ouvert</h1>
    <p>Le fichier de données est abîmé ou vient d'une version plus récente. Rien n'a été effacé. Choisissez une copie automatique pour reprendre là où vous en étiez.</p>
    <p class="note small">{app.boot?.broken}</p>
    {#each backups.slice(0, 8) as b (b.name)}
      <div class="row"><span class="grow">Copie du {longDate(b.date)}</span><button type="button" class="btn small" onclick={() => guard(async () => { await api('restore_local', { name: b.name }); await back() })}>Restaurer</button></div>
    {:else}<p class="muted">Aucune copie automatique n'a été trouvée.</p>{/each}
    <div class="row wrap">
      {#if inApp}<button type="button" class="btn main" onclick={() => guard(async () => { if (await native<boolean>('backup_restore')) await back() })}>Choisir un fichier de sauvegarde</button>{/if}
      <button type="button" class="btn danger" onclick={() => ask('Repartir de zéro ?', 'Le fichier abîmé est conservé à côté. Vous retrouverez le premier écran.', [{ label: 'Repartir de zéro', look: 'danger', run: () => guard(async () => { await api('reset', { confirm: 'tout effacer' }); await back() }) }])}>Repartir de zéro</button>
    </div>
    <p class="muted small">Si vous repartez de zéro, le fichier abîmé est conservé à côté, dans le dossier des données.</p>
  </section>
</div>

<style>
  .page { min-height: 100%; display: grid; place-items: center; padding: 30px; }
  section { width: min(640px, 100%); }
  h1 { font-size: 27px; }
</style>
