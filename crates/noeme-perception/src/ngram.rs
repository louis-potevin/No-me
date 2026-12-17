//! Tables de comptes par contexte d'octets (`fwd` et `bwd`, Perception § 1) et
//! entropie de branchement mise en cache (Perception § 2).

use hashbrown::HashMap;
use noeme_core::SparseCounts;
use serde::{Deserialize, Serialize};

/// Clé d'un contexte de 1 à 7 octets : longueur dans l'octet bas, octets au-dessus.
pub fn key(bytes: &[u8]) -> u64 {
    debug_assert!(!bytes.is_empty() && bytes.len() <= 7);
    bytes
        .iter()
        .enumerate()
        .fold(bytes.len() as u64, |k, (j, &b)| {
            k | (u64::from(b) << (8 * (j + 1)))
        })
}

/// Entropie de branchement H = -Σ n/N log2(n/N), avec N = `total` (masse « autre »
/// comprise au dénominateur, voir D-012).
pub fn entropy(c: &SparseCounts) -> f32 {
    let n = f64::from(c.total);
    let h: f64 = c
        .items
        .iter()
        .map(|&(_, k)| {
            let p = f64::from(k) / n;
            -p * p.log2()
        })
        .sum();
    h as f32
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub counts: SparseCounts,
    /// H en cache, calculé quand `total` valait `h_n` (0 = jamais calculé).
    pub h: f32,
    pub h_n: u32,
}

/// Paramètres des tables, copiés de la configuration.
#[derive(Clone, Copy, Debug)]
pub struct TableParams {
    pub max_next: usize,
    pub count_cap: u32,
    pub min_count: u32,
    pub growth: f32,
}

#[derive(Clone, Debug, Default)]
pub struct NgramTable {
    map: HashMap<u64, Entry>,
}

impl NgramTable {
    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    pub fn get(&self, k: u64) -> Option<&Entry> {
        self.map.get(&k)
    }

    /// Ajoute l'observation de `sym` après (ou avant) le contexte `k`, puis rafraîchit
    /// l'entropie si N(c) atteint `min_count` ou a augmenté de plus de `growth` depuis
    /// le dernier calcul.
    pub fn observe(&mut self, k: u64, sym: u8, p: &TableParams) {
        let e = self.map.entry(k).or_default();
        e.counts.observe(u32::from(sym), p.max_next, p.count_cap);
        let n = e.counts.total;
        // N peut baisser (division par 2 au plafond) : on recalcule alors aussi.
        let stale = e.h_n == 0 || n < e.h_n || (n as f32) > (e.h_n as f32) * (1.0 + p.growth);
        if n >= p.min_count && stale {
            e.h = entropy(&e.counts);
            e.h_n = n;
        }
    }

    /// H(c), ou `None` si N(c) < `min_count` (contexte ignoré).
    pub fn entropy(&self, k: u64, min_count: u32) -> Option<f32> {
        let e = self.map.get(&k)?;
        if e.counts.total < min_count {
            return None;
        }
        // h_n = 0 seulement si min_count a changé depuis : calcul direct, sans cache.
        Some(if e.h_n == 0 { entropy(&e.counts) } else { e.h })
    }

    /// Entrées triées par clé : sérialisation indépendante de l'ordre de hachage.
    pub fn to_sorted(&self) -> Vec<(u64, Entry)> {
        let mut v: Vec<(u64, Entry)> = self.map.iter().map(|(k, e)| (*k, e.clone())).collect();
        v.sort_unstable_by_key(|(k, _)| *k);
        v
    }

    pub fn from_sorted(v: Vec<(u64, Entry)>) -> Self {
        Self {
            map: v.into_iter().collect(),
        }
    }

    /// Octets approximatifs en mémoire (hors table de hachage).
    pub fn heap_bytes(&self) -> usize {
        self.map
            .values()
            .map(|e| {
                if e.counts.items.spilled() {
                    e.counts.items.capacity() * 8
                } else {
                    0
                }
            })
            .sum::<usize>()
            + self.map.capacity() * (8 + std::mem::size_of::<Entry>())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: TableParams = TableParams {
        max_next: 64,
        count_cap: 65_535,
        min_count: 3,
        growth: 0.10,
    };

    #[test]
    fn keys_are_distinct_by_length_and_content() {
        assert_ne!(key(&[0]), key(&[0, 0]));
        assert_ne!(key(&[1, 2]), key(&[2, 1]));
        assert_eq!(key(&[0xab]), 0xab01);
    }

    #[test]
    fn entropy_by_hand() {
        // {a:2, b:1, c:1}, N = 4 : H = 0.5·1 + 0.25·2 + 0.25·2 = 1.5 bit.
        let mut c = SparseCounts::default();
        for x in [1, 1, 2, 3] {
            c.observe(x, 64, 65_535);
        }
        assert!((entropy(&c) - 1.5).abs() < 1e-6);
        // Un seul successeur : H = 0.
        let mut d = SparseCounts::default();
        d.observe(4, 64, 65_535);
        assert_eq!(entropy(&d), 0.0);
    }

    #[test]
    fn min_count_hides_rare_contexts() {
        let mut t = NgramTable::default();
        let k = key(b"x");
        t.observe(k, 1, &P);
        t.observe(k, 2, &P);
        assert_eq!(t.entropy(k, 3), None);
        t.observe(k, 2, &P);
        // {1:1, 2:2}, N = 3
        let h = -(1.0f32 / 3.0) * (1.0f32 / 3.0).log2() - (2.0 / 3.0) * (2.0f32 / 3.0).log2();
        assert!((t.entropy(k, 3).unwrap() - h).abs() < 1e-6);
    }

    #[test]
    fn cache_refreshes_only_after_ten_percent_growth() {
        // Recalcul quand N a augmenté de *plus* de 10 % depuis le dernier calcul :
        // N = 3 (seuil de compte), 4, 5, …, 10, puis 12 (11 = +10 % tout juste : non),
        // 14 (> 13,2), 16 (> 15,4), 18 (> 17,6), 20 (> 19,8) ; 21 et 22 non (22 = +10 %).
        let mut t = NgramTable::default();
        let k = key(b"y");
        let mut reference = SparseCounts::default();
        let mut snapshots = vec![0.0f32];
        for i in 0..22u32 {
            let x = if i % 3 == 0 { 7 } else { 1 };
            t.observe(k, x, &P);
            reference.observe(u32::from(x), 64, 65_535);
            snapshots.push(entropy(&reference));
            let n = i + 1;
            let expected_hn = match n {
                0..=2 => 0,
                3..=10 => n,
                11 => 10,
                12..=21 => n - n % 2,
                _ => 20,
            };
            assert_eq!(t.get(k).unwrap().h_n, expected_hn, "N = {n}");
            if expected_hn > 0 {
                assert_eq!(
                    t.get(k).unwrap().h,
                    snapshots[expected_hn as usize],
                    "N = {n}"
                );
            }
        }
    }

    #[test]
    fn sorted_roundtrip() {
        let mut t = NgramTable::default();
        for (i, w) in [b"ab", b"ba", b"aa"].iter().enumerate() {
            t.observe(key(*w), i as u8, &P);
        }
        let v = t.to_sorted();
        assert!(v.windows(2).all(|w| w[0].0 < w[1].0));
        assert_eq!(NgramTable::from_sorted(v.clone()).to_sorted(), v);
    }
}
