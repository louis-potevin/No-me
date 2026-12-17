//! Prédiction, mises à jour locales, naissance, abstraction, oubli.
//!
//! M0 : seule la mise à jour de comptes au niveau atome existe ([`observe_atom`]), pour
//! exercer le graphe et le déterminisme. La prédiction Witten-Bell, les contextes et les
//! naissances arrivent en M2 (voir D-001).

use noeme_core::{ConceptId, Tick};
use noeme_store::{ConceptStore, MemStore};

/// Observe l'atome `cur` après l'atome `prev` (s'il existe) au tick `tick`.
///
/// Mise à jour locale : ne touche que `prev` (son `next`) et `cur` (son `prev` et ses stats).
pub fn observe_atom(store: &mut MemStore, prev: Option<ConceptId>, cur: ConceptId, tick: Tick) {
    let lim = store.limits();
    if let Some(p) = prev
        && let Some(c) = store.get_mut(p)
    {
        c.next.observe(cur, lim.max_next, lim.count_cap);
    }
    if let Some(c) = store.get_mut(cur) {
        if let Some(p) = prev {
            c.prev.observe(p, lim.max_next, lim.count_cap);
        }
        c.stats.uses = c.stats.uses.saturating_add(1);
        c.stats.last_used = tick;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use noeme_core::Config;
    use rand::SeedableRng;
    use rand_pcg::Pcg64;

    #[test]
    fn only_participants_change() {
        let cfg = Config::reference();
        let mut s = MemStore::new(&cfg, &mut Pcg64::seed_from_u64(1));
        let before = s.get(99).unwrap().clone();
        observe_atom(&mut s, Some(10), 20, 5);
        observe_atom(&mut s, Some(10), 20, 6);
        assert_eq!(s.get(10).unwrap().next.get(20), 2);
        assert_eq!(s.get(20).unwrap().prev.get(10), 2);
        assert_eq!(s.get(20).unwrap().stats.uses, 2);
        assert_eq!(s.get(20).unwrap().stats.last_used, 6);
        assert_eq!(s.get(99).unwrap(), &before);
    }
}
