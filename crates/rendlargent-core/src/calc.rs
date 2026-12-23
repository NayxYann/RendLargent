//! Les calculs d'argent. Fonctions pures, en centimes entiers.
//!
//! Règles :
//! - la répartition est proportionnelle aux revenus **retenus** ;
//! - l'arrondi se fait une seule fois, sur le total : la part de la personne 1
//!   est arrondie au centime le plus proche et la personne 2 prend le reste, si
//!   bien que la somme des parts est toujours exactement le total ;
//! - une régularisation (virement entre les deux) n'est ni un revenu ni une
//!   dépense : elle ne fait que baisser ce qui reste dû.

use serde::Serialize;

/// Partage de `total` au prorata de `incomes`. Sans aucun revenu retenu, le
/// prorata n'existe pas : moitié-moitié, à titre provisoire (`true`).
pub fn split(total: i64, incomes: [i64; 2]) -> ([i64; 2], bool) {
    let (weights, provisional) = weights(incomes);
    let sum = weights[0] as i128 + weights[1] as i128;
    let first = (2 * total as i128 * weights[0] as i128 + sum) / (2 * sum);
    let first = first as i64;
    ([first, total - first], provisional)
}

fn weights(incomes: [i64; 2]) -> ([i64; 2], bool) {
    if incomes[0] + incomes[1] > 0 {
        (incomes, false)
    } else {
        ([1, 1], true)
    }
}

/// Pourcentages en centièmes (57,14 % → 5714) ; leur somme fait toujours 10 000.
pub fn percents(incomes: [i64; 2]) -> [i64; 2] {
    split(10_000, incomes).0
}

/// Résultat du mois pour le couple. Les tableaux sont `[personne 1, personne 2]`.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Couple {
    /// Tous les revenus saisis dans le budget couple.
    pub income: [i64; 2],
    /// Ceux retenus pour la répartition.
    pub counted: [i64; 2],
    /// Total des dépenses communes.
    pub total: i64,
    /// Répartition en centièmes de pour cent.
    pub percent: [i64; 2],
    /// Vrai quand aucun revenu n'est retenu (moitié-moitié provisoire).
    pub provisional: bool,
    /// Part théorique de chacun.
    pub share: [i64; 2],
    /// Dépenses communes réellement réglées par chacun.
    pub paid: [i64; 2],
    /// Avant virements. Positif : la personne 2 doit à la personne 1.
    pub balance: i64,
    /// Virements déjà faits par chacun vers l'autre.
    pub transferred: [i64; 2],
    /// Après virements. Positif : la personne 2 doit encore à la personne 1.
    pub remaining: i64,
}

pub fn couple(
    income: [i64; 2],
    counted: [i64; 2],
    paid: [i64; 2],
    transferred: [i64; 2],
) -> Couple {
    let total = paid[0] + paid[1];
    let (share, provisional) = split(total, counted);
    // Ce que la personne 1 a avancé au-delà de sa part = ce que la 2 lui doit.
    let balance = paid[0] - share[0];
    Couple {
        income,
        counted,
        total,
        percent: percents(counted),
        provisional,
        share,
        paid,
        balance,
        transferred,
        remaining: balance - transferred[1] + transferred[0],
    }
}

/// Résultat du mois pour une personne.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Personal {
    /// Revenus repris du budget couple.
    pub income_shared: i64,
    /// Revenus saisis seulement dans le budget personnel.
    pub income_own: i64,
    pub income: i64,
    /// Participation : la part théorique, quel que soit le compte débité.
    pub share: i64,
    /// Dépenses personnelles.
    pub expenses: i64,
    /// Revenus − participation − dépenses personnelles.
    pub rest: i64,
    /// Dépenses communes sorties de son compte (pour l'explication).
    pub paid_common: i64,
    /// Ce que la régularisation complète lui rapporte (+) ou lui coûte (−).
    pub settlement: i64,
    /// Épargne du mois (n'entre pas dans le reste disponible).
    pub saved: i64,
}

