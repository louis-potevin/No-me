//! `noeme train` sur un corpus : lecture fichier par fichier, avec le panneau en direct
//! ou des lignes de progression.

use std::time::Instant;

use noeme_core::Kind;
use noeme_env::Split;
use noeme_env::e1;
use noeme_perception::Percepts;
use noeme_store::KINDS;
use noeme_tui::{Metrics, Panel};

use crate::Engine;

/// Derniers segments perçus, rendus lisibles (au plus `cap`).
struct Recent {
    items: std::collections::VecDeque<String>,
    cap: usize,
}

impl Recent {
    fn push(&mut self, bytes: &[u8], file_start: u64, percepts: &Percepts) {
        if percepts.is_empty() {
            return;
        }
        let (a, b) = (
            percepts[0].span.0 - file_start,
            percepts[percepts.len() - 1].span.1 - file_start,
        );
        let text = String::from_utf8_lossy(&bytes[a as usize..b as usize]).into_owned();
        if self.items.len() == self.cap {
            self.items.pop_front();
        }
        self.items.push_back(text);
    }
}

pub fn metrics(
    e: &Engine,
    source: &str,
    elapsed: f64,
    start_tick: u64,
    start_births: u64,
    recent: &[String],
) -> Metrics {
    let st = e.perception.stats();
    let (fwd, bwd, cand) = e.perception.table_sizes();
    let minutes = (elapsed / 60.0).max(1e-9);
    Metrics {
        source: source.to_string(),
        tick: e.tick,
        elapsed_s: elapsed,
        ticks_per_s: (e.tick - start_tick) as f64 / elapsed.max(1e-9),
        concepts: KINDS
            .iter()
            .filter(|k| matches!(k, Kind::Atom | Kind::Chunk) || e.store.count_of(**k) > 0)
            .map(|k| (format!("{k:?}"), e.store.count_of(*k)))
            .collect(),
        archived: e.store.archived_count() as u64,
        chunk_births_per_min: (st.chunk_births - start_births) as f64 / minutes,
        segments: st.segments,
        contexts_fwd: fwd as u64,
        contexts_bwd: bwd as u64,
        candidates: cand as u64,
        ram_mb: e.perception.approx_heap_bytes() as f64 / 1e6,
        recent_segments: recent.to_vec(),
        pending: [
            ("bits par octet", "M2"),
            ("fusions / oublis", "M3"),
            ("espace de travail", "M5"),
            ("provenance", "M5"),
            ("réussite par famille", "M4"),
            ("VRAM / SSD", "M7"),
        ]
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect(),
    }
}

/// Lit les fichiers d'entraînement d'une langue d'E1. Renvoie faux si arrêté avant la fin.
pub fn train_e1(e: &mut Engine, language: &str, unspaced: bool, tui: bool) -> anyhow::Result<bool> {
    let split = e1::load_split(&e.cfg, language)?;
    let files = split.checked(Split::Train)?;
    let refresh = std::time::Duration::from_millis(e.cfg.run.tui_refresh_ms);
    let mut panel = if tui { Some(Panel::open()?) } else { None };
    let mut recent = Recent {
        items: Default::default(),
        cap: 40,
    };
    let (t0, tick0, births0) = (Instant::now(), e.tick, e.perception.stats().chunk_births);
    let mut last = Instant::now();
    for f in files {
        let bytes = if unspaced {
            e1::unspace([f.bytes.as_slice()]).bytes
        } else {
            f.bytes.clone()
        };
        let source = format!("{language}/{}", f.name);
        let file_start = e.perception.pos();
        for &b in &bytes {
            let p = e.step_byte(b)?;
            recent.push(&bytes, file_start, &p);
            if last.elapsed() >= refresh {
                last = Instant::now();
                let items: Vec<String> = recent.items.iter().cloned().collect();
                let m = metrics(
                    e,
                    &source,
                    t0.elapsed().as_secs_f64(),
                    tick0,
                    births0,
                    &items,
                );
                match panel.as_mut() {
                    Some(panel) => {
                        panel.draw(&m)?;
                        if panel.quit_requested()? {
                            e.end_stream();
                            return Ok(false);
                        }
                    }
                    None => eprintln!(
                        "{source}  tick {}  {:.0} octets/s  chunks {}  segments {}",
                        m.tick,
                        m.ticks_per_s,
                        e.store.count_of(Kind::Chunk),
                        m.segments
                    ),
                }
            }
        }
        let p = e.end_stream();
        recent.push(&bytes, file_start, &p);
    }
    Ok(true)
}
