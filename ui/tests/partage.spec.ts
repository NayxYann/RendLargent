import { expect, test, type Browser, type Page } from '@playwright/test'

// Deux ordinateurs, un dossier : tout se passe à l'écran, comme pour de vrai.
test.describe.configure({ mode: 'serial' })

const eur = (s: string) => s.replaceAll(' ', '\u00a0')
let alex: Page
let camille: Page
const problems: string[] = []

/** Une page reliée à son propre moteur. */
async function computer(browser: Browser, port: number) {
  const page = await (await browser.newContext()).newPage()
  page.on('pageerror', (e) => problems.push(String(e)))
  await page.route('**/api/*', async (route) => {
    const url = new URL(route.request().url())
    await route.fulfill({ response: await route.fetch({ url: `http://127.0.0.1:${port}${url.pathname}` }) })
  })
  await page.goto('/')
  return page
}
const button = (p: Page, name: string | RegExp) => p.getByRole('button', { name, exact: true })
const verdict = (p: Page) => p.locator('header .big')
/** Revenir sur la fenêtre : les saisies de l'autre arrivent. */
const look = async (p: Page) => {
  await p.evaluate(() => window.dispatchEvent(new Event('focus')))
  await p.waitForTimeout(250)
  await p.evaluate(() => window.dispatchEvent(new Event('focus')))
}

test.beforeAll(async ({ browser }) => {
  alex = await computer(browser, 4181)
  camille = await computer(browser, 4182)
})
test.afterAll(() => expect(problems).toEqual([]))

test('Alex crée son budget puis le partage', async () => {
  await alex.getByLabel('Prénom de la personne 1').fill('Alex')
  await alex.getByLabel('Prénom de la personne 2').fill('Camille')
  await button(alex, 'Commencer').click()
  await expect(verdict(alex)).toBeVisible()
  await expect(alex.getByText('Enregistré', { exact: true })).toBeVisible()
  await alex.evaluate(async () => {
    const call = async (cmd: string, args: unknown = {}) => (await fetch(`/api/${cmd}`, { method: 'POST', body: JSON.stringify(args) })).json()
    const { categories } = await call('boot')
    for (const [kind, name, amount, person] of [['revenu', 'Salaire', '2000', 1], ['revenu', 'Salaire', '1500', 2], ['commune', 'Loyer', '1400', 1]] as const) {
      const categoryId = categories.find((c: { kind: string; name: string }) => c.kind === kind && c.name === name).id
      await call('op_save', { month: '2026-12', kind, categoryId, amount, date: '2026-12-01', person, recurring: true })
    }
    window.dispatchEvent(new Event('focus'))
  })
  await expect(verdict(alex)).toHaveText(eur('Camille doit 600,00 € à Alex'))
  await button(alex, 'Réglages').click()
  await button(alex, 'Partage').click()
  await button(alex, 'Partager ce budget').click()
  await expect(alex.locator('code')).toHaveText(/^\w{4}-\w{4}-\w{4}-\w{4}$/)
})

test('Camille rejoint depuis le premier écran', async () => {
  await button(camille, 'Rejoindre un budget partagé').click()
  await button(camille, 'Choisir').click()
  await camille.getByLabel('Code du partage').fill('AAAA-AAAA-AAAA-AAAA')
  await button(camille, 'Continuer').click()
  await expect(camille.getByText("Ce n'est pas le code de ce partage.")).toBeVisible()
  await camille.getByLabel('Code du partage').fill((await alex.locator('code').innerText()).toLowerCase())
  await button(camille, 'Continuer').click()
  await camille.getByRole('radio', { name: 'Camille' }).click()
  await button(camille, 'Rejoindre ce budget').click()
  await expect(verdict(camille)).toHaveText(eur('Camille doit 600,00 € à Alex'))
  await expect(button(camille, 'Session de Camille')).toBeVisible()
})

