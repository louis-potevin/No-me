//! Configuration : miroir exact de `noeme.toml`.
//!
//! Aucune valeur par défaut dans le code : toute clé doit être présente dans le fichier,
//! et toute clé inconnue est refusée. La copie de référence du fichier est embarquée
//! (`Config::reference()`) pour les tests et l'exécution sans fichier.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// Contenu du `noeme.toml` du dépôt, embarqué à la compilation.
pub const REFERENCE_TOML: &str = include_str!("../../../noeme.toml");

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub machine: Machine,
    pub run: Run,
    pub graph: Graph,
    pub perception: Perception,
    pub learn: Learn,
    pub workspace: Workspace,
    pub vm: Vm,
    pub credit: Credit,
    #[serde(rename = "gen")]
    pub generation: Gen,
    pub env: Env,
    pub store: Store,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Machine {
    pub threads: usize,
    pub ram_budget_gb: u32,
    pub vram_budget_gb: u32,
    pub data_dir: String,
    pub archive_dir: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Run {
    pub seed: u64,
    pub snapshot_every: u64,
    pub tui_refresh_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Graph {
    pub atom_count: u32,
    pub maxn: usize,
    pub chunk_parts: usize,
    pub max_next: usize,
    pub count_cap: u32,
    pub emb_dim: usize,
    pub emb_quant_scale: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Perception {
    pub seg_maxn: usize,
    pub seg_min_count: u32,
    pub seg_vote_n: usize,
    pub seg_threshold: u32,
    pub seg_threshold_min: u32,
    pub seg_threshold_max: u32,
    pub entropy_recompute_growth: f32,
    pub candidate_cap: usize,
    pub chunk_min_count: u32,
    pub pmi_min: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Learn {
    pub lambda_mix: f64,
    pub lambda_mix_min: f64,
    pub lambda_mix_max: f64,
    pub surprise_ema_decay: f32,
    pub birth_p: f64,
    pub birth_p_min: f64,
    pub birth_p_max: f64,
    pub consolidate_every: u64,
    pub profile_min_uses: u32,
    pub knn_k: usize,
    pub js_max: f64,
    pub class_max: usize,
    pub template_extra_lengths: Vec<usize>,
    pub validation_bytes: usize,
    pub emb_init_range: f32,
    pub emb_eta: f32,
    pub emb_eta_neg: f32,
    pub forget_tau: f64,
    pub forget_value_weight: f64,
    pub forget_u: f64,
    pub protect_class_min_members: usize,
    pub protect_value: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Workspace {
    pub ws_slots: usize,
    pub ws_candidates: usize,
    pub act_decay: f32,
    pub act_goal: f32,
    pub act_goal_related: f32,
    pub act_value: f32,
    pub act_pred: f32,
    pub goal_emb_neighbors: usize,
    pub top_predicted: usize,
    pub beam_width: usize,
    pub max_steps: usize,
    pub actions_per_state: usize,
    pub score_partial: f32,
    pub score_value: f32,
    pub score_logp: f32,
    pub score_steps: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vm {
    pub int_bound: i64,
    pub seq_max_len: usize,
    pub vm_fuel: u64,
    pub induce_max_examples: usize,
    pub induce_max_len: usize,
    pub induce_budget: u64,
    pub induce_time_ms: u64,
    pub induce_holdout: usize,
    pub sleep_every: u64,
    pub sleep_min_len: usize,
    pub sleep_max_len: usize,
    pub sleep_min_support: usize,
    pub sleep_max_new: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Credit {
    pub alpha: f32,
    pub link_rate: f32,
    pub cf_replays: usize,
    pub cf_min_gain: f32,
    pub cf_delta: f32,
    pub cf_max_ms: u64,
    pub trace_lambda: f32,
    pub trace_min: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gen {
    pub name_min: u32,
    pub name_min_share: f32,
    pub gen_beta: f64,
    pub gen_gamma: f64,
    pub gen_beam: usize,
    pub gen_top_chunks: usize,
    pub repeat_min_len: usize,
    pub repeat_window: usize,
    pub gen_stop_votes: u32,
    pub gen_max_bytes: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Env {
    pub e1_dir: String,
    pub e1_train_share: f64,
    pub e1_val_share: f64,
    pub task_ratio: f64,
    pub task_ratio_min: f64,
    pub task_ratio_max: f64,
    pub cycle_ticks: u64,
    pub curriculum_window: usize,
    pub curriculum_up: f32,
    pub curriculum_down: f32,
    pub curriculum_step: f32,
    pub self_task_max_share: f64,
    pub e2_train_max_digits: usize,
    pub e2_test_min_digits: usize,
    pub e2_test_max_digits: usize,
    pub e3_train_max_len: usize,
    pub e3_test_min_len: usize,
    pub e3_test_max_len: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Store {
    pub record_bytes: usize,
    pub arena_segment_gib: u64,
    pub wal_fsync_every: u64,
    pub compact_garbage: f64,
    pub ivf_lists: usize,
    pub ivf_probe: usize,
    pub gpu_batch: usize,
}

impl Config {
    pub fn parse(text: &str) -> Result<Self> {
        let cfg: Config = toml::from_str(text)?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn load(path: &Path) -> Result<Self> {
        Self::parse(&std::fs::read_to_string(path)?)
    }

    /// La configuration du `noeme.toml` du dépôt.
    pub fn reference() -> Self {
        Self::parse(REFERENCE_TOML).expect("le noeme.toml de référence doit être valide")
    }

    /// Vérifie les plages de réglage autorisées par le document.
    pub fn validate(&self) -> Result<()> {
        fn check(ok: bool, what: &str) -> Result<()> {
            if ok {
                Ok(())
            } else {
                Err(Error::Config(what.to_owned()))
            }
        }
        let p = &self.perception;
        check(
            (p.seg_threshold_min..=p.seg_threshold_max).contains(&p.seg_threshold),
            "seg_threshold hors de sa plage",
        )?;
        check(
            p.seg_threshold <= 2 * p.seg_vote_n as u32,
            "seg_threshold > nombre de votes",
        )?;
        let l = &self.learn;
        check(
            (l.lambda_mix_min..=l.lambda_mix_max).contains(&l.lambda_mix),
            "lambda_mix hors de sa plage",
        )?;
        check(
            (l.birth_p_min..=l.birth_p_max).contains(&l.birth_p),
            "birth_p hors de sa plage",
        )?;
        let e = &self.env;
        check(
            e.e1_train_share > 0.0
                && e.e1_val_share > 0.0
                && e.e1_train_share + e.e1_val_share < 1.0,
            "parts du découpage E1 invalides",
        )?;
        check(
            (e.task_ratio_min..=e.task_ratio_max).contains(&e.task_ratio),
            "task_ratio hors de sa plage",
        )?;
        let g = &self.graph;
        check(g.emb_dim == 64, "emb_dim est fixé à 64 par le type Concept")?;
        check(
            g.maxn >= 1 && g.chunk_parts == 2,
            "arités du graphe invalides",
        )?;
        check(
            g.max_next >= 1 && g.count_cap >= 2,
            "limites de SparseCounts invalides",
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Les valeurs par défaut du cahier des charges, une par une.
    #[test]
    fn reference_matches_spec_defaults() {
        let c = Config::reference();
        assert_eq!(c.machine.threads, 20);
        assert_eq!(c.machine.ram_budget_gb, 48);
        assert_eq!(c.machine.vram_budget_gb, 12);
        assert_eq!(c.graph.atom_count, 256);
        assert_eq!(c.graph.maxn, 6);
        assert_eq!(c.graph.max_next, 64);
        assert_eq!(c.graph.count_cap, 65_535);
        assert_eq!(c.perception.seg_maxn, 6);
        assert_eq!(c.perception.seg_min_count, 3);
        assert_eq!(c.perception.seg_threshold, 7);
        assert_eq!(c.perception.candidate_cap, 1_000_000);
        assert_eq!(c.perception.chunk_min_count, 5);
        assert_eq!(c.perception.pmi_min, 3.0);
        assert_eq!(c.learn.lambda_mix, 0.5);
        assert_eq!(c.learn.birth_p, 0.3);
        assert_eq!(c.learn.consolidate_every, 100_000);
        assert_eq!(c.learn.js_max, 0.15);
        assert_eq!(c.learn.knn_k, 20);
        assert_eq!(c.learn.profile_min_uses, 50);
        assert_eq!(c.learn.validation_bytes, 50_000);
        assert_eq!(c.learn.emb_eta, 0.05);
        assert_eq!(c.learn.emb_eta_neg, 0.01);
        assert_eq!(c.learn.forget_tau, 1e7);
        assert_eq!(c.learn.forget_u, 0.5);
        assert_eq!(c.learn.class_max, 5_000);
        assert_eq!(c.workspace.ws_slots, 16);
        assert_eq!(c.workspace.ws_candidates, 256);
        assert_eq!(c.workspace.beam_width, 4);
        assert_eq!(c.workspace.max_steps, 256);
        assert_eq!(c.vm.int_bound, 1023);
        assert_eq!(c.vm.seq_max_len, 4096);
        assert_eq!(c.vm.vm_fuel, 10_000);
        assert_eq!(c.vm.induce_max_examples, 8);
        assert_eq!(c.vm.induce_max_len, 12);
        assert_eq!(c.vm.induce_budget, 200_000);
        assert_eq!(c.vm.sleep_every, 50);
        assert_eq!(c.vm.sleep_min_support, 3);
        assert_eq!(c.credit.alpha, 0.1);
        assert_eq!(c.credit.cf_replays, 3);
        assert_eq!(c.credit.cf_max_ms, 1000);
        assert_eq!(c.credit.trace_lambda, 0.9);
        assert_eq!(c.generation.name_min, 5);
        assert_eq!(c.generation.gen_beam, 4);
        assert_eq!(c.generation.gen_max_bytes, 512);
        assert_eq!(c.env.task_ratio, 0.3);
        assert_eq!(c.env.curriculum_window, 200);
        assert_eq!(c.store.wal_fsync_every, 1000);
        assert_eq!(c.env.e1_train_share, 0.8);
        assert_eq!(c.env.e1_val_share, 0.1);
    }

    #[test]
    fn unknown_key_is_rejected() {
        let bad = format!("{REFERENCE_TOML}\n[extra]\nfoo = 1\n");
        assert!(Config::parse(&bad).is_err());
    }

    #[test]
    fn missing_key_is_rejected() {
        let bad = REFERENCE_TOML.replace("max_next = 64", "");
        assert!(Config::parse(&bad).is_err());
    }

    #[test]
    fn out_of_range_is_rejected() {
        let bad = REFERENCE_TOML.replace("seg_threshold = 7", "seg_threshold = 10");
        assert!(Config::parse(&bad).is_err());
    }
}
