//! Module Perception : segmentation sans tokenizer (cahier des charges, « Module Perception »).
//!
//! La Perception lit des octets bruts, met à jour en ligne les comptes avant (`fwd`) et
//! arrière (`bwd`) des contextes de 1 à `seg_maxn` octets, pose une frontière là où les
//! votes d'entropie de branchement atteignent `seg_threshold`, fait naître des `Chunk`
//! à partir des segments qui reviennent, et émet pour chaque segment des `Percept`.
//!
//! Aucune valeur d'octet n'est traitée à part : la sortie est équivariante par toute
//! permutation des 256 octets (vérifié par test).

pub mod candidates;
pub mod ngram;

use hashbrown::HashMap;
use noeme_core::{Concept, ConceptId, Config, Kind, Tick};
use noeme_store::{ConceptStore, MemStore, random_emb};
use rand_pcg::Pcg64;
use serde::{Deserialize, Serialize};
use smallvec::{SmallVec, smallvec};

use candidates::{Candidates, CandidatesImage};
use ngram::{Entry, NgramTable, TableParams, key};

/// Un segment reconnu (Perception § 5).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Percept {
    pub concept: ConceptId,
    /// Positions absolues [début, fin) dans le flux.
    pub span: (u64, u64),
    /// V(i) / (2 · seg_vote_n) à la frontière droite ; 1 en fin de flux.
    pub confidence: f32,
}

pub type Percepts = SmallVec<[Percept; 4]>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Comptes, candidats et naissances mis à jour.
    Learn,
    /// Mesure : aucune mise à jour de compte, aucune naissance.
    Frozen,
}

#[derive(Clone, Copy, Debug)]
pub struct Params {
    pub seg_maxn: usize,
    pub vote_n: usize,
    pub threshold: u32,
    pub table: TableParams,
    pub candidate_cap: usize,
    pub chunk_min_count: u32,
    pub pmi_min: f64,
    pub emb_range: f32,
    pub emb_scale: f32,
}

impl Params {
    pub fn from_config(cfg: &Config) -> Self {
        let p = &cfg.perception;
        Self {
            seg_maxn: p.seg_maxn,
            vote_n: p.seg_vote_n,
            threshold: p.seg_threshold,
            table: TableParams {
                max_next: cfg.graph.max_next,
                count_cap: cfg.graph.count_cap,
                min_count: p.seg_min_count,
                growth: p.entropy_recompute_growth,
            },
            candidate_cap: p.candidate_cap,
            chunk_min_count: p.chunk_min_count,
            pmi_min: p.pmi_min,
            emb_range: cfg.learn.emb_init_range,
            emb_scale: cfg.graph.emb_quant_scale,
        }
    }

    /// Nombre maximal de votes : `vote_n` avant + `vote_n` arrière.
    pub fn max_votes(&self) -> u32 {
        2 * self.vote_n as u32
    }
}

/// Compteurs d'observation (pour le panneau et les rapports).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PerceptionStats {
    pub learned_bytes: u64,
    pub segments: u64,
    pub chunk_births: u64,
    pub chunk_wakes: u64,
}

pub struct Perception {
    p: Params,
    fwd: NgramTable,
    bwd: NgramTable,
    /// Occurrences de chaque octet appris : P(B) = byte_counts[B] / learned_bytes.
    byte_counts: Vec<u64>,
    /// Nombre de fois où un concept a été atteint comme préfixe pendant la composition
    /// d'un segment : c(A) dans P(B | A) = c(A·B) / c(A) (voir D-013).
    prefix_counts: HashMap<ConceptId, u64>,
    candidates: Candidates,
    stats: PerceptionStats,
    // --- flux courant ---
    /// Octets aux positions absolues [buf_start, pos).
    buf: Vec<u8>,
    buf_start: u64,
    pos: u64,
    /// Début du flux courant : aucun contexte ne traverse cette position.
    stream_start: u64,
    /// Début du segment en cours.
    seg_start: u64,
}

#[derive(Serialize, Deserialize)]
pub struct PerceptionImage {
    fwd: Vec<(u64, Entry)>,
    bwd: Vec<(u64, Entry)>,
    byte_counts: Vec<u64>,
    prefix_counts: Vec<(ConceptId, u64)>,
    candidates: CandidatesImage,
    stats: PerceptionStats,
    buf: Vec<u8>,
    buf_start: u64,
    pos: u64,
    stream_start: u64,
    seg_start: u64,
}

