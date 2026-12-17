//! Stockage des concepts (« Stockage, cache et performances »).
//!
//! Tout accès au graphe passe par le trait [`ConceptStore`]. Jusqu'à M6 l'implémentation
//! est [`MemStore`] : tout en RAM, sauvegardé par snapshots `bincode`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail};
use hashbrown::HashMap;
use noeme_core::config::Config;
use noeme_core::hash::fnv1a64;
use noeme_core::{Concept, ConceptId, Emb, Error, Kind, Parts, Tick, quantize};
use rand::Rng;
use rand_pcg::Pcg64;
use serde::{Deserialize, Serialize};
use smallvec::SmallVec;

pub type ConceptRef<'a> = &'a Concept;

pub trait ConceptStore {
    fn get(&self, id: ConceptId) -> Option<ConceptRef<'_>>;
    /// Marque le concept comme modifié.
    fn get_mut(&mut self, id: ConceptId) -> Option<&mut Concept>;
    /// Insère un concept et renvoie son identifiant. Si le couple (`kind`, `parts`) existe
    /// déjà, renvoie l'identifiant existant sans rien créer, en le réveillant s'il était
    /// archivé (D-005).
    fn insert(&mut self, c: Concept) -> ConceptId;
    /// Index `by_parts` : concepts vivants seulement.
    fn find(&self, kind: Kind, parts: &[ConceptId]) -> Option<ConceptId>;
    /// Déplace un concept vers l'archive froide. Sans effet sur un atome ou un id inconnu.
    fn archive(&mut self, id: ConceptId);
    fn snapshot(&mut self) -> anyhow::Result<()>;
}

/// Clé de l'index `by_parts`.
type PartsKey = (Kind, Parts);

/// Image sérialisée du store : seul l'état durable, les index sont reconstruits au chargement.
#[derive(Serialize, Deserialize)]
struct StoreImage {
    format: u32,
    concepts: Vec<Option<Concept>>,
    archived: Vec<Concept>,
}

const IMAGE_FORMAT: u32 = 1;

/// Limites d'intégrité tirées de la configuration.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub atom_count: u32,
    pub maxn: usize,
    pub chunk_parts: usize,
    pub max_next: usize,
    pub count_cap: u32,
}

impl Limits {
    pub fn from_config(cfg: &Config) -> Self {
        let g = &cfg.graph;
        Self {
            atom_count: g.atom_count,
            maxn: g.maxn,
            chunk_parts: g.chunk_parts,
            max_next: g.max_next,
            count_cap: g.count_cap,
        }
    }
}

/// Vecteur `emb` initial : uniforme sur [-range ; range], quantifié (Apprentissage § 5).
pub fn random_emb(rng: &mut Pcg64, range: f32, scale: f32) -> Emb {
    std::array::from_fn(|_| quantize(rng.random_range(-range..=range), scale))
}

pub struct MemStore {
    limits: Limits,
    /// Indexé par identifiant ; `None` = archivé. Les identifiants ne sont jamais réutilisés.
    concepts: Vec<Option<Concept>>,
    /// Archive froide (en RAM jusqu'à l'oubli de M3, voir D-006).
    archived: BTreeMap<ConceptId, Concept>,
    by_parts: HashMap<PartsKey, ConceptId>,
    children: HashMap<ConceptId, SmallVec<[ConceptId; 4]>>,
    dirty: Vec<bool>,
    /// Concepts vivants par type, tenus à jour à chaque insertion, archivage ou réveil :
    /// l'observation ne parcourt jamais le graphe.
    kind_counts: [u64; KIND_COUNT],
    snapshot_dir: Option<PathBuf>,
    snapshot_seq: u64,
}

pub const KIND_COUNT: usize = 7;
pub const KINDS: [Kind; KIND_COUNT] = [
    Kind::Atom,
    Kind::Chunk,
    Kind::Context,
    Kind::Class,
    Kind::Template,
    Kind::Proc,
    Kind::Goal,
];

