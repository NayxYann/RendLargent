<script lang="ts">
  // Rejoindre un budget partagé : dossier, code, puis « qui êtes-vous ? ».
  import { api } from '../lib/api'
  import { colorOf } from '../lib/people'
  import { app, fieldsOf, pickFolder, reload, toast } from '../lib/state.svelte'
  import Field from './Field.svelte'
  import Icon from './Icon.svelte'
  import Segmented from './Segmented.svelte'

  let { folder = '', replaces = false }: { folder?: string; replaces?: boolean } = $props()
  interface Found { id: number; name: string; color: string; protected: boolean }
  // svelte-ignore state_referenced_locally
  let path = $state(folder)
  let code = $state('')
  let people = $state<Found[]>([])
  let person = $state(0)
  let password = $state('')
  let errors = $state<Record<string, string>>({})
  let busy = $state(false)
  const chosen = $derived(people.find((p) => p.id === person))

  async function run(f: () => Promise<unknown>) {
    busy = true
    errors = {}
    try {
      await f()
    } catch (e) {
      errors = fieldsOf(e)
    } finally {
      busy = false
    }
  }
  const choose = () => run(async () => {
    const f = await pickFolder()
    if (!f) return
    path = f.folder
    if (!f.exists) errors = { folder: "Ce dossier ne contient pas de budget partagé, ou il n'est pas encore téléchargé." }
  })
  const look = () => run(async () => {
    people = (await api<{ people: Found[] }>('share_look', { code })).people
  })
  const join = () => run(async () => {
    await api('share_join', { code, person, password })
    app.month = ''
    app.modal = null
    app.boot = null
    await reload()
    toast('Budget partagé rejoint. Les saisies se recopient maintenant toutes seules.')
  })
</script>

<form class="stack" onsubmit={(e) => { e.preventDefault(); if (people.length) join(); else look() }}>
  {#if replaces}
    <p class="note warn"><Icon name="alert" /><span>Le budget de cet ordinateur sera remplacé par le budget partagé : les deux ne sont pas additionnés. Une copie de sécurité est faite juste avant.</span></p>
  {/if}
  {#if !people.length}
    <Field label="Dossier partagé" error={errors.folder} hint="Le même que sur l'autre ordinateur, dans iCloud Drive ou OneDrive.">
      <span class="row"><input class="input" readonly placeholder="Aucun dossier choisi" value={path} /><button type="button" class="btn" disabled={busy} onclick={choose}><Icon name="folder" />Choisir</button></span>
    </Field>
    <Field label="Code du partage" error={errors.code} hint="Affiché sur l'autre ordinateur : Réglages, « Partage entre deux ordinateurs ».">
      <input class="input num code" autocomplete="off" spellcheck="false" placeholder="XXXX-XXXX-XXXX-XXXX" aria-invalid={!!errors.code} bind:value={code} />
    </Field>
  {:else}
    <div class="line"><b>Vous êtes</b>
      <Segmented label="Vous êtes" value={person} onchange={(p) => { person = p; password = '' }} options={people.map((p) => ({ value: p.id, label: p.name, color: colorOf(p.color).clair.main }))} /></div>
    {#if chosen?.protected}
      <Field label="Mot de passe de {chosen.name}" error={errors.password}><input class="input" type="password" autocomplete="off" aria-invalid={!!errors.password} bind:value={password} /></Field>
    {/if}
  {/if}
  {#if errors._ || errors.person}<p class="bad" role="alert">{errors._ ?? errors.person}</p>{/if}
  <button class="btn main" disabled={busy || !path || (people.length > 0 && !person)}>{busy ? 'Un instant…' : people.length ? 'Rejoindre ce budget' : 'Continuer'}</button>
</form>

<style>
  .code { letter-spacing: 0.06em; text-transform: uppercase; }
  .line { display: grid; gap: 6px; justify-items: start; }
</style>
