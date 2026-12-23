<script lang="ts">
  import { native, api, inApp } from '../lib/api'
  import { longDate, of } from '../lib/format'
  import { act, app, ask, categoriesOf, checkUpdate, fieldsOf, guard, installUpdate, reload, saveSettings, toast, write, type Section } from '../lib/state.svelte'
  import type { IconName } from '../lib/icons'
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
  const share = $derived(app.boot!.share)
  /** Le menu ; `alert` : une pastille signale qu'il y a quelque chose à y voir. */
  const sections = $derived<{ id: Section; label: string; icon: IconName; alert?: string }[]>([
    { id: 'profils', label: 'Profils', icon: 'two' },
    { id: 'affichage', label: 'Affichage', icon: 'display' },
    { id: 'categories', label: 'Catégories', icon: 'tag' },
    { id: 'partage', label: 'Partage', icon: 'share', alert: share?.error ? 'Problème de partage' : '' },
    { id: 'donnees', label: 'Données et sauvegardes', icon: 'data' },
    { id: 'versions', label: 'Mises à jour', icon: 'update', alert: app.update.status === 'disponible' ? 'Une mise à jour est disponible' : '' },
    { id: 'raccourcis', label: 'Raccourcis clavier', icon: 'keyboard' },
    { id: 'effacer', label: 'Remise à zéro', icon: 'power' },
  ])
  const shortcuts = [
    ['Ctrl + N', 'Ajouter une dépense'],
    ['Ctrl + F', 'Rechercher'],
    ['Ctrl + Z', 'Annuler'],
    ['Ctrl + Y', 'Rétablir'],
    ['Alt + ← ou →', 'Mois précédent ou suivant'],
    ['Ctrl + 1 à 4', "Changer d'onglet"],
    ['Ctrl + S', 'Envoyer au dossier partagé'],
  ]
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

