import { expect, test, type Page } from '@playwright/test'

// Une seule histoire, du premier démarrage au mois suivant : chaque étape part
// de l'état laissé par la précédente, comme dans la vraie vie.
test.describe.configure({ mode: 'serial' })

const NB = '\u00a0'
const eur = (s: string) => s.replaceAll(' ', NB)
let page: Page
const problems: string[] = []

test.beforeAll(async ({ browser }) => {
  page = await browser.newPage()
  page.on('pageerror', (e) => problems.push(String(e)))
  page.on('console', (m) => m.type() === 'error' && !/Failed to load resource/.test(m.text()) && problems.push(m.text()))
  await page.goto('/')
})
test.afterAll(() => expect(problems).toEqual([]))

const button = (name: string | RegExp, exact = true) => page.getByRole('button', { name, exact })
const main = () => page.getByRole('main')
const verdict = () => page.locator('header .big')
const dialog = () => page.getByRole('dialog')

async function add(fields: { amount: string; name?: string; category: string; payer?: string }) {
  await dialog().getByLabel('Montant').fill(fields.amount)
  if (fields.name) await dialog().getByLabel('Nom').fill(fields.name)
  await dialog().locator('select').selectOption({ label: fields.category })
  if (fields.payer) await dialog().getByRole('radio', { name: fields.payer }).click()
  await dialog().getByRole('button', { name: 'Ajouter', exact: true }).click()
  await expect(dialog()).toHaveCount(0)
}

test('premier démarrage', async () => {
  await button('Continuer').click()
  await expect(page.getByText('Indiquez un prénom.')).toHaveCount(2)
  await page.getByLabel(/personne 1/).fill('Alex')
  await page.getByLabel(/personne 2/).fill('Camille')
  await button('Continuer').click()

  await expect(page.getByRole('heading', { name: 'Vos revenus de décembre 2026' })).toBeVisible()
  await page.getByLabel('Montant : Salaire').nth(0).fill('2 000')
  await page.getByLabel('Montant : Salaire').nth(1).fill('1500 euros')
  await button('Continuer').click()
  await expect(page.getByText('Montant illisible')).toBeVisible()
  await page.getByLabel('Montant : Salaire').nth(1).fill('1500')
  await button('Continuer').click()

  await page.getByLabel('Montant : Loyer').fill('1360')
  await page.getByLabel('Montant : Internet').fill('40')
  await page.getByRole('radiogroup', { name: 'Payé par : Internet' }).getByRole('radio', { name: 'Camille' }).click()
  await button('Terminer').click()
})

test("l'exemple du cahier des charges à l'écran", async () => {
  await expect(verdict()).toHaveText(eur('Camille doit 560,00 € à Alex'))
  await expect(main()).toContainText(eur('57,14 %'))
  await expect(main()).toContainText(eur('42,86 %'))
  await expect(main()).toContainText(eur('800,00 €'))
  await button('Comment est-ce calculé ?').click()
  await expect(main()).toContainText('Alex a avancé')

  await button('Budget personnel').click()
  await button('Ajouter une dépense').first().click()
  await add({ amount: '200', name: 'Cours de danse', category: 'Danse' })
  await expect(verdict()).toHaveText(eur('Il vous reste 1 000,00 €'))
  await button('Vérifier avec le compte bancaire').click()
  await expect(main().getByRole('row', { name: 'Une fois tout réglé' })).toContainText(eur('1 000,00 €'))
})

test('modifier un montant sur place', async () => {
  await button('Budget couple').click()
  const rent = main().getByRole('row', { name: /Loyer/ })
  await rent.getByTitle('Cliquer pour modifier').click()
  await page.getByLabel('Montant de Loyer').fill('12,345')
  await page.keyboard.press('Enter')
  await expect(page.getByText('Deux chiffres au plus')).toBeVisible()
  await page.getByLabel('Montant de Loyer').fill('1 400,50')
  await page.keyboard.press('Enter')
  await expect(verdict()).toHaveText(eur('Camille doit 577,36 € à Alex'))
  await rent.getByTitle('Cliquer pour modifier').click()
  await page.getByLabel('Montant de Loyer').fill('1360')
  await page.keyboard.press('Enter')
  await expect(verdict()).toContainText(eur('560,00 €'))
})

test('erreurs du formulaire et nouvelle catégorie', async () => {
  await page.keyboard.press('Control+n')
  await dialog().getByRole('button', { name: 'Ajouter', exact: true }).click()
  await expect(dialog().getByText('Indiquez un montant.')).toBeVisible()
  await expect(dialog().getByText('Choisissez une catégorie.')).toBeVisible()
  await dialog().getByLabel('Montant').fill('35')
  await dialog().locator('select').selectOption({ label: 'Nouvelle catégorie…' })
  await dialog().getByPlaceholder('Nom de la nouvelle catégorie').fill('Animaux')
  await dialog().getByRole('radio', { name: 'Camille' }).click()
  await dialog().getByRole('button', { name: 'Ajouter', exact: true }).click()
  await expect(main().getByRole('row', { name: /Animaux/ })).toContainText(eur('35,00 €'))
  await expect(verdict()).toContainText(eur('540,00 €'))
})

