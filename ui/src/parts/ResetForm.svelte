<script lang="ts">
  // Remise à neuf : la phrase est à recopier, comme pour supprimer un dépôt GitHub.
  import { api } from '../lib/api'
  import { fold } from '../lib/format'
  import { app, fieldsOf, reload, toast } from '../lib/state.svelte'
  import Field from './Field.svelte'
  import Icon from './Icon.svelte'
  import Modal from './Modal.svelte'
  import Toggle from './Toggle.svelte'

  const WORDS = 'tout effacer'
  let text = $state('')
  let backups = $state(false)
  let folder = $state(false)
  let error = $state('')
  let busy = $state(false)
  const share = $derived(app.boot!.share)
  const ok = $derived(fold(text).trim() === WORDS)

  async function go() {
    if (!ok || busy) return
    busy = true
    try {
      await api('reset', { confirm: text, backups, folder })
      Object.assign(app, { modal: null, boot: null, month: '', page: 'couple', charts: false })
      await reload()
      toast('RendLargent est remis à neuf.')
    } catch (e) {
      error = Object.values(fieldsOf(e))[0]
      busy = false
    }
  }
</script>

<Modal title="Réinitialiser RendLargent" width={540} onclose={() => (app.modal = null)}>
  <form class="stack" onsubmit={(e) => { e.preventDefault(); go() }}>
    <p>Tout est effacé sur cet ordinateur : les mois, les opérations, les catégories, l'épargne, les prénoms, les mots de passe et les réglages. Vous reviendrez au premier écran.</p>
    <Toggle checked={backups} onchange={(v) => (backups = v)} label="Effacer aussi les copies automatiques" hint={backups ? 'Aucun retour en arrière ne sera possible.' : 'Sinon, une copie de sécurité est faite juste avant et reste dans le dossier des données.'} />
    {#if share}
      <Toggle checked={folder} onchange={(v) => (folder = v)} label="Vider aussi le dossier partagé" hint={folder ? "L'autre ordinateur garde son budget, mais le partage s'arrête pour vous deux." : "Sinon, l'autre ordinateur garde le partage et vous pourrez le rejoindre."} />
    {/if}
    {#if backups}<p class="note warn"><Icon name="alert" /><span>Sans copie, vos données actuelles seront perdues pour de bon.</span></p>{/if}
    <Field label="Pour confirmer, écrivez : {WORDS}" {error}>
      <!-- svelte-ignore a11y_autofocus -->
      <input class="input" autofocus autocomplete="off" spellcheck="false" bind:value={text} />
    </Field>
    <div class="row end"><button type="button" class="btn" onclick={() => (app.modal = null)}>Annuler</button><button class="btn erase" disabled={!ok || busy}>Tout effacer</button></div>
  </form>
</Modal>

<style>
  .end { justify-content: flex-end; }
  .erase { background: #b3261e; border-color: transparent; color: #fff; }
  .erase:hover:not(:disabled) { background: #97201a; }
</style>