impl Perception {
    pub fn new(cfg: &Config) -> Self {
        Self::with_params(Params::from_config(cfg))
    }

    pub fn with_params(p: Params) -> Self {
        Self {
            p,
            fwd: NgramTable::default(),
            bwd: NgramTable::default(),
            byte_counts: vec![0; 256],
            prefix_counts: HashMap::new(),
            candidates: Candidates::default(),
            stats: PerceptionStats::default(),
            buf: Vec::new(),
            buf_start: 0,
            pos: 0,
            stream_start: 0,
            seg_start: 0,
        }
    }

    pub fn params(&self) -> &Params {
        &self.p
    }

    pub fn stats(&self) -> PerceptionStats {
        self.stats
    }

    pub fn table_sizes(&self) -> (usize, usize, usize) {
        (self.fwd.len(), self.bwd.len(), self.candidates.len())
    }

    pub fn approx_heap_bytes(&self) -> usize {
        self.fwd.heap_bytes() + self.bwd.heap_bytes() + self.candidates.len() * 48
    }

    /// Position absolue du prochain octet.
    pub fn pos(&self) -> u64 {
        self.pos
    }

    fn at(&self, abs: u64) -> u8 {
        self.buf[(abs - self.buf_start) as usize]
    }

    fn slice(&self, a: u64, b: u64) -> &[u8] {
        &self.buf[(a - self.buf_start) as usize..(b - self.buf_start) as usize]
    }

    /// Lit un octet. Renvoie les percepts des segments fermés par ce tick (souvent aucun :
    /// la frontière en i n'est décidée qu'une fois lus les `vote_n` octets qui la suivent).
    pub fn feed(
        &mut self,
        store: &mut MemStore,
        rng: &mut Pcg64,
        byte: u8,
        tick: Tick,
        mode: Mode,
    ) -> Percepts {
        self.buf.push(byte);
        self.pos += 1;
        if mode == Mode::Learn {
            self.learn_last_byte();
        }
        let mut out = Percepts::new();
        let t = self.pos - 1;
        let vn = self.p.vote_n as u64;
        if t > self.stream_start + vn {
            let i = t - vn;
            let v = self.votes_online(i);
            if v >= self.p.threshold {
                let conf = v as f32 / self.p.max_votes() as f32;
                self.close_segment(store, rng, i, conf, tick, mode, &mut out);
            }
        }
        self.trim();
        out
    }

    /// Fin du flux : décide les dernières frontières avec les votes disponibles, ferme le
    /// dernier segment (confiance 1) et oublie l'historique, pour qu'aucun contexte ne
    /// traverse deux flux.
    pub fn end_stream(
        &mut self,
        store: &mut MemStore,
        rng: &mut Pcg64,
        tick: Tick,
        mode: Mode,
    ) -> Percepts {
        let mut out = Percepts::new();
        let vn = self.p.vote_n as u64;
        let first = (self.stream_start + 1).max(self.pos.saturating_sub(vn));
        for i in first..self.pos {
            let v = self.votes_online(i);
            if v >= self.p.threshold {
                let conf = v as f32 / self.p.max_votes() as f32;
                self.close_segment(store, rng, i, conf, tick, mode, &mut out);
            }
        }
        if self.pos > self.seg_start {
            self.close_segment(store, rng, self.pos, 1.0, tick, mode, &mut out);
        }
        self.buf.clear();
        self.buf_start = self.pos;
        self.stream_start = self.pos;
        self.seg_start = self.pos;
        out
    }

    /// Votes de frontière pour chaque position d'un flux, sans rien modifier.
    /// `v[i]` est V(i) pour la frontière entre `bytes[i-1]` et `bytes[i]` ; `v[0] = 0`.
    /// Donne exactement les votes que `feed` + `end_stream` calculeraient en mode gelé.
    pub fn score_stream(&self, bytes: &[u8]) -> Vec<u32> {
        let end = bytes.len() as u64;
        let mut v = vec![0; bytes.len()];
        for i in 1..end {
            v[i as usize] = self.votes(|a, b| &bytes[a as usize..b as usize], 0, i, end);
        }
        v
    }

