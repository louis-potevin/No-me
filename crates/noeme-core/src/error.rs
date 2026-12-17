use thiserror::Error;

use crate::types::{ConceptId, Kind};

#[derive(Debug, Error)]
pub enum Error {
    #[error("configuration invalide : {0}")]
    Config(String),
    #[error("lecture de la configuration impossible : {0}")]
    ConfigIo(#[from] std::io::Error),
    #[error("configuration TOML illisible : {0}")]
    ConfigParse(#[from] toml::de::Error),
    #[error("{kind:?} avec {len} parties : arité invalide")]
    BadArity { kind: Kind, len: usize },
    #[error("partie inconnue {0}")]
    UnknownPart(ConceptId),
    #[error("concept inconnu {0}")]
    UnknownConcept(ConceptId),
    #[error("les atomes 0..=255 ne peuvent être ni créés ni archivés")]
    AtomReserved,
}

pub type Result<T> = std::result::Result<T, Error>;