test('supprimer puis annuler', async () => {
  await button('Supprimer Animaux').click()
  await expect(verdict()).toContainText(eur('560,00 €'))
  await button('Annuler').click()
  await expect(verdict()).toContainText(eur('540,00 €'))
  await button('Supprimer Animaux').click()
  await expect(verdict()).toContainText(eur('560,00 €'))
})

test('exclure les APL', async () => {
  await button('Ajouter un revenu pour Camille').click()
  await add({ amount: '500', category: 'APL' })
  await expect(verdict()).toContainText(eur('660,00 €'))
  await page.getByRole('checkbox', { name: 'APL' }).click()
  await expect(verdict()).toContainText(eur('560,00 €'))
  await expect(main()).toContainText('hors répartition')
})

test('noter le virement', async () => {
  await button('Noter le virement').click()
  await dialog().getByRole('button', { name: 'Noter le virement' }).click()
  await expect(verdict()).toHaveText('Vous êtes à jour, personne ne doit rien')
  await button('Budget personnel').click()
  await expect(verdict()).toContainText(eur('1 000,00 €'))
  await button('Budget couple').click()
})

test('clôturer, puis mois suivant sans doublon', async () => {
  await button('Clôturer le mois').click()
  await dialog().getByRole('button', { name: 'Clôturer' }).click()
  await expect(button('Ajouter une dépense')).toHaveCount(0)
  await expect(main().getByTitle('Cliquer pour modifier')).toHaveCount(0)
  await button('Mois suivant').click()
  await expect(main()).toContainText("Janvier 2027 n'est pas encore commencé")
  await expect(main().getByRole('listitem')).toHaveCount(5)
  await button('Commencer janvier 2027').click()
  await expect(verdict()).toContainText(eur('560,00 €'))
  await page.keyboard.press('Alt+ArrowLeft')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Décembre 2026')
  await button('Clôturé, rouvrir').click()
  await expect(button('Ajouter une dépense')).toBeVisible()
})

test('corriger un mois passé ne change pas le suivant', async () => {
  await button('Modifier Internet').click()
  await dialog().getByLabel('Montant').fill('60')
  await dialog().getByRole('button', { name: 'Enregistrer' }).click()
  await button('Mois suivant').click()
  await expect(main().getByRole('row', { name: /Internet/ })).toContainText(eur('40,00 €'))
  await button('Supprimer Internet').click()
  await dialog().getByRole('button', { name: "Seulement ce mois-ci" }).click()
  await expect(main().getByRole('row', { name: /Internet/ })).toHaveCount(0)
  await button('Mois précédent').click()
  await expect(main().getByRole('row', { name: /Internet/ })).toContainText(eur('60,00 €'))
})

test('graphiques, vue d’ensemble, épargne', async () => {
  await page.getByRole('radio', { name: 'Graphiques' }).click()
  await expect(main().getByRole('img', { name: /Dépenses communes par catégorie/ })).toBeVisible()
  await expect(main().getByRole('row', { name: /Internet/ })).toContainText('60,00')
  await page.getByRole('radio', { name: 'Le mois' }).click()
  await button("Vue d'ensemble").click()
  await expect(main().getByRole('row', { name: /Janvier 2027/ })).toBeVisible()
  await button('Épargne').click()
  await button('Créer un objectif').click()
  await dialog().getByLabel('Nom').fill('Voyage')
  await dialog().getByLabel('Montant visé (€)').fill('1000')
  await dialog().getByRole('button', { name: "Créer l'objectif" }).click()
  await button('Mettre de côté').click()
  await dialog().getByLabel('Montant (€)').fill('250')
  await dialog().getByRole('button', { name: 'Mettre de côté' }).click()
  await expect(page.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '25')
})

test('recherche', async () => {
  await page.keyboard.press('Control+f')
  await page.getByRole('searchbox', { name: 'Rechercher' }).fill('salaire')
  await expect(main().getByRole('heading')).toHaveText('4 opérations')
  await main().getByRole('button', { name: 'Janvier 2027' }).first().click()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Janvier 2027')
})

test('réglages', async () => {
  await button('Réglages').click()
  await page.getByLabel('Personne 2').fill('Alex')
  await page.getByLabel('Personne 1').focus()
  await expect(page.getByText('Les deux prénoms doivent être différents.')).toBeVisible()
  await page.getByLabel('Personne 2').fill('Sacha')
  await page.getByLabel('Personne 1').focus()
  await expect(page.getByText('Prénoms enregistrés.')).toBeVisible()
  await page.getByRole('switch', { name: /Onglet Épargne/ }).click()
  await expect(button('Épargne')).toHaveCount(0)
  await page.getByRole('radio', { name: 'Sombre' }).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'sombre')
  await button('Supprimer Loyer').click()
  await expect(page.getByText(/déjà servi/).first()).toBeVisible()
  await button('Tout effacer').click()
  await dialog().getByRole('button', { name: 'Tout effacer' }).click()
  await expect(page.getByRole('heading', { name: 'Qui partage ce budget ?' })).toBeVisible()
})