<main class="settings">
  <nav aria-label="Pages des réglages">
    {#each sections as x (x.id)}
      <button type="button" class="item" aria-current={app.section === x.id ? 'page' : undefined} title={x.alert || undefined} onclick={() => (app.section = x.id)}>
        <Icon name={x.icon} /><span class="grow">{x.label}</span>{#if x.alert}<span class="dot round"></span>{/if}
      </button>
    {/each}
  </nav>

  <div class="stack page">
    {#if app.section === 'profils'}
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
    {:else if app.section === 'affichage'}
      <section class="card stack">
        <h2>Thème</h2>
        <div><Segmented label="Thème" value={s.theme} onchange={(v) => set({ theme: v })} options={[{ value: 'systeme', label: 'Comme Windows' }, { value: 'clair', label: 'Clair' }, { value: 'sombre', label: 'Sombre' }]} /></div>
      </section>
      <section class="card stack">
        <h2>Onglets</h2>
        <Toggle checked={s.overview} onchange={(v) => set({ overview: v })} label="Onglet Vue d'ensemble" />
        <Toggle checked={s.savings} onchange={(v) => set({ savings: v })} label="Onglet Épargne" hint="Le désactiver masque les objectifs sans les effacer." />
        <p class="muted small">Glissez un onglet pour le déplacer, ou hors de la barre pour lui ouvrir une fenêtre. Glissez-le sur les onglets d'une autre fenêtre pour les réunir. « Remettre avec les autres », ou la croix de la fenêtre, ramène tout ici. Le clic droit propose les mêmes actions.</p>
      </section>
    {:else if app.section === 'categories'}
      <section class="card stack">
        <h2>Catégories</h2>
        <div class="row wrap">
          <Segmented label="Type de catégorie" value={family} onchange={(v) => { family = v; freshError = '' }} options={families.map((f) => ({ value: f.kind, label: f.title }))} />
        </div>
        <form class="row" onsubmit={(e) => { e.preventDefault(); addCategory() }}>
          <input class="input" maxlength="40" placeholder="Nouvelle catégorie" aria-label="Nouvelle catégorie" aria-invalid={!!freshError} bind:value={fresh} />
          <button class="btn">Ajouter</button>
        </form>
        {#if freshError}<p class="bad small" role="alert">{freshError}</p>{/if}
        <ul class="columns">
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
        {#if hidden.length}
          <div class="masked"><p class="muted small">Masquées, car elles ont déjà servi :</p>
            <div class="row wrap">{#each hidden as c (c.id)}<button type="button" class="btn small" title="Réafficher" onclick={() => act('category_save', { id: c.id, archived: false })}><Icon name="add" size={14} />{c.name}</button>{/each}</div></div>
        {/if}
      </section>
    {:else if app.section === 'partage'}
      <Partage />
    {:else if app.section === 'donnees'}
      <section class="card stack">
        <h2>Vos données</h2>
        <p class="muted">{share ? 'Sur cet ordinateur et, chiffrées, dans votre dossier partagé. Aucune connexion à votre banque, aucun serveur.' : 'Tout reste sur cet ordinateur. Aucune connexion à votre banque, aucun envoi.'}</p>
        <div class="row wrap">
          <button type="button" class="btn main" onclick={() => exportTo('backup_export', 'Sauvegarde enregistrée.')}><Icon name="download" />Sauvegarder dans un fichier</button>
          <button type="button" class="btn" onclick={restoreFile}><Icon name="restore" />Restaurer</button>
          <button type="button" class="btn" onclick={() => exportTo('csv_export', 'Tableau exporté.')}>Exporter pour Excel</button>
          <button type="button" class="btn" onclick={() => guard(() => native('open_data_dir'))}><Icon name="folder" />Ouvrir le dossier</button>
        </div>
      </section>
      <section class="card stack">
        <h2>Copies automatiques</h2>
        <p class="muted small">Une copie par jour d'utilisation, les 14 dernières sont gardées. Elles sont sur ce même ordinateur : pour vous protéger d'une panne, enregistrez aussi une sauvegarde sur une clé USB.</p>
        {#if backups.length}
          <ul class="columns">{#each backups as b (b.name)}<li><span class="grow">{longDate(b.date)}{#if b.kind === 'avant'}<span class="muted small"> (avant restauration ou effacement)</span>{/if}</span><button type="button" class="btn small" onclick={() => restoreLocal(b)}>Restaurer</button></li>{/each}</ul>
        {:else}<p class="small">La première sera faite à la fermeture.</p>{/if}
      </section>
    {:else if app.section === 'versions'}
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
        {#if u.status === 'disponible' && u.notes}<div><h3>Ce qui change</h3><p class="small notes">{notes}</p></div>{/if}
        <Toggle checked={s.autoUpdate} onchange={(v) => set({ autoUpdate: v })} label="Vérifier au démarrage" hint="Lit la liste des versions sur GitHub. Rien de votre budget n'est envoyé." />
        <button type="button" class="link small self" onclick={() => guard(() => native('open_project'))}>Page du projet sur GitHub</button>
      </section>
    {:else if app.section === 'raccourcis'}
      <section class="card stack">
        <h2>Raccourcis clavier</h2>
        <table><tbody>{#each shortcuts as [k, what] (k)}<tr><td class="keys"><kbd>{k}</kbd></td><td>{what}</td></tr>{/each}</tbody></table>
      </section>
    {:else}
      <section class="card stack">
        <h2>Réinitialiser</h2>
        <p class="muted">Remet RendLargent comme au premier jour. Une phrase à recopier vous sera demandée avant d'effacer quoi que ce soit.</p>
        <button type="button" class="btn danger self" onclick={() => (app.modal = { type: 'reset' })}>Réinitialiser…</button>
      </section>
      <section class="card stack">
        <h2>Désinstaller</h2>
        <p class="muted">Vous choisirez ensuite de garder vos données ou de tout supprimer.</p>
        <button type="button" class="btn danger self" disabled={!removable} onclick={uninstall}>Désinstaller RendLargent</button>
      </section>
    {/if}
  </div>
</main>

<style>
  .settings { grid-template-columns: 236px minmax(0, 860px); gap: 26px; align-items: start; }
  nav { position: sticky; top: 20px; display: grid; gap: 3px; }
  .item { display: flex; align-items: center; gap: 12px; min-height: 42px; padding: 0 13px; border: 0; border-radius: 10px; background: none; color: var(--ink2); font-weight: 600; text-align: left; }
  .item:hover { background: var(--neutre-soft); color: var(--ink); }
  .item[aria-current] { background: var(--card); color: var(--ink); box-shadow: var(--shadow); }
  .item .dot { background: var(--warn); }
  .two { display: grid; grid-template-columns: 1fr 1fr; gap: 24px; }
  .person { display: grid; gap: 12px; align-content: start; }
  ul { list-style: none; margin: 0; padding: 0; }
  .columns { display: grid; grid-template-columns: repeat(auto-fit, minmax(300px, 1fr)); column-gap: 32px; }
  li { display: flex; align-items: center; gap: 10px; min-height: 42px; border-bottom: 1px solid var(--line); }
  .masked { display: grid; gap: 8px; }
  .swatch { width: 20px; height: 20px; border: 0; border-radius: 6px; }
  .notes { margin-top: 6px; white-space: pre-line; user-select: text; }
  .keys { width: 190px; }
  kbd { display: inline-block; padding: 4px 10px; border-radius: 7px; background: var(--soft); border: 1px solid var(--line); font: 600 14px var(--body); }
  .self { justify-self: start; }
</style>
