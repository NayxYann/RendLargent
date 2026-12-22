//! Un mois de budget (« 2026-12 ») et les dates qui lui appartiennent.

use std::fmt;
use std::str::FromStr;

use jiff::civil::Date;

use crate::Error;

const NAMES: [&str; 12] = [
    "janvier",
    "février",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "août",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Month {
    year: i32,
    month: u32,
}

impl Month {
    pub fn new(year: i32, month: u32) -> Option<Self> {
        ((2000..=2100).contains(&year) && (1..=12).contains(&month)).then_some(Self { year, month })
    }

    pub fn of(date: Date) -> Self {
        Self {
            year: date.year().into(),
            month: date.month().unsigned_abs().into(),
        }
    }

    fn index(self) -> i32 {
        self.year * 12 + self.month as i32 - 1
    }

    fn from_index(i: i32) -> Self {
        Self {
            year: i.div_euclid(12),
            month: i.rem_euclid(12) as u32 + 1,
        }
    }

    pub fn next(self) -> Self {
        Self::from_index(self.index() + 1)
    }

    pub fn prev(self) -> Self {
        Self::from_index(self.index() - 1)
    }

    /// Nombre de mois de `self` jusqu'à `other`.
    pub fn until(self, other: Self) -> i32 {
        other.index() - self.index()
    }

    fn first(self) -> Date {
        // Année et mois sont bornés par `new` : la date existe toujours.
        Date::new(self.year as i16, self.month as i8, 1).unwrap_or(Date::ZERO)
    }

    pub fn days(self) -> u32 {
        self.first().days_in_month().unsigned_abs().into()
    }

    /// Le jour demandé, ramené au dernier jour du mois s'il n'existe pas.
    pub fn day(self, day: u32) -> Date {
        let day = day.clamp(1, self.days()) as i8;
        self.first().with().day(day).build().unwrap_or(self.first())
    }

    /// « décembre 2026 »
    pub fn label(self) -> String {
        format!("{} {}", NAMES[self.month as usize - 1], self.year)
    }
}

impl fmt::Display for Month {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}", self.year, self.month)
    }
}

impl FromStr for Month {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Error> {
        let parse = || {
            let (y, m) = s.split_once('-')?;
            if y.len() != 4 || m.len() != 2 {
                return None;
            }
            Month::new(y.parse().ok()?, m.parse().ok()?)
        };
        parse().ok_or_else(|| Error::refused("Mois inconnu."))
    }
}

/// Date au format « 2026-12-22 », de l'an 2000 à 2100.
pub fn parse_date(text: &str) -> Result<Date, String> {
    Date::strptime("%Y-%m-%d", text.trim())
        .ok()
        .filter(|d| (2000..=2100).contains(&d.year()))
        .ok_or_else(|| "Indiquez une date valide.".to_string())
}

/// Date d'une opération : elle doit appartenir au mois affiché.
pub fn date_in(month: Month, text: &str) -> Result<Date, String> {
    let d = parse_date(text)?;
    if Month::of(d) != month {
        return Err(format!(
            "La date doit être en {}. Pour un autre mois, changez d'abord de mois.",
            month.label()
        ));
    }
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suite_des_mois() {
        let d: Month = "2026-12".parse().unwrap();
        assert_eq!(d.next().to_string(), "2027-01");
        assert_eq!(d.next().prev(), d);
        assert_eq!(d.label(), "décembre 2026");
        assert_eq!(d.until("2027-03".parse().unwrap()), 3);
    }

    #[test]
    fn jours_du_mois() {
        let f: Month = "2028-02".parse().unwrap();
        assert_eq!(f.days(), 29);
        assert_eq!(f.day(31).to_string(), "2028-02-29");
        assert!("2026-13".parse::<Month>().is_err());
        assert!("26-1".parse::<Month>().is_err());
    }

    #[test]
    fn date_hors_du_mois() {
        let m: Month = "2026-02".parse().unwrap();
        assert!(date_in(m, "2026-02-28").is_ok());
        assert!(date_in(m, "2026-02-30").is_err());
        assert!(
            date_in(m, "2026-03-01")
                .unwrap_err()
                .contains("février 2026")
        );
    }
}
