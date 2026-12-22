//! Cœur de RendLargent, sans interface : tout ce qui touche à l'argent est ici,
//! et tout y est testé.
//!
//! - [`money`] : montants en centimes entiers, lecture de « 1 234,56 € ».
//! - [`calc`] : répartition, régularisation, reste disponible (fonctions pures).
//! - [`store`] : base SQLite locale, mois, opérations, récurrences.
//! - [`journal`] : historique des modifications, annuler et rétablir.
//! - [`backup`] : sauvegardes, restauration, export tableur.
//! - [`api`] : porte d'entrée unique de l'interface.
//! - [`update`] : mises à jour depuis les Releases GitHub.

pub mod api;
pub mod backup;
pub mod calc;
pub mod demo;
pub mod error;
pub mod journal;
pub mod model;
pub mod money;
pub mod month;
pub mod paths;
pub mod store;
pub mod update;

pub use error::{Error, Result};

/// Version de l'application (celle du workspace).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
