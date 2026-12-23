<script lang="ts">
  // Section des réglages : partage entre deux ordinateurs.
  import { api } from '../lib/api'
  import { ago } from '../lib/format'
  import { act, app, ask, fieldsOf, guard, name, pickFolder, reload, toast } from '../lib/state.svelte'
  import Field from '../parts/Field.svelte'
  import Icon from '../parts/Icon.svelte'
  import JoinForm from '../parts/JoinForm.svelte'

  const share = $derived(app.boot!.share)
  const today = $derived(app.boot!.today)
  let joining = $state(false)
  let joinFolder = $state('')
  let error = $state('')
  let busy = $state(false)
  let showCode = $state(false)
  let pcName = $state(app.boot!.share?.name ?? '')

  async function create() {
    busy = true
    error = ''
    try {
      const f = await pickFolder()
      if (!f) return
      if (f.exists) {
        joinFolder = f.folder
        joining = true
        return
      }
      await api('share_create')
      await reload()
      pcName = app.boot!.share?.name ?? ''
      showCode = true
      toast('Partage créé.')
    } catch (e) {
      error = Object.values(fieldsOf(e))[0]
    } finally {
      busy = false
    }
  }
  const stop = () =>
    ask('Arrêter le partage sur cet ordinateur ?', "Le budget reste ici, complet, mais il ne recevra plus les saisies de l'autre ordinateur et n'enverra plus les siennes. Vous pourrez rejoindre le partage plus tard ; le budget partagé remplacera alors celui d'ici.", [
      { label: 'Arrêter le partage', look: 'danger', run: () => act('share_stop', {}, 'Partage arrêté.') },
    ])
  const rename = () => { if (pcName.trim() !== share?.name) act('share_rename', { name: pcName }) }
  const copy = () => guard(async () => { await navigator.clipboard.writeText(share!.code); toast('Code copié.') })
</script>

<section class="card stack">
  <h2>Partage entre deux ordinateurs</h2>
  {#if share}
    {#if share.error}<p class="note warn" role="status"><Icon name="alert" /><span>{share.error} Vous pouvez continuer à saisir : tout partira dès que ce sera réglé.</span></p>
    {:else if share.warning}<p class="note"><Icon name="info" /><span>{share.warning}</span></p>{/if}
    <ul>
      <li><span class="grow"><b>{share.name}</b> <span class="muted">cet ordinateur, celui de {name(share.person)}</span></span><span class="small muted">{share.sentAt ? `envoyé ${ago(share.sentAt, today)}` : 'premier envoi en cours'}</span></li>
      {#each share.peers as p (p.device)}
        <li><span class="grow"><b>{p.name}</b> <span class="muted">celui de {name(p.person)}</span></span><span class="small muted">envoyé {ago(p.news, today)}</span></li>
      {/each}
    </ul>
    {#if !share.peers.length}
      <div class="steps">
        <b>Sur l'autre ordinateur</b>
        <ol>
          <li>Attendez que le dossier partagé y soit visible (iCloud peut prendre quelques minutes).</li>
          <li>Installez RendLargent, puis choisissez « Rejoindre un budget partagé » au premier écran.</li>
          <li>Indiquez le même dossier et le code ci-dessous.</li>
        </ol>
      </div>
    {/if}
    <p class="small">Vos saisies partent quand vous cliquez sur « Envoyer », en haut, et à la fermeture de RendLargent. Celles de l'autre arrivent toutes seules.</p>
    <div class="row wrap">
      {#if showCode}<code class="num">{share.code}</code><button type="button" class="btn small" onclick={copy}>Copier</button><button type="button" class="link small" onclick={() => (showCode = false)}>Masquer</button>
      {:else}<button type="button" class="btn small" onclick={() => (showCode = true)}>Afficher le code du partage</button>{/if}
    </div>
    <p class="muted small">Ne donnez ce code à personne d'autre : avec lui, le contenu du dossier devient lisible.</p>
    <Field label="Nom de cet ordinateur"><input class="input" maxlength="40" bind:value={pcName} onblur={rename} /></Field>
    <p class="small muted path">Dossier : {share.folder}</p>
    <button type="button" class="btn danger self" onclick={stop}>Arrêter le partage</button>
  {:else if joining}
    <JoinForm folder={joinFolder} replaces />
    <button type="button" class="link small self" onclick={() => (joining = false)}>Annuler</button>
  {:else}
    <p>Chacun son ordinateur, un seul budget. RendLargent dépose les saisies, chiffrées, dans un dossier que vous partagez déjà à deux : iCloud Drive, OneDrive ou autre.</p>
    <p class="muted small">Sans dossier partagé, rien ne sort de cet ordinateur.</p>
    <div class="row wrap">
      <button type="button" class="btn main" disabled={busy} onclick={create}><Icon name="folder" />Partager ce budget</button>
      <button type="button" class="btn" onclick={() => { joinFolder = ''; joining = true }}>Rejoindre un budget partagé</button>
    </div>
    {#if error}<p class="bad small" role="alert">{error}</p>{/if}
  {/if}
</section>

<style>
  ul { list-style: none; margin: 0; padding: 0; }
  ul li { display: flex; align-items: center; gap: 10px; min-height: 42px; border-bottom: 1px solid var(--line); }
  .steps { padding: 13px 16px; border-radius: 12px; background: var(--soft); font-size: 14px; }
  ol { margin: 6px 0 0; padding-left: 19px; display: grid; gap: 4px; }
  code { padding: 7px 13px; border-radius: 9px; background: var(--soft); font-size: 17px; font-weight: 650; letter-spacing: 0.05em; user-select: text; }
  .self { justify-self: start; }
  .path { overflow-wrap: anywhere; user-select: text; }
</style>
