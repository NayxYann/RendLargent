<script lang="ts">
  import { native, api, inApp } from '../lib/api'
  import { longDate, of } from '../lib/format'
  import { act, app, ask, categoriesOf, checkUpdate, fieldsOf, guard, installUpdate, reload, saveSettings, toast, write } from '../lib/state.svelte'
  import type { BackupFile, Category, CategoryKind, Settings } from '../lib/types'
  import MonProfil from './MonProfil.svelte'
  import Partage from './Partage.svelte'
  import Band from '../parts/Band.svelte'
  import ColorPick from '../parts/ColorPick.svelte'
  import Field from '../parts/Field.svelte'
  import Icon from '../parts/Icon.svelte'
  import Segmented from '../parts/Segmented.svelte'
  import Toggle from '../parts/Toggle.svelte'

  const s = $derived(app.boot!.settings)
  let people = $state(app.boot!.people.map((p) => ({ name: p.name, color: p.color })))
  let nameErrors = $state<Record<string, string>>({})
  let backups = $state<BackupFile[]>([])
  let removable = $state(false)

  const refresh = () => guard(async () => { backups = await api<BackupFile[]>('backups') })
  $effect(() => {
    refresh()
    if (inApp) guard(async () => { removable = await native<boolean>('can_uninstall') })
  })

  async function savePeople() {
    if (people.every((p, i) => p.name === app.boot!.people[i].name && p.color === app.boot!.people[i].color)) return
    try {
      await write('people', { people: $state.snapshot(people) })
      nameErrors = {}
      toast('Profils enregistrés.')
    } catch (e) {
      nameErrors = fieldsOf(e)
    }
  }
  const set = (p: Partial<Settings>) => guard(() => saveSettings(p))

  // Catégories
  const families: { kind: CategoryKind; title: string }[] = [
    { kind: 'commune', title: 'Dépenses communes' },
    { kind: 'personnelle', title: 'Dépenses personnelles' },
    { kind: 'revenu', title: 'Revenus' },
  ]
  let family = $state<CategoryKind>('commune')
  let fresh = $state('')
  let freshError = $state('')
  let editing = $state(0)
  let editText = $state('')
  const hidden = $derived(app.boot!.categories.filter((c) => c.kind === family && c.archived && c.used))
  async function addCategory() {
    try {
      await write('category_save', { kind: family, name: fresh })
      fresh = freshError = ''
    } catch (e) {
      freshError = fieldsOf(e).name ?? fieldsOf(e)._
    }
  }
  function rename(c: Category) {
    if (editing !== c.id) return
    editing = 0
    if (editText.trim() !== c.name) act('category_save', { id: c.id, name: editText })
  }
  const removeCategory = (c: Category) =>
    guard(async () => {
      const kept = await write<boolean>('category_delete', { id: c.id })
      toast(kept ? `« ${c.name} » a déjà servi : elle est masquée, l'historique ne change pas.` : `« ${c.name} » supprimée.`, { undo: true })
    })
  const focus = (n: HTMLInputElement) => n.select()

  // Données
  const exportTo = (cmd: string, done: string) => guard(async () => { if (await native<boolean>(cmd)) toast(done) })
  const afterRestore = async () => {
    app.month = ''
    await reload()
    people = app.boot!.people.map((p) => ({ name: p.name, color: p.color }))
    await refresh()
    toast('Sauvegarde restaurée.')
  }
  const warning = $derived((app.boot!.share ? "Le budget sera remplacé sur les deux ordinateurs." : 'Vos données actuelles seront remplacées.') + ' Une copie de sécurité est faite juste avant : elle restera dans la liste ci-dessous.')
  const restoreFile = () =>
    ask('Restaurer une sauvegarde ?', warning, [{ label: 'Choisir le fichier', run: () => guard(async () => { if (await native<boolean>('backup_restore')) await afterRestore() }) }])
  const restoreLocal = (b: BackupFile) =>
    ask(`Revenir au ${longDate(b.date)} ?`, warning, [{ label: 'Restaurer', run: () => guard(async () => { await api('restore_local', { name: b.name }); await afterRestore() }) }])
  const uninstall = () =>
    ask('Désinstaller RendLargent ?', "« Garder mes données » : votre budget reste sur l'ordinateur et sera retrouvé si vous réinstallez.\n\n« Tout supprimer » : le budget et toutes ses sauvegardes automatiques sont effacés définitivement. Exportez d'abord une sauvegarde si vous avez un doute.", [
      { label: 'Garder mes données', look: 'main', run: () => guard(() => native('uninstall', { full: false })) },
      { label: 'Tout supprimer', look: 'danger', run: () => guard(() => native('uninstall', { full: true })) },
    ])
  const u = $derived(app.update)
  // Notes de version écrites en Markdown : on ne garde que le texte.
  const notes = $derived(u.notes.split('\n---')[0].replace(/^#+ /gm, '').replace(/[*`]/g, '').trim())
</script>

<Band months={false} title="Réglages" />

<main>
  <div class="grid">
    <section class="card stack">
      <h2>Vous deux</h2>
      <div class="two">
        {#each people as p, i (i)}
          <div class="person">
            <Field label="Personne {i + 1}" error={nameErrors[`name${i + 1}`]}><input class="input" maxlength="30" bind:value={p.name} onblur={savePeople} /></Field>
            <ColorPick label="Couleur {of(p.name)}" value={p.color} taken={people[1 - i].color} onchange={(c) => { p.color = c; savePeople() }} />
          </div>
        {/each}
      </div>
    </section>

    <MonProfil />

    <Partage />

    <section class="card stack">
      <h2>Affichage</h2>
      <div class="line"><span class="label">Thème</span>
        <Segmented label="Thème" value={s.theme} onchange={(v) => set({ theme: v })} options={[{ value: 'systeme', label: 'Comme Windows' }, { value: 'clair', label: 'Clair' }, { value: 'sombre', label: 'Sombre' }]} /></div>
      <Toggle checked={s.overview} onchange={(v) => set({ overview: v })} label="Onglet Vue d'ensemble" />
      <Toggle checked={s.savings} onchange={(v) => set({ savings: v })} label="Onglet Épargne" hint="Le désactiver masque les objectifs sans les effacer." />
      <p class="muted small">Raccourcis : Ctrl + Z annule, Ctrl + Y rétablit, Ctrl + N ajoute une dépense, Ctrl + F recherche, Alt + flèches change de mois, Ctrl + 1 à 4 change d'onglet, Ctrl + S envoie au dossier partagé.</p>
      <p class="muted small">Les onglets se déplacent à la souris. Tirez-en un hors de la barre, ou faites un clic droit dessus, pour l'ouvrir dans sa propre fenêtre.</p>
    </section>

    <section class="card stack">
      <h2>Catégories</h2>
      <Segmented label="Type de catégorie" value={family} onchange={(v) => { family = v; freshError = '' }} options={families.map((f) => ({ value: f.kind, label: f.title }))} />
      <ul>
        {#each categoriesOf(family) as c (c.id)}
          <li>
            <button type="button" class="swatch" style:background="var(--c{c.color})" aria-label="Changer la couleur de {c.name}" title="Changer la couleur" onclick={() => act('category_save', { id: c.id, color: (c.color + 1) % 9 })}></button>
            {#if editing === c.id}
              <input {@attach focus} class="input compact grow" maxlength="40" aria-label="Nom de la catégorie" bind:value={editText} onblur={() => rename(c)} onkeydown={(e) => { if (e.key === 'Enter') rename(c); if (e.key === 'Escape') editing = 0 }} />
            {:else}<span class="grow">{c.name}</span>{/if}
            <button type="button" class="icon-btn" aria-label="Renommer {c.name}" title="Renommer" onclick={() => { editText = c.name; editing = c.id }}><Icon name="edit" size={16} /></button>
            <button type="button" class="icon-btn" aria-label="Supprimer {c.name}" title="Supprimer" onclick={() => removeCategory(c)}><Icon name="trash" size={16} /></button>
          </li>
        {/each}
      </ul>
      <form class="row" onsubmit={(e) => { e.preventDefault(); addCategory() }}>
        <input class="input" maxlength="40" placeholder="Nouvelle catégorie" aria-label="Nouvelle catégorie" aria-invalid={!!freshError} bind:value={fresh} />
        <button class="btn">Ajouter</button>
      </form>
      {#if freshError}<p class="bad small" role="alert">{freshError}</p>{/if}
      {#if hidden.length}
        <div><p class="muted small">Masquées, car elles ont déjà servi :</p>
          <div class="row wrap">{#each hidden as c (c.id)}<button type="button" class="btn small" title="Réafficher" onclick={() => act('category_save', { id: c.id, archived: false })}><Icon name="add" size={14} />{c.name}</button>{/each}</div></div>
      {/if}
    </section>

    <div class="stack">
      <section class="card stack">
        <h2>Vos données</h2>
        <p class="muted small">{app.boot!.share ? 'Sur cet ordinateur et, chiffrées, dans votre dossier partagé. Aucune connexion à votre banque, aucun serveur.' : 'Tout reste sur cet ordinateur. Aucune connexion à votre banque, aucun envoi.'}</p>
        <div class="row wrap">
          <button type="button" class="btn main" onclick={() => exportTo('backup_export', 'Sauvegarde enregistrée.')}><Icon name="download" />Sauvegarder dans un fichier</button>
          <button type="button" class="btn" onclick={restoreFile}><Icon name="restore" />Restaurer</button>
          <button type="button" class="btn" onclick={() => exportTo('csv_export', 'Tableau exporté.')}>Exporter pour Excel</button>
          <button type="button" class="btn" onclick={() => guard(() => native('open_data_dir'))}><Icon name="folder" />Ouvrir le dossier</button>
        </div>
        <details>
          <summary>Copies automatiques ({backups.length})</summary>
          <p class="muted small">Une copie par jour d'utilisation, les 14 dernières sont gardées. Elles sont sur ce même ordinateur : pour vous protéger d'une panne, enregistrez aussi une sauvegarde sur une clé USB.</p>
          <ul>{#each backups as b (b.name)}<li><span class="grow">{longDate(b.date)}{#if b.kind === 'avant'}<span class="muted small"> (avant restauration ou effacement)</span>{/if}</span><button type="button" class="btn small" onclick={() => restoreLocal(b)}>Restaurer</button></li>{/each}</ul>
        </details>
      </section>

      <section class="card stack">
        <h2>Mises à jour</h2>
        <div class="row wrap">
          <span class="grow">Version installée : {app.boot!.version.startsWith('0.') ? 'Alpha ' : ''}{app.boot!.version}</span>
          {#if u.status === 'disponible'}<button type="button" class="btn main" onclick={installUpdate}>Installer {u.version}</button>
          {:else}<button type="button" class="btn" disabled={!inApp || u.status === 'recherche' || u.status === 'telechargement'} onclick={checkUpdate}>Rechercher</button>{/if}
        </div>
        {#if u.status === 'ajour'}<p class="small good">RendLargent est à jour.</p>
        {:else if u.status === 'recherche'}<p class="small muted">Recherche en cours…</p>
        {:else if u.status === 'telechargement'}<p class="small">Téléchargement : {Math.round(u.progress * 100)} %. L'application redémarrera toute seule.</p>
        {:else if u.status === 'erreur'}<p class="small bad">{u.message}</p>{/if}
        {#if u.status === 'disponible' && u.notes}<details><summary>Ce qui change</summary><p class="small notes">{notes}</p></details>{/if}
        <Toggle checked={s.autoUpdate} onchange={(v) => set({ autoUpdate: v })} label="Vérifier au démarrage" hint="Lit la liste des versions sur GitHub. Rien de votre budget n'est envoyé." />
        <button type="button" class="link small self" onclick={() => guard(() => native('open_project'))}>Page du projet sur GitHub</button>
      </section>

      <section class="card stack">
        <h2>Réinitialiser ou désinstaller</h2>
        <p class="muted small">Réinitialiser remet RendLargent comme au premier jour, après une confirmation écrite.</p>
        <div class="row wrap">
          <button type="button" class="btn danger" onclick={() => (app.modal = { type: 'reset' })}>Réinitialiser…</button>
          <button type="button" class="btn danger" disabled={!removable} onclick={uninstall}>Désinstaller RendLargent</button>
        </div>
      </section>
    </div>
  </div>
</main>

<style>
  .grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(470px, 100%), 1fr)); gap: 18px; align-items: start; }
  .two { display: grid; grid-template-columns: 1fr 1fr; gap: 14px; }
  .person { display: grid; gap: 12px; align-content: start; }
  .line { display: grid; gap: 6px; justify-items: start; }
  .label { font-weight: 600; font-size: 14px; }
  ul { list-style: none; margin: 0; padding: 0; }
  li { display: flex; align-items: center; gap: 10px; min-height: 42px; border-bottom: 1px solid var(--line); }
  .swatch { width: 20px; height: 20px; border: 0; border-radius: 6px; }
  summary { cursor: pointer; font-weight: 600; font-size: 14px; }
  details p { margin: 8px 0; }
  .notes { white-space: pre-line; user-select: text; }
  .self { justify-self: start; }
</style>
