//! Moteur de Noème : la boucle principale (« Architecture globale ») et son état durable.
//!
//! Un tick lit un octet : la Perception le reçoit (et ferme éventuellement des segments),
//! puis la mise à jour locale au niveau atome est appliquée. Les autres étapes de la boucle
//! (prédiction, raisonnement, crédit, consolidation) sont branchées à leurs jalons.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail};
use noeme_core::hash::fnv1a64;
use noeme_core::{ConceptId, Config, Tick};
use noeme_env::Env;
use noeme_perception::{Mode, Perception, PerceptionImage, Percepts};
use noeme_store::{MemStore, write_atomic};
use rand::SeedableRng;
use rand_pcg::Pcg64;
use serde::{Deserialize, Serialize};

pub mod eval;
pub mod train;

pub struct Engine {
    pub cfg: Config,
    pub store: MemStore,
    /// RNG unique du moteur, passé explicitement (aucun `thread_rng`).
    pub rng: Pcg64,
    pub tick: Tick,
    pub perception: Perception,
    /// Learn pendant l'entraînement, Frozen pendant une mesure (`--frozen`).
    pub mode: Mode,
    prev: Option<ConceptId>,
    snapshot_dir: Option<PathBuf>,
}

/// État durable complet : de quoi reprendre exactement là où on s'est arrêté.
#[derive(Serialize, Deserialize)]
struct EngineState {
    format: u32,
    tick: Tick,
    prev: Option<ConceptId>,
    rng: Pcg64,
    store: Vec<u8>,
    perception: PerceptionImage,
}

const STATE_FORMAT: u32 = 2;

impl Engine {
    pub fn new(cfg: Config, seed: u64) -> Self {
        let mut rng = Pcg64::seed_from_u64(seed);
        let store = MemStore::new(&cfg, &mut rng);
        let perception = Perception::new(&cfg);
        Self {
            cfg,
            store,
            rng,
            tick: 0,
            perception,
            mode: Mode::Learn,
            prev: None,
            snapshot_dir: None,
        }
    }

    pub fn with_snapshot_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.snapshot_dir = Some(dir.into());
        self
    }

    /// RNG dérivé du RNG moteur, pour un environnement.
    pub fn fork_rng(&mut self) -> Pcg64 {
        Pcg64::from_rng(&mut self.rng)
    }

    /// Un tick : un octet d'entrée. Renvoie les percepts des segments fermés à ce tick.
    pub fn step_byte(&mut self, byte: u8) -> anyhow::Result<Percepts> {
        let percepts =
            self.perception
                .feed(&mut self.store, &mut self.rng, byte, self.tick, self.mode);
        let cur = ConceptId::from(byte);
        if self.mode == Mode::Learn {
            noeme_learn::observe_atom(&mut self.store, self.prev, cur, self.tick);
        }
        self.prev = Some(cur);
        self.tick += 1;
        if self.tick.is_multiple_of(self.cfg.run.snapshot_every)
            && let Some(dir) = &self.snapshot_dir
        {
            let path = dir.join(format!("engine-{:012}.bin", self.tick));
            self.save(&path)?;
        }
        Ok(percepts)
    }

    /// Fin d'un flux (fichier, document) : ferme le dernier segment et coupe l'historique,
    /// pour que rien ne relie deux flux indépendants.
    pub fn end_stream(&mut self) -> Percepts {
        self.prev = None;
        self.perception
            .end_stream(&mut self.store, &mut self.rng, self.tick, self.mode)
    }

    /// Lit un flux complet d'octets, puis le ferme.
    pub fn read_stream(&mut self, bytes: &[u8]) -> anyhow::Result<u64> {
        let mut n = 0;
        for &b in bytes {
            n += self.step_byte(b)?.len() as u64;
        }
        Ok(n + self.end_stream().len() as u64)
    }

    /// Lit le flux d'un environnement jusqu'à épuisement ou `max_ticks`.
    pub fn run_stream(
        &mut self,
        env: &mut dyn Env,
        max_ticks: u64,
        chunk: usize,
    ) -> anyhow::Result<u64> {
        let start = self.tick;
        while self.tick - start < max_ticks {
            let want = chunk.min((max_ticks - (self.tick - start)) as usize);
            let Some(bytes) = env.next_stream(want) else {
                self.end_stream();
                break;
            };
            for b in bytes {
                self.step_byte(b)?;
            }
        }
        Ok(self.tick - start)
    }

    pub fn to_bytes(&self) -> anyhow::Result<Vec<u8>> {
        let st = EngineState {
            format: STATE_FORMAT,
            tick: self.tick,
            prev: self.prev,
            rng: self.rng.clone(),
            store: self.store.to_bytes()?,
            perception: self.perception.image(),
        };
        Ok(bincode::serde::encode_to_vec(
            &st,
            bincode::config::standard(),
        )?)
    }

    pub fn from_bytes(cfg: Config, bytes: &[u8]) -> anyhow::Result<Self> {
        let (st, read): (EngineState, usize) =
            bincode::serde::decode_from_slice(bytes, bincode::config::standard())?;
        if read != bytes.len() {
            bail!("octets en trop après l'état du moteur");
        }
        if st.format != STATE_FORMAT {
            bail!("format d'état inconnu : {}", st.format);
        }
        let store = MemStore::from_bytes(&cfg, &st.store)?;
        let perception = Perception::from_image(&cfg, st.perception);
        Ok(Self {
            cfg,
            store,
            rng: st.rng,
            tick: st.tick,
            perception,
            mode: Mode::Learn,
            prev: st.prev,
            snapshot_dir: None,
        })
    }

    /// Hachage stable de tout l'état durable.
    pub fn state_hash(&self) -> anyhow::Result<u64> {
        Ok(fnv1a64(&self.to_bytes()?))
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        write_atomic(path, &self.to_bytes()?)
    }

    pub fn load(cfg: Config, path: &Path) -> anyhow::Result<Self> {
        let bytes =
            std::fs::read(path).with_context(|| format!("lecture de {}", path.display()))?;
        Self::from_bytes(cfg, &bytes)
    }
}

/// Exécute `ticks` ticks d'octets aléatoires avec la graine donnée et renvoie le moteur.
pub fn run_random(cfg: &Config, seed: u64, ticks: u64) -> anyhow::Result<Engine> {
    let mut engine = Engine::new(cfg.clone(), seed);
    let mut env = noeme_env::RandomBytes::new(engine.fork_rng(), ticks);
    engine.run_stream(&mut env, ticks, 64 * 1024)?;
    Ok(engine)
}
