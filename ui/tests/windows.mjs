// Pilote l'application installée sur Windows, par la porte de débogage de
// WebView2 (ouverte seulement pour cet essai). Lancé par packaging/windows/essai.ps1.
//   node ui/tests/windows.mjs premier | retour
import { chromium } from '@playwright/test'

const step = process.argv[2]
const check = (ok, what) => {
  if (!ok) throw new Error(`ÉCHEC : ${what}`)
  console.log(`ok  écran : ${what}`)
}
async function until(f, what, seconds = 30) {
  let last
  for (let i = 0; i < seconds * 4; i++) {
    try { if ((last = await f())) return last } catch (e) { last = e }
    await new Promise((r) => setTimeout(r, 250))
  }
  throw new Error(`ÉCHEC (délai dépassé) : ${what} (${last})`)
}

const browser = await until(() => chromium.connectOverCDP('http://127.0.0.1:9333'), 'liaison avec la fenêtre', 60)
const pages = () => browser.contexts().flatMap((c) => c.pages())
/** Fenêtre principale, ou celle d'onglets détachés. */
const find = (label) => until(async () => {
  for (const p of pages()) if ((await p.evaluate(() => window.__TAURI_INTERNALS__?.metadata.currentWindow.label)) === label) return p
}, `fenêtre ${label}`)
const tabs = (p) => p.locator('nav .tab').allInnerTexts()
const main = await find('main')
const button = (p, name) => p.getByRole('button', { name, exact: true })

if (step === 'premier') {
  await main.getByLabel('Prénom de la personne 1').fill('Alex')
  await main.getByLabel('Prénom de la personne 2').fill('Camille')
  await button(main, 'Commencer').click()
  await main.locator('header .big').waitFor()
  check((await tabs(main)).length === 4, 'quatre onglets')
  // La date suit l'usage français, même sur un Windows anglais.
  check((await main.evaluate(() => navigator.language)).startsWith('fr'), 'interface du navigateur en français')

  await button(main, 'Budget personnel').click({ button: 'right' })
  await main.getByRole('menuitem', { name: 'Ouvrir dans une nouvelle fenêtre' }).click()
  const perso = await find('page-1')
  await until(async () => (await tabs(main)).length === 3, "l'onglet a quitté la fenêtre principale")
  check((await tabs(perso)).join() === 'Budget personnel', 'il a sa propre fenêtre')

  // Saisie dans la fenêtre détachée, à la souris et au clavier.
  await button(perso, 'Ajouter une dépense').first().click()
  await perso.getByRole('dialog').getByLabel('Montant').fill('42')
  await perso.getByRole('dialog').locator('select').selectOption({ label: 'Danse' })
  await perso.getByRole('dialog').getByRole('button', { name: 'Ajouter', exact: true }).click()
  await perso.getByRole('row', { name: /Danse/ }).waitFor()
  await until(async () => !(await button(main, 'Annuler la dernière action').isDisabled()), 'la fenêtre principale est prévenue')
  check(true, 'une saisie se voit dans les deux fenêtres')

  // Tirer un onglet dehors à la souris.
  const b = await button(main, 'Épargne').boundingBox()
  await main.mouse.move(b.x + 30, b.y + 20)
  await main.mouse.down()
  await main.mouse.move(b.x + 60, b.y + 200)
  await main.mouse.move(b.x + 80, b.y + 320)
  await main.mouse.up()
  await find('page-2')
  await until(async () => (await tabs(main)).length === 2, 'un onglet tiré à la souris se détache')
  check(true, 'un onglet tiré à la souris se détache')
  // Un second onglet rejoint la première fenêtre détachée.
  await button(main, "Vue d'ensemble").click({ button: 'right' })
  await main.getByRole('menuitem', { name: 'Réunir avec Budget personnel' }).click()
  await until(async () => (await tabs(perso)).length === 2 && (await tabs(main)).length === 1, "deux onglets réunis dans une fenêtre")
  check(true, 'deux onglets réunis dans une fenêtre')
  // Fermeture normale de l'application, deux fenêtres détachées ouvertes.
  main.evaluate(() => window.__TAURI_INTERNALS__.invoke('close_app', { force: false })).catch(() => {})
} else {
  const perso = await find('page-1')
  await find('page-2')
  check((await tabs(main)).length === 1 && (await tabs(perso)).length === 2, 'les fenêtres détachées sont revenues')
  await button(perso, 'Budget personnel').click()
  check(await perso.getByRole('row', { name: /Danse/ }).isVisible(), 'la saisie est là')
  await button(perso, 'Remettre avec les autres').click()
  await until(async () => (await tabs(main)).length === 3, 'le groupe revient dans la principale')
  check(true, 'le groupe revient dans la principale')
  // Remise à neuf : la fenêtre restante se ferme, retour au premier écran.
  await button(main, 'Réglages').click()
  await button(main, 'Remise à zéro').click()
  await button(main, 'Réinitialiser…').click()
  await main.getByRole('dialog').getByRole('textbox').fill('tout effacer')
  await main.getByRole('dialog').getByRole('button', { name: 'Tout effacer' }).click()
  await main.getByRole('heading', { name: 'Qui partage ce budget ?' }).waitFor()
  check(true, 'réinitialisation : retour au premier écran')
  await main.getByLabel('Prénom de la personne 1').fill('Alex')
  await main.getByLabel('Prénom de la personne 2').fill('Camille')
  await button(main, 'Commencer').click()
  await until(async () => (await tabs(main)).length === 4, 'quatre onglets de nouveau')
  main.evaluate(() => window.__TAURI_INTERNALS__.invoke('close_app', { force: false })).catch(() => {})
}
await new Promise((r) => setTimeout(r, 1500))
process.exit(0)
