//! Types de référence (cahier des charges, « Structures de données »).

use serde::{Deserialize, Serialize};
use smallvec::SmallVec;

use crate::counts::SparseCounts;

/// Identifiant de concept. `0..=255` sont réservés aux atomes. Jamais réutilisé.
pub type ConceptId = u32;
pub type Tick = u64;
pub type ProcId = u32;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Kind {
    /// Un octet.
    Atom,
    /// Concaténation ordonnée de deux concepts (A·B).
    Chunk,
    /// Contexte de prédiction : suite de 1 à MAXN concepts.
    Context,
    /// Abstraction : regroupe des concepts au comportement proche.
    Class,
    /// Contexte ou chunk dont au moins un élément est une Class.
    Template,
    /// Procédure exécutable par la VM.
    Proc,
    /// But courant pendant le raisonnement.
    Goal,
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Rel {
    IsA,
    PartOf,
    Precedes,
    Predicts,
    Causes,
    ExecutesAs,
    SameAs,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Link {
    pub target: ConceptId,
    pub rel: Rel,
    pub w: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Stats {
    pub born: Tick,
    pub last_used: Tick,
    pub uses: u32,
    /// Moyenne glissante de -log2 p quand ce concept prédit.
    pub surprise_ema: f32,
    /// Crédit accumulé, dans [-1, 1].
    pub value: f32,
    /// Non oubliable (voir Oubli).
    pub protected: bool,
}

pub type Parts = SmallVec<[ConceptId; 4]>;
pub type Emb = [i8; 64];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Concept {
    pub id: ConceptId,
    pub kind: Kind,
    /// Composition (vide pour Atom).
    pub parts: Parts,
    /// Prédictions : concept suivant -> compte.
    pub next: SparseCounts,
    /// Voisin de gauche -> compte (Apprentissage § 4 ; présent sur tous les concepts, voir D-002).
    pub prev: SparseCounts,
    pub links: SmallVec<[Link; 8]>,
    /// Vecteur de similarité quantifié (valeur × 127, coupée à [-1 ; 1]).
    #[serde(with = "emb_serde")]
    pub emb: Emb,
    pub stats: Stats,
    /// Seulement pour Kind::Proc.
    pub proc_id: Option<ProcId>,
}

impl Concept {
    pub fn new(id: ConceptId, kind: Kind, parts: Parts, emb: Emb, born: Tick) -> Self {
        Self {
            id,
            kind,
            parts,
            next: SparseCounts::default(),
            prev: SparseCounts::default(),
            links: SmallVec::new(),
            emb,
            stats: Stats {
                born,
                last_used: born,
                ..Stats::default()
            },
            proc_id: None,
        }
    }
}

/// Quantification f32 -> i8 du vecteur `emb` : valeur coupée à [-1 ; 1], puis × échelle.
pub fn quantize(x: f32, scale: f32) -> i8 {
    (x.clamp(-1.0, 1.0) * scale).round() as i8
}

/// Signal de l'environnement (« Attribution du mérite » § 1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Outcome {
    /// Dans [-1 ; 1].
    pub r: f32,
    pub wrong: Vec<OutputPos>,
    pub right: Vec<OutputPos>,
}

pub type OutputPos = u32;

/// serde ne dérive pas les tableaux de plus de 32 éléments.
mod emb_serde {
    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(v: &super::Emb, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(v.iter().map(|&x| x as u8))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<super::Emb, D::Error> {
        let raw: Vec<u8> = Deserialize::deserialize(d)?;
        let arr: [u8; 64] = raw
            .try_into()
            .map_err(|v: Vec<u8>| D::Error::invalid_length(v.len(), &"64 octets"))?;
        Ok(arr.map(|x| x as i8))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quantize_matches_spec() {
        // valeur × 127, coupée à [-1 ; 1]
        assert_eq!(quantize(0.1, 127.0), 13); // 12.7 arrondi
        assert_eq!(quantize(-0.1, 127.0), -13);
        assert_eq!(quantize(2.0, 127.0), 127);
        assert_eq!(quantize(-5.0, 127.0), -127);
    }
}
