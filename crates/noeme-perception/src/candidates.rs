//! Table bornée des chunks candidats (Perception § 4.3) : compte d'occurrences par
//! couple (A, B), éviction du moins récemment vu quand la table est pleine.

use std::collections::BTreeMap;

use hashbrown::HashMap;
use noeme_core::ConceptId;
use serde::{Deserialize, Serialize};

pub type Pair = (ConceptId, ConceptId);

#[derive(Clone, Debug, Default)]
pub struct Candidates {
    /// couple -> (compte, estampille du dernier passage)
    map: HashMap<Pair, (u32, u64)>,
    /// estampille -> couple : l'ordre LRU, sans parcours de la table de hachage.
    order: BTreeMap<u64, Pair>,
    stamp: u64,
    evicted: u64,
}

/// Forme sérialisée, triée par estampille.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CandidatesImage {
    entries: Vec<(u64, Pair, u32)>,
    stamp: u64,
    evicted: u64,
}

impl Candidates {
    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    pub fn evicted(&self) -> u64 {
        self.evicted
    }

    pub fn count(&self, pair: Pair) -> u32 {
        self.map.get(&pair).map_or(0, |e| e.0)
    }

    /// Compte une occurrence de `pair` et renvoie son nouveau compte.
    pub fn bump(&mut self, pair: Pair, cap: usize) -> u32 {
        self.stamp += 1;
        let stamp = self.stamp;
        if let Some(e) = self.map.get_mut(&pair) {
            self.order.remove(&e.1);
            e.0 += 1;
            e.1 = stamp;
            self.order.insert(stamp, pair);
            return e.0;
        }
        if self.map.len() >= cap
            && let Some((_, old)) = self.order.pop_first()
        {
            self.map.remove(&old);
            self.evicted += 1;
        }
        self.map.insert(pair, (1, stamp));
        self.order.insert(stamp, pair);
        1
    }

    pub fn remove(&mut self, pair: Pair) {
        if let Some((_, s)) = self.map.remove(&pair) {
            self.order.remove(&s);
        }
    }

    pub fn image(&self) -> CandidatesImage {
        CandidatesImage {
            entries: self
                .order
                .iter()
                .map(|(&s, &p)| (s, p, self.map[&p].0))
                .collect(),
            stamp: self.stamp,
            evicted: self.evicted,
        }
    }

    pub fn from_image(img: CandidatesImage) -> Self {
        let mut c = Self {
            stamp: img.stamp,
            evicted: img.evicted,
            ..Self::default()
        };
        for (s, p, n) in img.entries {
            c.map.insert(p, (n, s));
            c.order.insert(s, p);
        }
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_and_lru_eviction() {
        let mut c = Candidates::default();
        assert_eq!(c.bump((1, 2), 2), 1);
        assert_eq!(c.bump((3, 4), 2), 1);
        assert_eq!(c.bump((1, 2), 2), 2); // (1,2) redevient le plus récent
        assert_eq!(c.bump((5, 6), 2), 1); // plein : (3,4) est évincé
        assert_eq!(c.count((3, 4)), 0);
        assert_eq!(c.count((1, 2)), 2);
        assert_eq!(c.len(), 2);
        assert_eq!(c.evicted(), 1);
        c.remove((1, 2));
        assert_eq!(c.len(), 1);
    }

    #[test]
    fn image_roundtrip() {
        let mut c = Candidates::default();
        for p in [(1, 2), (3, 4), (1, 2), (9, 9)] {
            c.bump(p, 10);
        }
        let img = c.image();
        assert_eq!(Candidates::from_image(img.clone()).image(), img);
    }
}