test('les saisies passent dans les deux sens', async () => {
  await camille.keyboard.press('Control+n')
  const d = camille.getByRole('dialog')
  await d.getByLabel('Montant').fill('70')
  await d.locator('select').selectOption({ label: 'Courses' })
  await d.getByRole('button', { name: 'Ajouter', exact: true }).click()
  await expect(verdict(camille)).toContainText(eur('560,00 €'))
  // Rien ne part sans le demander.
  await button(alex, 'Budget couple').click()
  await look(alex)
  await expect(verdict(alex)).toContainText(eur('600,00 €'))
  await button(camille, 'Envoyer').click()
  await expect(camille.getByText('À jour', { exact: true })).toBeVisible()
  await look(alex)
  await expect(verdict(alex)).toContainText(eur('560,00 €'))
  await expect(alex.getByRole('row', { name: /Courses/ })).toContainText('Camille')
})

test('budget personnel privé et mot de passe', async () => {
  await button(camille, 'Budget personnel').click()
  await button(camille, 'Ajouter une dépense').first().click()
  const d = camille.getByRole('dialog')
  await d.getByLabel('Montant').fill('33')
  await d.locator('select').selectOption({ label: 'Danse' })
  await d.getByRole('button', { name: 'Ajouter', exact: true }).click()
  await expect(button(camille, 'Envoyer')).toBeVisible()
  await camille.keyboard.press('Control+s')
  await expect(camille.getByText('À jour', { exact: true })).toBeVisible()
  await button(alex, 'Budget personnel').click()
  await alex.getByRole('radio', { name: 'Camille' }).click()
  await look(alex)
  await expect(alex.getByRole('row', { name: /Danse/ })).toBeVisible()

  await button(camille, 'Réglages').click()
  await camille.getByRole('switch', { name: /Garder mon budget personnel/ }).click()
  await expect(camille.getByRole('switch', { name: /Garder mon budget personnel/ })).toBeChecked()
  await button(camille, 'Mettre un mot de passe').click()
  await camille.getByLabel('Nouveau mot de passe').fill('danse')
  await camille.getByLabel('Le même, encore une fois').fill('danse')
  await button(camille, 'Enregistrer').click()
  await expect(camille.getByText('Votre code de secours')).toBeVisible()
  await look(alex)
  await expect(alex.getByText('Camille garde son budget personnel privé.')).toBeVisible()
  await expect(alex.getByRole('row', { name: /Danse/ })).toHaveCount(0)
})

test('ouvrir une session', async () => {
  await button(camille, 'Session de Camille').click()
  await button(camille, 'Fermer la session').click()
  await camille.reload()
  await expect(camille.getByRole('heading', { name: 'Qui êtes-vous ?' })).toBeVisible()
  // La personne habituelle est déjà choisie : on tape directement.
  await expect(camille.getByLabel('Mot de passe de Camille')).toBeFocused()
  await camille.keyboard.type('non')
  await camille.keyboard.press('Enter')
  await expect(camille.getByText("Ce n'est pas le bon mot de passe.")).toBeVisible()
  // Après un clic sur un autre profil puis le sien, le curseur est encore prêt.
  await camille.getByLabel('Mot de passe de Camille').fill('')
  await button(camille, 'Camille').click()
  await expect(camille.getByLabel('Mot de passe de Camille')).toBeFocused()
  await camille.keyboard.type('danse')
  await camille.keyboard.press('Enter')
  await expect(verdict(camille)).toContainText(eur('560,00 €'))
  await button(alex, "Session d'Alex").click()
  await expect(button(alex, 'Passer à Camille')).toBeVisible()
  await alex.keyboard.press('Escape')
})

test('arrêter le partage garde les données', async () => {
  await button(alex, 'Réglages').click()
  await button(alex, 'Partage').click()
  await expect(alex.getByText('celui de Camille')).toBeVisible()
  await button(alex, 'Arrêter le partage').click()
  await alex.getByRole('dialog').getByRole('button', { name: 'Arrêter le partage' }).click()
  await expect(button(alex, 'Partager ce budget')).toBeVisible()
  await button(alex, 'Budget couple').click()
  await expect(verdict(alex)).toContainText(eur('560,00 €'))
})