pub fn personal(
    index: usize,
    couple: &Couple,
    income_shared: i64,
    income_own: i64,
    expenses: i64,
    saved: i64,
) -> Personal {
    let income = income_shared + income_own;
    let share = couple.share[index];
    Personal {
        income_shared,
        income_own,
        income,
        share,
        expenses,
        rest: income - share - expenses,
        paid_common: couple.paid[index],
        settlement: couple.paid[index] - share,
        saved,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exemple_du_cahier_des_charges() {
        let c = couple(
            [200_000, 150_000],
            [200_000, 150_000],
            [136_000, 4_000],
            [0, 0],
        );
        assert_eq!(c.percent, [5714, 4286]);
        assert_eq!(c.share, [80_000, 60_000]);
        assert_eq!(c.balance, 56_000);
        assert_eq!(c.remaining, 56_000);
        let p = personal(0, &c, 200_000, 0, 20_000, 0);
        assert_eq!(p.rest, 100_000);
    }

    #[test]
    fn cas_inverse() {
        let c = couple(
            [200_000, 150_000],
            [200_000, 150_000],
            [40_000, 100_000],
            [0, 0],
        );
        assert_eq!(c.balance, -40_000, "la personne 1 doit 400 €");
    }

    #[test]
    fn un_virement_solde_sans_changer_les_depenses() {
        let c = couple(
            [200_000, 150_000],
            [200_000, 150_000],
            [136_000, 4_000],
            [0, 56_000],
        );
        assert_eq!(c.remaining, 0);
        assert_eq!(c.total, 140_000);
        assert_eq!(c.share, [80_000, 60_000]);
        // Virement trop élevé : le sens s'inverse.
        let c = couple(
            [200_000, 150_000],
            [200_000, 150_000],
            [136_000, 4_000],
            [0, 60_000],
        );
        assert_eq!(c.remaining, -4_000);
    }

    #[test]
    fn sans_revenu_retenu() {
        let (s, provisional) = split(1001, [0, 0]);
        assert!(provisional);
        assert_eq!(s, [501, 500]);
        assert_eq!(split(1000, [0, 5]).0, [0, 1000]);
        assert_eq!(split(0, [10, 20]).0, [0, 0]);
    }

    /// Des dizaines de milliers de cas : jamais un centime perdu, et le reste
    /// disponible est le même quel que soit le compte débité.
    #[test]
    fn invariants_au_centime() {
        let mut seed = 0x2545_F491_4F6C_DD1D_u64;
        let mut next = |max: i64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % (max as u64 + 1)) as i64
        };
        for _ in 0..50_000 {
            let inc = [next(900_000), next(900_000)];
            let paid = [next(400_000), next(400_000)];
            let c = couple(inc, inc, paid, [0, 0]);
            assert_eq!(c.share[0] + c.share[1], c.total);
            assert_eq!(c.percent[0] + c.percent[1], 10_000);
            assert!(c.share[0] >= 0 && c.share[1] >= 0);
            assert_eq!(
                c.balance,
                c.share[1] - c.paid[1],
                "les deux points de vue s'accordent"
            );
            if !c.provisional {
                // Écart à la part exacte : un demi-centime au plus.
                let s = (inc[0] + inc[1]) as i128;
                let gap = (c.share[0] as i128 * s - c.total as i128 * inc[0] as i128).abs();
                assert!(2 * gap <= s);
            }
            let other = couple(inc, inc, [paid[1], paid[0]], [0, 0]);
            for (i, income) in inc.into_iter().enumerate() {
                let a = personal(i, &c, income, 0, 1234, 0);
                let b = personal(i, &other, income, 0, 1234, 0);
                assert_eq!(a.rest, b.rest, "peu importe qui a payé");
                // Vu du compte bancaire : payé, puis régularisé. Même résultat.
                assert_eq!(a.income - a.paid_common - a.expenses + a.settlement, a.rest);
            }
        }
    }

    #[test]
    fn grands_montants_sans_depassement() {
        let big = crate::money::MAX * 1000;
        let (s, _) = split(big, [big, big - 1]);
        assert_eq!(s[0] + s[1], big);
    }
}
