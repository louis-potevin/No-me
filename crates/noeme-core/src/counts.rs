//! `SparseCounts` : comptes creux triés par compte décroissant.
//!
//! Règles d'intégrité (« Structures de données ») :
//! - au plus `max_next` entrées ; au-delà, l'entrée la plus faible est retirée
//!   et son compte reste dans `total` (masse « autre ») ;
//! - quand un compte dépasse `count_cap`, tous les comptes sont divisés par 2,
//!   arrondi supérieur.
//!
//! Ordre : compte décroissant ; à compte égal, l'entrée arrivée la première à ce compte
//! reste devant (D-011). L'ordre ne dépend donc jamais de la valeur des identifiants :
//! renommer les symboles par une bijection donne exactement les mêmes décisions.

use serde::{Deserialize, Serialize};
use smallvec::SmallVec;

use crate::types::ConceptId;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SparseCounts {
    pub items: SmallVec<[(ConceptId, u32); 8]>,
    pub total: u32,
}

impl SparseCounts {
    /// Compte de `x` (0 s'il n'a pas d'entrée).
    pub fn get(&self, x: ConceptId) -> u32 {
        self.items
            .iter()
            .find(|(id, _)| *id == x)
            .map_or(0, |(_, n)| *n)
    }

    /// Nombre de symboles distincts gardés (T(c) dans Witten-Bell).
    pub fn distinct(&self) -> u32 {
        self.items.len() as u32
    }

    /// Masse « autre » : comptes des entrées retirées.
    pub fn other(&self) -> u32 {
        self.total - self.items.iter().map(|(_, n)| *n).sum::<u32>()
    }

    /// Ajoute une observation de `x`.
    pub fn observe(&mut self, x: ConceptId, max_next: usize, count_cap: u32) {
        self.total += 1;
        let pos = match self.items.iter().position(|(id, _)| *id == x) {
            Some(p) => {
                self.items[p].1 += 1;
                p
            }
            None => {
                self.items.push((x, 1));
                self.items.len() - 1
            }
        };
        self.bubble_up(pos);
        if self.items.len() > max_next {
            // Le dernier est le plus faible : compte minimal, arrivé le dernier à égalité.
            self.items.pop();
        }
        if self.items.first().is_some_and(|(_, n)| *n > count_cap) {
            self.halve();
        }
    }

    /// Divise tous les comptes par 2 (arrondi supérieur), masse « autre » comprise (D-003).
    pub fn halve(&mut self) {
        let other = self.other();
        for (_, n) in self.items.iter_mut() {
            *n = n.div_ceil(2);
        }
        // ceil(x/2) est croissante : l'ordre décroissant est conservé tel quel.
        self.total = self.items.iter().map(|(_, n)| *n).sum::<u32>() + other.div_ceil(2);
    }

    /// Remonte l'entrée `i` tant qu'elle dépasse strictement sa voisine de devant.
    fn bubble_up(&mut self, mut i: usize) {
        while i > 0 && self.items[i].1 > self.items[i - 1].1 {
            self.items.swap(i, i - 1);
            i -= 1;
        }
    }

    pub fn is_sorted(&self) -> bool {
        self.items.windows(2).all(|w| w[0].1 >= w[1].1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn counts_and_order() {
        let mut c = SparseCounts::default();
        for x in [5, 3, 5, 7, 3, 5] {
            c.observe(x, 64, 65_535);
        }
        assert_eq!(c.items.as_slice(), &[(5, 3), (3, 2), (7, 1)]);
        assert_eq!(c.total, 6);
        assert_eq!(c.distinct(), 3);
        assert_eq!(c.other(), 0);
    }

    #[test]
    fn ties_keep_arrival_order_not_id_order() {
        let mut c = SparseCounts::default();
        for x in [9, 2, 7] {
            c.observe(x, 64, 65_535);
        }
        assert_eq!(c.items.as_slice(), &[(9, 1), (2, 1), (7, 1)]);
        c.observe(7, 64, 65_535);
        c.observe(2, 64, 65_535);
        // 7 a atteint 2 avant 2 : il reste devant.
        assert_eq!(c.items.as_slice(), &[(7, 2), (2, 2), (9, 1)]);
    }

    #[test]
    fn eviction_keeps_mass_in_total() {
        // max_next = 2 : a=2, b=1, puis c=1 → c (arrivé le dernier à égalité) est retiré.
        let mut c = SparseCounts::default();
        for x in [1, 1, 2, 3] {
            c.observe(x, 2, 65_535);
        }
        assert_eq!(c.items.as_slice(), &[(1, 2), (2, 1)]);
        assert_eq!(c.total, 4);
        assert_eq!(c.other(), 1);
    }

    #[test]
    fn halving_rounds_up() {
        // Plafond 4 : a passe à 5 > 4 → a=3, b=1 (1/2 arrondi supérieur), autre 1 → 1.
        let mut c = SparseCounts::default();
        for x in [1, 1, 1, 1, 2, 3] {
            c.observe(x, 2, 4);
        }
        // État avant : a=4, b=1, autre=1 (3 retiré), total=6
        assert_eq!(c.items.as_slice(), &[(1, 4), (2, 1)]);
        assert_eq!(c.total, 6);
        c.observe(1, 2, 4);
        assert_eq!(c.items.as_slice(), &[(1, 3), (2, 1)]);
        assert_eq!(c.total, 3 + 1 + 1);
    }

    proptest! {
        #[test]
        fn invariants_hold(xs in proptest::collection::vec(0u32..40, 0..2000), max_next in 1usize..16, cap in 2u32..50) {
            let mut c = SparseCounts::default();
            for x in xs {
                c.observe(x, max_next, cap);
                prop_assert!(c.items.len() <= max_next);
                prop_assert!(c.is_sorted());
                prop_assert!(c.items.iter().all(|(_, n)| *n >= 1 && *n <= cap));
                prop_assert!(c.items.iter().map(|(_, n)| *n).sum::<u32>() <= c.total);
            }
        }
    }
}
