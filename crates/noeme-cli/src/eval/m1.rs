//! M1 — Perception : F1 des frontières de mots sur Europarl FR sans espaces.
//!
//! Protocole :
//! 1. entraînement en ligne sur les fichiers d'entraînement, un flux par fichier ;
//! 2. apprentissage gelé ; votes de frontière sur la validation, seuil choisi dans
//!    [seg_threshold_min ; seg_threshold_max] au meilleur F1 de validation ;
//! 3. F1 sur le test avec ce seuil, et seulement celui-là.

use std::fmt::Write as _;
use std::time::Instant;

use noeme_core::{Config, Kind};
use noeme_env::Split;
use noeme_env::e1::{self, SplitFiles, Unspaced};
use noeme_perception::{Mode, Perception};
use noeme_store::ConceptStore;
use rand::SeedableRng;
use rand::seq::SliceRandom;
use rand_pcg::Pcg64;

use super::{Criterion, Report};
use crate::Engine;

/// Vrais positifs, faux positifs, faux négatifs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub tp: u64,
    pub fp: u64,
    pub fn_: u64,
}

impl Counts {
    pub fn add(&mut self, o: Counts) {
        self.tp += o.tp;
        self.fp += o.fp;
        self.fn_ += o.fn_;
    }

    /// P = justes / posées ; R = justes / vraies ; F1 = 2PR / (P + R).
    pub fn prf(&self) -> (f64, f64, f64) {
        let p = if self.tp + self.fp == 0 {
            0.0
        } else {
            self.tp as f64 / (self.tp + self.fp) as f64
        };
        let r = if self.tp + self.fn_ == 0 {
            0.0
        } else {
            self.tp as f64 / (self.tp + self.fn_) as f64
        };
        let f = if p + r == 0.0 {
            0.0
        } else {
            2.0 * p * r / (p + r)
        };
        (p, r, f)
    }
}

/// Compare les frontières posées (V(i) ≥ θ) aux frontières de référence d'un flux.
pub fn boundary_counts(votes: &[u32], gold: &[usize], theta: u32) -> Counts {
    let mut is_gold = vec![false; votes.len()];
    for &g in gold {
        is_gold[g] = true;
    }
    let mut c = Counts::default();
    for i in 1..votes.len() {
        match (votes[i] >= theta, is_gold[i]) {
            (true, true) => c.tp += 1,
            (true, false) => c.fp += 1,
            (false, true) => c.fn_ += 1,
            (false, false) => {}
        }
    }
    c
}

/// Un flux par fichier : aucun contexte ne traverse deux fichiers.
fn streams(split: &SplitFiles, s: Split) -> anyhow::Result<Vec<Unspaced>> {
    Ok(split
        .checked(s)?
        .iter()
        .map(|f| e1::unspace([f.bytes.as_slice()]))
        .collect())
}

struct Trained {
    engine: Engine,
    seconds: f64,
    bytes: u64,
}

fn train(cfg: &Config, seed: u64, train: &[Unspaced]) -> anyhow::Result<Trained> {
    let mut engine = Engine::new(cfg.clone(), seed);
    let t0 = Instant::now();
    let mut bytes = 0;
    for f in train {
        engine.read_stream(&f.bytes)?;
        bytes += f.bytes.len() as u64;
    }
    engine.mode = Mode::Frozen;
    Ok(Trained {
        engine,
        seconds: t0.elapsed().as_secs_f64(),
        bytes,
    })
}

fn votes(p: &Perception, s: &[Unspaced]) -> Vec<Vec<u32>> {
    s.iter().map(|f| p.score_stream(&f.bytes)).collect()
}

fn counts_at(votes: &[Vec<u32>], s: &[Unspaced], theta: u32) -> Counts {
    let mut c = Counts::default();
    for (v, f) in votes.iter().zip(s) {
        c.add(boundary_counts(v, &f.boundaries, theta));
    }
    c
}

fn permute(s: &[Unspaced], perm: &[u8]) -> Vec<Unspaced> {
    s.iter()
        .map(|f| Unspaced {
            bytes: f.bytes.iter().map(|&b| perm[b as usize]).collect(),
            boundaries: f.boundaries.clone(),
        })
        .collect()
}

fn printable(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace('|', "\\|")
}

/// Octets couverts par un concept (atomes et chunks).
fn spell(store: &noeme_store::MemStore, id: u32, out: &mut Vec<u8>) {
    match store.get(id) {
        Some(c) if c.kind == Kind::Atom => out.push(id as u8),
        Some(c) => {
            for &p in c.parts.clone().iter() {
                spell(store, p, out);
            }
        }
        None => {}
    }
}

