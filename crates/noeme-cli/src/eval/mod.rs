//! `noeme eval <jalon>` : recalcule les critères d'acceptation d'un jalon.

use std::path::Path;
use std::time::Instant;

use noeme_core::Config;

use crate::{Engine, run_random};

pub mod m1;

pub struct Criterion {
    pub name: String,
    pub target: String,
    pub measured: String,
    pub ok: bool,
}

pub struct Report {
    pub milestone: &'static str,
    pub seed: u64,
    pub criteria: Vec<Criterion>,
    /// Mesures complémentaires (Markdown), affichées après le tableau.
    pub notes: String,
}

impl Report {
    pub fn passed(&self) -> bool {
        self.criteria.iter().all(|c| c.ok)
    }

    pub fn to_markdown(&self, command: &str) -> String {
        let mut s = String::from("| Critère | Visé | Mesuré | OK |\n| --- | --- | --- | --- |\n");
        for c in &self.criteria {
            s += &format!(
                "| {} | {} | {} | {} |\n",
                c.name,
                c.target,
                c.measured,
                if c.ok { "oui" } else { "**non**" }
            );
        }
        s += &format!("\nReproduire : `{command}`\n");
        if !self.notes.is_empty() {
            s += "\n";
            s += &self.notes;
        }
        s
    }
}

/// Critères de M0 (hors « cargo test vert », vérifié par `cargo test --workspace`).
pub fn m0(cfg_path: &Path, seed: u64, ticks: u64) -> anyhow::Result<Report> {
    let mut criteria = Vec::new();

    // 1. noeme.toml chargé, complet, conforme au document.
    let cfg = Config::load(cfg_path);
    let reference = Config::reference();
    let cfg_ok = matches!(&cfg, Ok(c) if *c == reference);
    criteria.push(Criterion {
        name: format!(
            "`{}` chargé avec toutes les valeurs par défaut",
            cfg_path.display()
        ),
        target: "identique à la référence, aucune clé manquante ou inconnue".into(),
        measured: match &cfg {
            Ok(c) if *c == reference => "identique".into(),
            Ok(_) => "valide mais différent de la référence".into(),
            Err(e) => format!("erreur : {e}"),
        },
        ok: cfg_ok,
    });
    let cfg = cfg.unwrap_or(reference);

    // 2. Déterminisme : deux exécutions, même graine, même hachage.
    let t0 = Instant::now();
    let mut a = run_random(&cfg, seed, ticks)?;
    let dt = t0.elapsed();
    let b = run_random(&cfg, seed, ticks)?;
    let (ha, hb) = (a.state_hash()?, b.state_hash()?);
    criteria.push(Criterion {
        name: format!("Deux exécutions de {ticks} ticks d'octets aléatoires, graine {seed}"),
        target: "même hachage final".into(),
        measured: format!(
            "{ha:016x} / {hb:016x} ({:.2} s par exécution)",
            dt.as_secs_f64()
        ),
        ok: ha == hb && a.tick == ticks,
    });

    // Une autre graine doit donner un autre état (le hachage n'est pas trivial).
    let c = run_random(&cfg, seed.wrapping_add(1), ticks.min(10_000))?;
    let d = run_random(&cfg, seed, ticks.min(10_000))?;
    let (hc, hd) = (c.state_hash()?, d.state_hash()?);
    criteria.push(Criterion {
        name: "Contrôle : graine différente".into(),
        target: "hachage différent".into(),
        measured: format!("{hc:016x} ≠ {hd:016x}"),
        ok: hc != hd,
    });

    // 3. Snapshot puis restauration = état identique, et la suite reste identique.
    let bytes = a.to_bytes()?;
    let mut restored = Engine::from_bytes(cfg.clone(), &bytes)?;
    let h_restored = restored.state_hash()?;
    let original = &mut a; // le moteur vivant, jamais sérialisé
    let mut env1 = noeme_env::RandomBytes::new(restored.fork_rng(), 10_000);
    let mut env2 = noeme_env::RandomBytes::new(original.fork_rng(), 10_000);
    restored.run_stream(&mut env1, 10_000, 4096)?;
    original.run_stream(&mut env2, 10_000, 4096)?;
    let continued = restored.state_hash()? == original.state_hash()?;
    criteria.push(Criterion {
        name: "Snapshot puis restauration".into(),
        target: "même hachage, et même suite sur 10 000 ticks".into(),
        measured: format!(
            "{ha:016x} → {h_restored:016x} ({} octets), suite {}",
            bytes.len(),
            if continued { "identique" } else { "divergente" }
        ),
        ok: h_restored == ha && continued,
    });

    Ok(Report {
        milestone: "M0",
        seed,
        criteria,
        notes: String::new(),
    })
}