    fn votes_online(&self, i: u64) -> u32 {
        self.votes(|a, b| self.slice(a, b), self.stream_start, i, self.pos)
    }

    /// V(i) (Perception § 3), avec les octets du flux accessibles par `s(a, b)` = [a, b)
    /// pour `start ≤ a ≤ b ≤ end`. Un vote dont un contexte sort du flux ou a N < seg_min_count
    /// ne compte pas.
    fn votes<'a>(&self, s: impl Fn(u64, u64) -> &'a [u8], start: u64, i: u64, end: u64) -> u32 {
        let min = self.p.table.min_count;
        let gt = |a: Option<f32>, b: Option<f32>| matches!((a, b), (Some(a), Some(b)) if a > b);
        let mut v = 0;
        for n in 1..=self.p.vote_n as u64 {
            // Avant : H_fwd(s[i-n..i]) > H_fwd(s[i-n-1..i-1])
            if i > start + n {
                let a = self.fwd.entropy(key(s(i - n, i)), min);
                let b = self.fwd.entropy(key(s(i - n - 1, i - 1)), min);
                v += u32::from(gt(a, b));
            }
            // Arrière : H_bwd(s[i..i+n]) > H_bwd(s[i+1..i+n+1])
            if i + n < end {
                let a = self.bwd.entropy(key(s(i, i + n)), min);
                let b = self.bwd.entropy(key(s(i + 1, i + n + 1)), min);
                v += u32::from(gt(a, b));
            }
        }
        v
    }

    /// Mise à jour des comptes pour le dernier octet lu (position t) : pour chaque n,
    /// `fwd[s[t-n..t]]` voit s_t et `bwd[s[t-n+1..=t]]` voit s_{t-n}.
    fn learn_last_byte(&mut self) {
        let t = self.pos - 1;
        let b = self.at(t);
        for n in 1..=self.p.seg_maxn as u64 {
            if t < self.stream_start + n {
                break;
            }
            let kf = key(self.slice(t - n, t));
            let kb = key(self.slice(t - n + 1, t + 1));
            let before = self.at(t - n);
            self.fwd.observe(kf, b, &self.p.table);
            self.bwd.observe(kb, before, &self.p.table);
        }
        self.byte_counts[b as usize] += 1;
        self.stats.learned_bytes += 1;
    }

    /// Garde seulement les octets encore utiles : le segment en cours et la fenêtre des votes.
    fn trim(&mut self) {
        let window = (2 * self.p.vote_n + 2).max(self.p.seg_maxn + 1) as u64;
        let keep = self
            .seg_start
            .min(self.pos.saturating_sub(window))
            .max(self.buf_start);
        let drop = (keep - self.buf_start) as usize;
        if drop >= 4096 {
            self.buf.drain(..drop);
            self.buf_start = keep;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn close_segment(
        &mut self,
        store: &mut MemStore,
        rng: &mut Pcg64,
        end: u64,
        conf: f32,
        tick: Tick,
        mode: Mode,
        out: &mut Percepts,
    ) {
        let start = self.seg_start;
        let seg: SmallVec<[u8; 32]> = SmallVec::from_slice(self.slice(start, end));
        if mode == Mode::Learn {
            self.compose(store, rng, &seg, tick);
        }
        recognize(store, &seg, start, conf, out);
        self.seg_start = end;
        self.stats.segments += 1;
    }

    /// Perception § 4 : compose le segment de gauche à droite en chunks binaires
    /// ((a·b)·c)·d. Le premier chunk absent devient candidat, et naît si son compte atteint
    /// `chunk_min_count` et que PMI(A, B) ≥ `pmi_min`.
    fn compose(&mut self, store: &mut MemStore, rng: &mut Pcg64, seg: &[u8], tick: Tick) {
        let mut cur = ConceptId::from(seg[0]);
        *self.prefix_counts.entry(cur).or_default() += 1;
        for &x in &seg[1..] {
            let b = ConceptId::from(x);
            let found = match store.find(Kind::Chunk, &[cur, b]) {
                Some(id) => Some(id),
                None => store.find_archived(Kind::Chunk, &[cur, b]).inspect(|&id| {
                    store.wake(id, tick);
                    self.stats.chunk_wakes += 1;
                }),
            };
            if let Some(id) = found {
                if let Some(c) = store.get_mut(id) {
                    c.stats.uses = c.stats.uses.saturating_add(1);
                    c.stats.last_used = tick;
                }
                *self.prefix_counts.entry(id).or_default() += 1;
                cur = id;
                continue;
            }
            let n_ab = self.candidates.bump((cur, b), self.p.candidate_cap);
            if n_ab >= self.p.chunk_min_count && self.pmi(cur, b, n_ab) >= self.p.pmi_min {
                let emb = random_emb(rng, self.p.emb_range, self.p.emb_scale);
                store.insert(Concept::new(0, Kind::Chunk, smallvec![cur, b], emb, tick));
                self.candidates.remove((cur, b));
                self.stats.chunk_births += 1;
            }
            break;
        }
    }

    /// PMI(A, B) = log2 P(A·B) / (P(A) P(B)) = log2 [ (c(A·B) / c(A)) / P(B) ].
    pub fn pmi(&self, a: ConceptId, b: ConceptId, n_ab: u32) -> f64 {
        let c_a = self.prefix_counts.get(&a).copied().unwrap_or(0);
        let c_b = self.byte_counts.get(b as usize).copied().unwrap_or(0);
        if c_a == 0 || c_b == 0 || self.stats.learned_bytes == 0 {
            return f64::NEG_INFINITY;
        }
        pmi_from_counts(u64::from(n_ab), c_a, c_b, self.stats.learned_bytes)
    }

    // ---------- état durable ----------

    pub fn image(&self) -> PerceptionImage {
        let mut prefix: Vec<(ConceptId, u64)> =
            self.prefix_counts.iter().map(|(k, v)| (*k, *v)).collect();
        prefix.sort_unstable();
        PerceptionImage {
            fwd: self.fwd.to_sorted(),
            bwd: self.bwd.to_sorted(),
            byte_counts: self.byte_counts.clone(),
            prefix_counts: prefix,
            candidates: self.candidates.image(),
            stats: self.stats,
            buf: self.buf.clone(),
            buf_start: self.buf_start,
            pos: self.pos,
            stream_start: self.stream_start,
            seg_start: self.seg_start,
        }
    }

    pub fn from_image(cfg: &Config, img: PerceptionImage) -> Self {
        Self {
            p: Params::from_config(cfg),
            fwd: NgramTable::from_sorted(img.fwd),
            bwd: NgramTable::from_sorted(img.bwd),
            byte_counts: img.byte_counts,
            prefix_counts: img.prefix_counts.into_iter().collect(),
            candidates: Candidates::from_image(img.candidates),
            stats: img.stats,
            buf: img.buf,
            buf_start: img.buf_start,
            pos: img.pos,
            stream_start: img.stream_start,
            seg_start: img.seg_start,
        }
    }
}

/// PMI à partir des comptes : log2( (n_ab / c_a) / (c_b / n) ).
pub fn pmi_from_counts(n_ab: u64, c_a: u64, c_b: u64, n: u64) -> f64 {
    ((n_ab as f64 * n as f64) / (c_a as f64 * c_b as f64)).log2()
}

/// Perception § 4.5 : émet, de gauche à droite, le plus long chunk existant qui commence à
/// la position courante (recherche gloutonne dans `by_parts`) ; un octet non couvert est
/// émis comme atome.
pub fn recognize(store: &MemStore, seg: &[u8], abs_start: u64, conf: f32, out: &mut Percepts) {
    let mut p = 0;
    while p < seg.len() {
        let mut cur = ConceptId::from(seg[p]);
        let mut q = p + 1;
        while q < seg.len() {
            match store.find(Kind::Chunk, &[cur, ConceptId::from(seg[q])]) {
                Some(id) => {
                    cur = id;
                    q += 1;
                }
                None => break,
            }
        }
        out.push(Percept {
            concept: cur,
            span: (abs_start + p as u64, abs_start + q as u64),
            confidence: conf,
        });
        p = q;
    }
}

#[cfg(test)]
mod tests;