impl MemStore {
    /// Store neuf : les atomes `0..atom_count` existent dès le départ.
    pub fn new(cfg: &Config, rng: &mut Pcg64) -> Self {
        let limits = Limits::from_config(cfg);
        let mut s = Self::empty(limits);
        for b in 0..limits.atom_count {
            let mut atom = Concept::new(
                b,
                Kind::Atom,
                Parts::new(),
                random_emb(rng, cfg.learn.emb_init_range, cfg.graph.emb_quant_scale),
                0,
            );
            atom.stats.protected = true; // un atome n'est jamais oublié (Oublier)
            s.push(atom);
        }
        s
    }

    fn empty(limits: Limits) -> Self {
        Self {
            limits,
            concepts: Vec::new(),
            archived: BTreeMap::new(),
            by_parts: HashMap::new(),
            children: HashMap::new(),
            dirty: Vec::new(),
            kind_counts: [0; KIND_COUNT],
            snapshot_dir: None,
            snapshot_seq: 0,
        }
    }

    pub fn limits(&self) -> Limits {
        self.limits
    }

    pub fn with_snapshot_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.snapshot_dir = Some(dir.into());
        self
    }

    /// Nombre d'identifiants attribués (vivants + archivés).
    pub fn id_count(&self) -> u32 {
        self.concepts.len() as u32
    }

    pub fn live_count(&self) -> usize {
        self.kind_counts.iter().sum::<u64>() as usize
    }

    /// Concepts vivants d'un type.
    pub fn count_of(&self, kind: Kind) -> u64 {
        self.kind_counts[kind as usize]
    }

    pub fn archived_count(&self) -> usize {
        self.archived.len()
    }

    pub fn is_dirty(&self, id: ConceptId) -> bool {
        self.dirty.get(id as usize).copied().unwrap_or(false)
    }

    pub fn clear_dirty(&mut self) {
        self.dirty.iter_mut().for_each(|d| *d = false);
    }

    /// Index `children` : concepts vivants ou archivés qui contiennent `id`, par id croissant.
    pub fn children(&self, id: ConceptId) -> &[ConceptId] {
        self.children.get(&id).map_or(&[], |v| v.as_slice())
    }

    /// Concepts vivants, par identifiant croissant.
    pub fn iter(&self) -> impl Iterator<Item = &Concept> {
        self.concepts.iter().flatten()
    }

    /// Vérifie arité et existence des parties.
    pub fn check(&self, kind: Kind, parts: &[ConceptId]) -> noeme_core::Result<()> {
        let n = parts.len();
        let ok = match kind {
            Kind::Atom => false,
            Kind::Chunk => n == self.limits.chunk_parts,
            Kind::Context => (1..=self.limits.maxn).contains(&n),
            Kind::Template => (1..=self.limits.maxn).contains(&n),
            Kind::Class | Kind::Proc | Kind::Goal => true,
        };
        if !ok {
            return Err(if kind == Kind::Atom {
                Error::AtomReserved
            } else {
                Error::BadArity { kind, len: n }
            });
        }
        if let Some(&p) = parts.iter().find(|&&p| p as usize >= self.concepts.len()) {
            return Err(Error::UnknownPart(p));
        }
        Ok(())
    }

    pub fn try_insert(&mut self, mut c: Concept) -> noeme_core::Result<ConceptId> {
        self.check(c.kind, &c.parts)?;
        if let Some(id) = self.find(c.kind, &c.parts) {
            return Ok(id);
        }
        // Un concept archivé redemandé est réveillé avec ses compteurs (Oublier).
        if let Some(id) = self.find_archived(c.kind, &c.parts) {
            self.wake(id, c.stats.born);
            return Ok(id);
        }
        c.id = self.concepts.len() as ConceptId;
        Ok(self.push(c))
    }

    fn push(&mut self, c: Concept) -> ConceptId {
        let id = c.id;
        debug_assert_eq!(id as usize, self.concepts.len());
        if c.kind != Kind::Atom {
            self.by_parts.insert((c.kind, c.parts.clone()), id);
        }
        for &p in &c.parts {
            self.children.entry(p).or_default().push(id);
        }
        self.kind_counts[c.kind as usize] += 1;
        self.concepts.push(Some(c));
        self.dirty.push(true);
        id
    }

    /// Identifiant (archivé) correspondant à (`kind`, `parts`), s'il existe.
    pub fn find_archived(&self, kind: Kind, parts: &[ConceptId]) -> Option<ConceptId> {
        let id = *self.by_parts.get(&(kind, Parts::from_slice(parts)))?;
        self.archived.contains_key(&id).then_some(id)
    }

    /// Réveille un concept archivé avec ses compteurs.
    pub fn wake(&mut self, id: ConceptId, tick: Tick) -> bool {
        let Some(mut c) = self.archived.remove(&id) else {
            return false;
        };
        c.stats.last_used = tick;
        self.kind_counts[c.kind as usize] += 1;
        self.concepts[id as usize] = Some(c);
        self.dirty[id as usize] = true;
        true
    }

    // ---------- snapshots ----------

    pub fn to_bytes(&self) -> anyhow::Result<Vec<u8>> {
        let image = StoreImageRef {
            format: IMAGE_FORMAT,
            concepts: &self.concepts,
            archived: self.archived.values().collect(),
        };
        Ok(bincode::serde::encode_to_vec(
            &image,
            bincode::config::standard(),
        )?)
    }

    pub fn from_bytes(cfg: &Config, bytes: &[u8]) -> anyhow::Result<Self> {
        let (image, read): (StoreImage, usize) =
            bincode::serde::decode_from_slice(bytes, bincode::config::standard())?;
        if read != bytes.len() {
            bail!("octets en trop après l'image du store");
        }
        if image.format != IMAGE_FORMAT {
            bail!("format d'image inconnu : {}", image.format);
        }
        let mut s = Self::empty(Limits::from_config(cfg));
        let mut archived: BTreeMap<ConceptId, Concept> =
            image.archived.into_iter().map(|c| (c.id, c)).collect();
        for (i, slot) in image.concepts.into_iter().enumerate() {
            let id = i as ConceptId;
            let (c, live) = match slot {
                Some(c) => (c, true),
                None => (
                    archived
                        .remove(&id)
                        .with_context(|| format!("concept {id} ni vivant ni archivé"))?,
                    false,
                ),
            };
            if c.id != id {
                bail!("identifiant incohérent : {} à la position {id}", c.id);
            }
            s.push(c);
            if !live {
                let c = s.concepts[i].take().expect("vient d'être inséré");
                s.kind_counts[c.kind as usize] -= 1;
                s.archived.insert(id, c);
            }
        }
        if !archived.is_empty() {
            bail!("concepts archivés hors de la plage d'identifiants");
        }
        s.clear_dirty();
        Ok(s)
    }

    /// Hachage stable de l'état durable.
    pub fn state_hash(&self) -> anyhow::Result<u64> {
        Ok(fnv1a64(&self.to_bytes()?))
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        write_atomic(path, &self.to_bytes()?)
    }

    pub fn load(cfg: &Config, path: &Path) -> anyhow::Result<Self> {
        let bytes =
            std::fs::read(path).with_context(|| format!("lecture de {}", path.display()))?;
        Self::from_bytes(cfg, &bytes)
    }
}