pub fn run(cfg: &Config, seed: u64) -> anyhow::Result<Report> {
    let split = e1::load_split(cfg, "french")?;
    let tr = streams(&split, Split::Train)?;
    let va = streams(&split, Split::Validation)?;
    let te: Vec<Unspaced> = split
        .test
        .iter()
        .map(|f| e1::unspace([f.bytes.as_slice()]))
        .collect();
    let names = |s: Split| {
        split
            .get(s)
            .iter()
            .map(|f| f.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };

    // 1. Entraînement.
    let a = train(cfg, seed, &tr)?;
    let p = &a.engine.perception;

    // 2. Seuil choisi sur la validation.
    let pc = &cfg.perception;
    let v_val = votes(p, &va);
    let mut val_table = Vec::new();
    for theta in pc.seg_threshold_min..=pc.seg_threshold_max {
        val_table.push((theta, counts_at(&v_val, &va, theta).prf()));
    }
    // Meilleur F1 de validation ; à égalité, le plus petit seuil.
    let (theta, _) = val_table
        .iter()
        .copied()
        .fold(None::<(u32, f64)>, |best, (t, (_, _, f))| match best {
            Some((_, bf)) if bf >= f => best,
            _ => Some((t, f)),
        })
        .expect("plage de seuils non vide");

    // 3. Test, au seuil retenu.
    let v_test = votes(p, &te);
    let test_counts = counts_at(&v_test, &te, theta);
    let (tp, tr_, tf) = test_counts.prf();
    let gold_total: usize = te.iter().map(|f| f.boundaries.len()).sum();
    let positions: usize = te.iter().map(|f| f.bytes.len().saturating_sub(1)).sum();
    let density = gold_total as f64 / positions as f64;

    let mut criteria = vec![Criterion {
        name: "F1 des frontières de mots, test Europarl FR sans espaces".into(),
        target: "≥ 63 % (objectif 70 %)".into(),
        measured: format!(
            "{:.2} % (P {:.2} %, R {:.2} %, θ = {theta})",
            100.0 * tf,
            100.0 * tp,
            100.0 * tr_
        ),
        ok: tf >= 0.63,
    }];
    criteria.push(Criterion {
        name: "Seuil choisi sur la validation".into(),
        target: format!(
            "θ ∈ [{} ; {}], choisi sans voir le test",
            pc.seg_threshold_min, pc.seg_threshold_max
        ),
        measured: format!(
            "θ = {theta}, meilleur F1 de validation ({})",
            names(Split::Validation)
        ),
        ok: (pc.seg_threshold_min..=pc.seg_threshold_max).contains(&theta),
    });

    // 4. Aucun traitement spécifique aux espaces ou à la langue : renommer les 256 octets par
    // une permutation aléatoire doit donner exactement les mêmes votes.
    let mut perm: Vec<u8> = (0..=255).collect();
    perm.shuffle(&mut Pcg64::seed_from_u64(seed ^ 0x9e37_79b9_7f4a_7c15));
    let b = train(cfg, seed, &permute(&tr, &perm))?;
    let v_perm = votes(&b.engine.perception, &permute(&te, &perm));
    let same_votes = v_perm == v_test;
    let same_concepts = b.engine.store.id_count() == a.engine.store.id_count();
    criteria.push(Criterion {
        name: "Aucun traitement spécifique aux espaces ou à la langue".into(),
        target: "octets renommés par une permutation → mêmes votes, mêmes naissances".into(),
        measured: format!(
            "votes {} ; {} concepts dans les deux cas",
            if same_votes {
                "identiques"
            } else {
                "différents"
            },
            a.engine.store.id_count()
        ),
        ok: same_votes && same_concepts,
    });

    // 5. Déterminisme.
    let c = train(cfg, seed, &tr)?;
    let (ha, hc) = (a.engine.state_hash()?, c.engine.state_hash()?);
    criteria.push(Criterion {
        name: format!("Déterminisme : deux entraînements, graine {seed}"),
        target: "même hachage d'état".into(),
        measured: format!("{ha:016x} / {hc:016x}"),
        ok: ha == hc,
    });

    // 6. Non-fuite (vérifiée par le chargeur : `streams` refuse un fichier de test).
    criteria.push(Criterion {
        name: "Non-fuite".into(),
        target: "aucun fichier de test parmi l'entraînement et la validation".into(),
        measured: format!(
            "garde de {} empreinte(s) ; entraînement : {} ; validation : {} ; test : {}",
            split.leak_guard().len(),
            names(Split::Train),
            names(Split::Validation),
            names(Split::Test)
        ),
        ok: true,
    });

    // ---- mesures complémentaires ----
    let mut notes = String::new();
    let st = p.stats();
    let (nf, nb, nc) = p.table_sizes();
    let chunks: Vec<_> = a
        .engine
        .store
        .iter()
        .filter(|c| c.kind == Kind::Chunk)
        .collect();
    let mut lens: Vec<usize> = Vec::with_capacity(chunks.len());
    for c in &chunks {
        let mut b = Vec::new();
        spell(&a.engine.store, c.id, &mut b);
        lens.push(b.len());
    }
    let mean_len = lens.iter().sum::<usize>() as f64 / lens.len().max(1) as f64;
    writeln!(notes, "### Choix du seuil (validation)\n")?;
    writeln!(notes, "| θ | P | R | F1 |\n| --- | --- | --- | --- |")?;
    for (t, (pp, rr, ff)) in &val_table {
        let mark = if *t == theta { " ← retenu" } else { "" };
        writeln!(
            notes,
            "| {t}{mark} | {:.2} % | {:.2} % | {:.2} % |",
            100.0 * pp,
            100.0 * rr,
            100.0 * ff
        )?;
    }
    writeln!(notes, "\n### Test\n")?;
    writeln!(
        notes,
        "- {} frontières posées, {} justes, {} vraies frontières sur {} positions.",
        test_counts.tp + test_counts.fp,
        test_counts.tp,
        gold_total,
        positions
    )?;
    writeln!(
        notes,
        "- Repère hasard : poser une frontière au hasard avec la densité réelle ({:.2} %) donne un F1 attendu de {:.2} %.",
        100.0 * density,
        100.0 * density
    )?;
    writeln!(notes, "\n### Entraînement\n")?;
    writeln!(
        notes,
        "- {} octets sans blancs ({} fichiers), lus en {:.2} s, soit {:.2} Mo/s sur 1 thread.",
        a.bytes,
        tr.len(),
        a.seconds,
        a.bytes as f64 / a.seconds / 1e6
    )?;
    writeln!(
        notes,
        "- Tables : {nf} contextes avant, {nb} contextes arrière, {nc} candidats en attente ; ~{} Mo.",
        p.approx_heap_bytes() / 1_000_000
    )?;
    writeln!(
        notes,
        "- {} segments, {} chunks nés (longueur moyenne {:.2} octets), soit {:.4} concept par octet.",
        st.segments,
        st.chunk_births,
        mean_len,
        st.chunk_births as f64 / a.bytes as f64
    )?;
    // Les chunks les plus utilisés, pour juger à l'œil de ce qui a été appris.
    let mut top: Vec<_> = chunks.iter().map(|c| (c.stats.uses, c.id)).collect();
    top.sort_unstable_by(|x, y| y.cmp(x));
    let shown: Vec<String> = top
        .iter()
        .take(30)
        .map(|&(u, id)| {
            let mut b = Vec::new();
            spell(&a.engine.store, id, &mut b);
            format!("`{}` ({u})", printable(&b))
        })
        .collect();
    writeln!(notes, "- Chunks les plus utilisés : {}.", shown.join(", "))?;
    let mut segs = Vec::new();
    {
        // Segmentation du début du test, telle que la Perception la voit (gelée).
        let f = &te[0];
        let v = &v_test[0];
        let mut start = 0;
        let cuts = (1..f.bytes.len().min(400)).filter(|&i| v[i] >= theta);
        for i in cuts {
            segs.push(printable(&f.bytes[start..i]));
            start = i;
        }
    }
    writeln!(
        notes,
        "- Début du test segmenté (θ = {theta}) : {}",
        segs.join(" · ")
    )?;

    Ok(Report {
        milestone: "M1",
        seed,
        criteria,
        notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn f1_by_hand() {
        // positions 1..5 ; posées : 1, 3, 4 ; vraies : 1, 2, 4
        // VP = 2 (1, 4), FP = 1 (3), FN = 1 (2) → P = R = 2/3, F1 = 2/3
        let votes = [0, 9, 0, 9, 9, 0];
        let c = boundary_counts(&votes, &[1, 2, 4], 7);
        assert_eq!(
            c,
            Counts {
                tp: 2,
                fp: 1,
                fn_: 1
            }
        );
        let (p, r, f) = c.prf();
        assert!(
            (p - 2.0 / 3.0).abs() < 1e-12
                && (r - 2.0 / 3.0).abs() < 1e-12
                && (f - 2.0 / 3.0).abs() < 1e-12
        );
        assert_eq!(Counts::default().prf(), (0.0, 0.0, 0.0));
    }
}
