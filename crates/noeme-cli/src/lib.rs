//! Moteur de Noème : la boucle principale (« Architecture globale ») et son état durable.
//!
//! M0 : un tick lit un octet et applique la mise à jour locale au niveau atome.
//! Les autres étapes de la boucle (perception, prédiction, raisonnement, crédit,
//! consolidation) sont branchées à leurs jalons.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail};
use noeme_core::hash::fnv1a64;
use noeme_core::{ConceptId, Config, Tick};
use noeme_env::Env;
use noeme_store::{MemStore, write_atomic};
use rand::SeedableRng;
use rand_pcg::Pcg64;
use serde::{Deserialize, Serialize};

pub mod eval;

pub struct Engine {
    pub cfg: Config,
    pub store: MemStore,
    /// RNG unique du moteur, passé explicitement (aucun `thread_rng`).
    pub rng: Pcg64,
    pub tick: Tick,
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
}

const STATE_FORMAT: u32 = 1;

impl Engine {
    pub fn new(cfg: Config, seed: u64) -> Self {
        let mut rng = Pcg64::seed_from_u64(seed);
        let store = MemStore::new(&cfg, &mut rng);
        Self {
            cfg,
            store,
            rng,
            tick: 0,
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

    /// Un tick : une unité d'entrée (un octet en M0).
    pub fn step_byte(&mut self, byte: u8) -> anyhow::Result<()> {
        let cur = ConceptId::from(byte);
        noeme_learn::observe_atom(&mut self.store, self.prev, cur, self.tick);
        self.prev = Some(cur);
        self.tick += 1;
        if self.tick.is_multiple_of(self.cfg.run.snapshot_every)
            && let Some(dir) = &self.snapshot_dir
        {
            let path = dir.join(format!("engine-{:012}.bin", self.tick));
            self.save(&path)?;
        }
        Ok(())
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
        Ok(Self {
            cfg,
            store,
            rng: st.rng,
            tick: st.tick,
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