#[derive(Serialize)]
struct StoreImageRef<'a> {
    format: u32,
    concepts: &'a Vec<Option<Concept>>,
    archived: Vec<&'a Concept>,
}

/// Écrit dans un fichier temporaire puis renomme : un snapshot est complet ou absent.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> anyhow::Result<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::File::open(&tmp)?.sync_all()?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

impl ConceptStore for MemStore {
    fn get(&self, id: ConceptId) -> Option<ConceptRef<'_>> {
        self.concepts.get(id as usize)?.as_ref()
    }

    fn get_mut(&mut self, id: ConceptId) -> Option<&mut Concept> {
        let c = self.concepts.get_mut(id as usize)?.as_mut()?;
        self.dirty[id as usize] = true;
        Some(c)
    }

    fn insert(&mut self, c: Concept) -> ConceptId {
        match self.try_insert(c) {
            Ok(id) => id,
            Err(e) => panic!("violation d'intégrité du graphe : {e}"),
        }
    }

    fn find(&self, kind: Kind, parts: &[ConceptId]) -> Option<ConceptId> {
        let id = *self.by_parts.get(&(kind, Parts::from_slice(parts)))?;
        self.concepts[id as usize].is_some().then_some(id)
    }

    fn archive(&mut self, id: ConceptId) {
        if id < self.limits.atom_count {
            return;
        }
        if let Some(c) = self.concepts.get_mut(id as usize).and_then(Option::take) {
            self.kind_counts[c.kind as usize] -= 1;
            self.archived.insert(id, c);
        }
    }

    fn snapshot(&mut self) -> anyhow::Result<()> {
        let dir = self
            .snapshot_dir
            .clone()
            .context("aucun dossier de snapshot configuré")?;
        let path = dir.join(format!("store-{:06}.bin", self.snapshot_seq));
        self.save(&path)?;
        self.snapshot_seq += 1;
        self.clear_dirty();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use rand::SeedableRng;
    use smallvec::smallvec;

    fn store() -> (Config, MemStore) {
        let cfg = Config::reference();
        let mut rng = Pcg64::seed_from_u64(7);
        let s = MemStore::new(&cfg, &mut rng);
        (cfg, s)
    }

    fn chunk(a: ConceptId, b: ConceptId) -> Concept {
        Concept::new(0, Kind::Chunk, smallvec![a, b], [0; 64], 0)
    }

    #[test]
    fn atoms_exist_from_start() {
        let (cfg, s) = store();
        assert_eq!(s.id_count(), 256);
        for b in 0..256 {
            let a = s.get(b).unwrap();
            assert_eq!(a.kind, Kind::Atom);
            assert!(a.stats.protected);
            assert!(a.parts.is_empty());
            let lim = (cfg.learn.emb_init_range * cfg.graph.emb_quant_scale).round() as i8;
            assert!(a.emb.iter().all(|&x| (-lim..=lim).contains(&x)));
        }
    }

    #[test]
    fn by_parts_is_unique() {
        let (_, mut s) = store();
        let a = s.insert(chunk(1, 2));
        let b = s.insert(chunk(1, 2));
        assert_eq!(a, b);
        assert_eq!(a, 256);
        assert_eq!(s.find(Kind::Chunk, &[1, 2]), Some(256));
        assert_eq!(s.find(Kind::Chunk, &[2, 1]), None);
        assert_eq!(s.children(1), &[256]);
    }

    #[test]
    fn arity_is_enforced() {
        let (_, mut s) = store();
        assert!(
            s.try_insert(Concept::new(0, Kind::Chunk, smallvec![1], [0; 64], 0))
                .is_err()
        );
        assert!(
            s.try_insert(Concept::new(0, Kind::Context, smallvec![1; 7], [0; 64], 0))
                .is_err()
        );
        assert!(
            s.try_insert(Concept::new(0, Kind::Context, smallvec![], [0; 64], 0))
                .is_err()
        );
        assert!(
            s.try_insert(Concept::new(0, Kind::Atom, smallvec![], [0; 64], 0))
                .is_err()
        );
        assert!(s.try_insert(chunk(1, 9999)).is_err());
        assert!(
            s.try_insert(Concept::new(0, Kind::Context, smallvec![1; 6], [0; 64], 0))
                .is_ok()
        );
    }

    #[test]
    fn archive_and_wake() {
        let (cfg, mut s) = store();
        let id = s.insert(chunk(3, 4));
        s.get_mut(id).unwrap().next.observe(5, 64, 65_535);
        s.archive(id);
        s.archive(3); // atome : sans effet
        assert!(s.get(3).is_some());
        assert!(s.get(id).is_none());
        assert_eq!(s.find(Kind::Chunk, &[3, 4]), None);
        assert_eq!(s.find_archived(Kind::Chunk, &[3, 4]), Some(id));
        // L'identifiant n'est pas réutilisé.
        let other = s.insert(chunk(4, 3));
        assert_eq!(other, id + 1);
        // Snapshot avec un concept archivé.
        let back = MemStore::from_bytes(&cfg, &s.to_bytes().unwrap()).unwrap();
        assert_eq!(back.state_hash().unwrap(), s.state_hash().unwrap());
        // Redemander le couple réveille le concept archivé.
        let mut again = chunk(3, 4);
        again.stats.born = 42;
        assert_eq!(s.insert(again), id);
        let c = s.get(id).unwrap();
        assert_eq!(c.next.get(5), 1);
        assert_eq!(c.stats.last_used, 42);
    }

    #[test]
    fn dirty_tracking() {
        let (_, mut s) = store();
        s.clear_dirty();
        assert!(!s.is_dirty(10));
        s.get_mut(10).unwrap().stats.uses += 1;
        assert!(s.is_dirty(10));
    }

    #[test]
    fn snapshot_to_dir() {
        let dir = std::env::temp_dir().join(format!("noeme-store-test-{}", std::process::id()));
        let (cfg, s) = store();
        let mut s = s.with_snapshot_dir(&dir);
        s.insert(chunk(1, 2));
        s.snapshot().unwrap();
        let back = MemStore::load(&cfg, &dir.join("store-000000.bin")).unwrap();
        assert_eq!(back.state_hash().unwrap(), s.state_hash().unwrap());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[derive(Clone, Debug)]
    enum Op {
        Insert(Kind, Vec<ConceptId>),
        Archive(ConceptId),
        Observe(ConceptId, ConceptId),
    }

    fn op() -> impl Strategy<Value = Op> {
        prop_oneof![
            (0u32..300, 0u32..300).prop_map(|(a, b)| Op::Insert(Kind::Chunk, vec![a, b])),
            proptest::collection::vec(0u32..300, 1..7).prop_map(|p| Op::Insert(Kind::Context, p)),
            (0u32..400).prop_map(Op::Archive),
            (0u32..400, 0u32..400).prop_map(|(a, b)| Op::Observe(a, b)),
        ]
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]
        #[test]
        fn store_properties(ops in proptest::collection::vec(op(), 1..200)) {
            let (cfg, mut s) = store();
            let mut seen_ids = std::collections::BTreeSet::new();
            for op in ops {
                match op {
                    Op::Insert(kind, parts) => {
                        let before = s.id_count();
                        let existed = s.find(kind, &parts);
                        let archived = s.find_archived(kind, &parts);
                        if let Ok(id) = s.try_insert(Concept::new(0, kind, parts.into(), [0; 64], 0)) {
                            if let Some(e) = existed.or(archived) {
                                prop_assert_eq!(id, e);
                                prop_assert!(s.get(id).is_some());
                            } else {
                                // Nouvel identifiant, jamais vu, toujours croissant.
                                prop_assert_eq!(id, before);
                                prop_assert!(seen_ids.insert(id));
                            }
                        }
                    }
                    Op::Archive(id) => s.archive(id),
                    Op::Observe(a, b) => if let Some(c) = s.get_mut(a) { c.next.observe(b, 64, 65_535) },
                }
            }
            // by_parts : un seul concept vivant par (kind, parts).
            let mut keys = std::collections::BTreeSet::new();
            for c in s.iter().filter(|c| c.kind != Kind::Atom) {
                prop_assert!(keys.insert((c.kind, c.parts.to_vec())));
                prop_assert_eq!(s.find(c.kind, &c.parts), Some(c.id));
            }
            // Snapshot puis restauration = même état.
            let bytes = s.to_bytes().unwrap();
            let back = MemStore::from_bytes(&cfg, &bytes).unwrap();
            prop_assert_eq!(back.to_bytes().unwrap(), bytes);
            prop_assert_eq!(back.live_count(), s.live_count());
            prop_assert_eq!(s.live_count(), s.iter().count());
            for k in KINDS {
                prop_assert_eq!(s.count_of(k), s.iter().filter(|c| c.kind == k).count() as u64);
                prop_assert_eq!(back.count_of(k), s.count_of(k));
            }
            prop_assert_eq!(back.archived_count(), s.archived_count());
        }
    }
}
