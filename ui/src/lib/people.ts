// Couleurs proposées pour les personnes, en thème clair puis sombre. Mêmes clés
// que PEOPLE_COLORS (crates/rendlargent-core/src/store.rs).
// main : barres et pastilles ; on : texte posé dessus ; band : bandeau (texte
// blanc) ; soft : onglet au repos. Contrastes vérifiés (4,3 au moins).
export interface Shade { main: string; on: string; band: string; soft: string }
export interface PersonColor { key: string; label: string; clair: Shade; sombre: Shade }

export const peopleColors: PersonColor[] = [
  { key: 'bleu', label: 'Bleu', clair: { main: '#1f77e0', on: '#ffffff', band: '#0158b2', soft: '#d4e5fb' }, sombre: { main: '#2e84ef', on: '#191919', band: '#004a99', soft: '#1e2c3f' } },
  { key: 'orange', label: 'Orange', clair: { main: '#fd7316', on: '#191919', band: '#b24402', soft: '#f8ddd0' }, sombre: { main: '#fd7316', on: '#191919', band: '#9c3a00', soft: '#3c251a' } },
  { key: 'vert', label: 'Vert', clair: { main: '#0e9a3f', on: '#191919', band: '#006e29', soft: '#d4ead6' }, sombre: { main: '#1ca045', on: '#191919', band: '#005e22', soft: '#1d3120' } },
  { key: 'violet', label: 'Violet', clair: { main: '#894ed6', on: '#ffffff', band: '#6a34ab', soft: '#e6def7' }, sombre: { main: '#9b61ea', on: '#191919', band: '#5c239b', soft: '#2e273c' } },
  { key: 'rose', label: 'Rose', clair: { main: '#e9609e', on: '#191919', band: '#ae1a69', soft: '#f7dae4' }, sombre: { main: '#e9609e', on: '#191919', band: '#9b015a', soft: '#3b232c' } },
  { key: 'rouge', label: 'Rouge', clair: { main: '#d72630', on: '#ffffff', band: '#a70119', soft: '#fadbd7' }, sombre: { main: '#ea3c3f', on: '#191919', band: '#8f0014', soft: '#3d2321' } },
  { key: 'turquoise', label: 'Turquoise', clair: { main: '#09a0a0', on: '#191919', band: '#006c6c', soft: '#c9ebea' }, sombre: { main: '#09a0a0', on: '#191919', band: '#055c5c', soft: '#0e3231' } },
  { key: 'jaune', label: 'Jaune', clair: { main: '#e8b10c', on: '#191919', band: '#896100', soft: '#ede2c9' }, sombre: { main: '#d5a209', on: '#191919', band: '#775300', soft: '#342a13' } },
  { key: 'indigo', label: 'Indigo', clair: { main: '#3947ba', on: '#ffffff', band: '#313da8', soft: '#dae2fb' }, sombre: { main: '#6279f1', on: '#191919', band: '#262d97', soft: '#242a3f' } },
  { key: 'olive', label: 'Olive', clair: { main: '#7f9110', on: '#191919', band: '#566200', soft: '#e0e7cd' }, sombre: { main: '#7f9110', on: '#191919', band: '#495400', soft: '#292e16' } },
  { key: 'brun', label: 'Brun', clair: { main: '#7a4b29', on: '#ffffff', band: '#693e26', soft: '#f6ddcd' }, sombre: { main: '#ac7957', on: '#191919', band: '#5a3118', soft: '#3b2617' } },
  { key: 'ardoise', label: 'Ardoise', clair: { main: '#566577', on: '#ffffff', band: '#465466', soft: '#d4e5fb' }, sombre: { main: '#78889b', on: '#191919', band: '#384658', soft: '#1f2c3d' } },
]

export const colorOf = (key: string) => peopleColors.find((c) => c.key === key) ?? peopleColors[0]
