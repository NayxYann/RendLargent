//! Budget fictif, pour découvrir l'application (`--demo`) et pour les captures.
//! N'écrit jamais dans les données de l'utilisateur : l'appelant fournit une
//! base à part.

use jiff::civil::Date;

use crate::Result;
use crate::model::*;
use crate::month::Month;
use crate::store::Store;

pub fn fill(s: &mut Store, today: Date) -> Result<()> {
    s.set_settings(Settings {
        ready: true,
        ..Default::default()
    })?;
    s.set_people(
        [("Alex", "bleu"), ("Camille", "orange")].map(|(n, c)| PersonInput {
            name: n.into(),
            color: c.into(),
        }),
    )?;
    let current = Month::of(today);
    let mut m = current;
    for _ in 0..7 {
        m = m.prev();
    }
    let first = m;
    s.create_month(m)?;
    let cat = |s: &Store, kind: CategoryKind, name: &str| -> Result<i64> {
        Ok(s.categories()?
            .iter()
            .find(|c| c.kind == kind && c.name == name)
            .map_or(1, |c| c.id))
    };
    type Line<'a> = (Kind, &'a str, &'a str, &'a str, u32, u8, bool);
    let fixed: [Line; 17] = [
        (Kind::Revenu, "Salaire", "Salaire Alex", "2000", 28, 1, true),
        (
            Kind::Revenu,
            "Salaire",
            "Salaire Camille",
            "1500",
            27,
            2,
            true,
        ),
        (Kind::Revenu, "APL", "APL", "112", 5, 1, true),
        (
            Kind::Revenu,
            "Prime d'activité",
            "Prime d'activité",
            "87,40",
            5,
            2,
            true,
        ),
        (Kind::Commune, "Loyer", "Loyer", "820", 3, 1, true),
        (
            Kind::Commune,
            "Électricité",
            "Électricité",
            "74,90",
            12,
            1,
            true,
        ),
        (Kind::Commune, "Gaz", "Gaz", "46", 12, 1, true),
        (Kind::Commune, "Eau", "Eau", "31,50", 15, 1, true),
        (
            Kind::Commune,
            "Internet",
            "Box internet",
            "29,99",
            8,
            2,
            true,
        ),
        (
            Kind::Commune,
            "Assurances",
            "Assurance habitation",
            "18,75",
            5,
            1,
            true,
        ),
        (
            Kind::Commune,
            "Abonnements communs",
            "Plateforme vidéo",
            "13,49",
            20,
            2,
            true,
        ),
        (
            Kind::Personnelle,
            "Téléphone",
            "Forfait mobile",
            "15,99",
            10,
            1,
            true,
        ),
        (
            Kind::Personnelle,
            "Danse",
            "Cours de danse",
            "42",
            6,
            1,
            true,
        ),
        (
            Kind::Personnelle,
            "Salle de sport",
            "Salle de sport",
            "29,90",
            4,
            1,
            true,
        ),
        (
            Kind::Personnelle,
            "Abonnements personnels",
            "Musique",
            "11,99",
            18,
            1,
            true,
        ),
        (
            Kind::Personnelle,
            "Téléphone",
            "Forfait mobile",
            "12,99",
            9,
            2,
            true,
        ),
        (
            Kind::Personnelle,
            "Loisirs et sorties",
            "Piscine",
            "24",
            7,
            2,
            true,
        ),
    ];
    let add = |s: &mut Store, m: Month, l: &Line| -> Result<()> {
        let category = cat(s, l.0.category_kind(), l.1)?;
        s.save_op(OpInput {
            month: Some(m.to_string()),
            kind: Some(l.0),
            category_id: Some(category),
            name: Some(l.2.into()),
            amount: Some(l.3.into()),
            date: Some(m.day(l.4).to_string()),
            person: Some(l.5),
            recurring: Some(l.6),
            ..Default::default()
        })?;
        Ok(())
    };
    for l in &fixed {
        add(s, first, l)?;
    }
    let groceries = [
        "318,20", "296,75", "342,10", "281,60", "330,45", "305,90", "327,15", "212,40",
    ];
    let outings = [
        "64,50", "92", "118,30", "175", "58,20", "81,40", "69,90", "47,50",
    ];
    let power = [
        "52,10", "46,80", "41,30", "39,90", "48,60", "61,20", "74,90", "88,40",
    ];
    for i in 0..8 {
        if i > 0 {
            s.create_month(m)?;
        }
        add(
            s,
            m,
            &(
                Kind::Commune,
                "Courses",
                "Courses",
                groceries[i],
                14,
                if i % 3 == 1 { 2 } else { 1 },
                false,
            ),
        )?;
        add(
            s,
            m,
            &(
                Kind::Personnelle,
                "Loisirs et sorties",
                "Restaurants et sorties",
                outings[i],
                21,
                1,
                false,
            ),
        )?;
        for o in s.ops(m)? {
            if o.name == "Électricité" {
                s.save_op(OpInput {
                    id: Some(o.id),
                    amount: Some(power[i].into()),
                    ..Default::default()
                })?;
            }
            if o.name == "Salaire Camille" && (i == 2 || i == 5) {
                s.save_op(OpInput {
                    id: Some(o.id),
                    amount: Some("1640".into()),
                    ..Default::default()
                })?;
            } else if o.name == "Salaire Camille" {
                s.save_op(OpInput {
                    id: Some(o.id),
                    amount: Some("1500".into()),
                    ..Default::default()
                })?;
            }
        }
        if i == 4 {
            add(
                s,
                m,
                &(
                    Kind::RevenuPerso,
                    "Primes",
                    "Vente vélo",
                    "140",
                    16,
                    1,
                    false,
                ),
            )?;
        }
        if m != current {
            let r = s.month_view(m)?.couple.remaining;
            if r != 0 && i != 6 {
                s.add_transfer(TransferInput {
                    month: m.to_string(),
                    from: if r > 0 { 2 } else { 1 },
                    amount: crate::money::plain(r.abs()),
                    date: m.day(28).to_string(),
                })?;
                s.set_closed(m, i < 5)?;
            }
        }
        m = m.next();
    }
    let trip = s.save_goal(GoalInput {
        name: "Voyage au Portugal".into(),
        owner: 0,
        target: "2400".into(),
        deadline: current
            .next()
            .next()
            .next()
            .next()
            .next()
            .next()
            .day(30)
            .to_string(),
        ..Default::default()
    })?;
    let mine = s.save_goal(GoalInput {
        name: "Fonds de précaution".into(),
        owner: 1,
        target: "3000".into(),
        initial: "850".into(),
        ..Default::default()
    })?;
    for m in [current.prev(), current] {
        for (goal_id, person, amount) in [
            (trip.id, 1, "150"),
            (trip.id, 2, "110"),
            (mine.id, 1, "100"),
        ] {
            s.add_saving(SavingInput {
                goal_id,
                month: m.to_string(),
                person,
                amount: amount.into(),
                date: m.day(2).to_string(),
                ..Default::default()
            })?;
        }
    }
    Ok(())
}
