//! Binaire `noeme` : train, eval, chat, inspect, snapshot.

use std::path::PathBuf;

use anyhow::bail;
use clap::{Parser, Subcommand};
use noeme_cli::{Engine, eval, run_random, train};
use noeme_core::Config;
use noeme_store::ConceptStore;

#[derive(Parser)]
#[command(
    name = "noeme",
    version,
    about = "Noème : graphe de concepts appris en continu"
)]
struct Cli {
    /// Fichier de paramètres.
    #[arg(long, global = true, default_value = "noeme.toml")]
    config: PathBuf,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Faire tourner la boucle d'apprentissage.
    Train {
        /// Graine (défaut : `run.seed` de la configuration).
        #[arg(long)]
        seed: Option<u64>,
        /// M0 : nombre de ticks d'octets aléatoires.
        #[arg(long, conflicts_with = "corpus", required_unless_present = "corpus")]
        random_bytes: Option<u64>,
        /// Langue d'E1 à lire (fichiers d'entraînement seulement), par ex. `french`.
        #[arg(long)]
        corpus: Option<String>,
        /// Retirer les blancs du corpus (jeu « sans espaces » de M1).
        #[arg(long, requires = "corpus")]
        unspaced: bool,
        /// Afficher le panneau d'observabilité en direct.
        #[arg(long)]
        tui: bool,
        /// Où écrire l'état final.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Recalculer les critères d'un jalon.
    Eval {
        milestone: String,
        #[arg(long)]
        seed: Option<u64>,
        /// M0 : ticks par exécution du test de déterminisme.
        #[arg(long, default_value_t = 1_000_000)]
        ticks: u64,
    },
    /// Dialoguer (à partir de M8).
    Chat,
    /// Afficher un concept : parties, prédictions, liens, statistiques.
    Inspect {
        id: u32,
        /// État sauvegardé à lire.
        #[arg(long)]
        state: PathBuf,
    },
    /// Résumer un état sauvegardé (tick, hachage, nombre de concepts).
    Snapshot { state: PathBuf },
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let cfg = || Config::load(&cli.config);
    match &cli.cmd {
        Cmd::Train {
            seed,
            random_bytes,
            corpus,
            unspaced,
            tui,
            out,
        } => {
            let cfg = cfg()?;
            let seed = seed.unwrap_or(cfg.run.seed);
            let engine = match (random_bytes, corpus) {
                (Some(n), _) => run_random(&cfg, seed, *n)?,
                (None, Some(lang)) => {
                    let mut e = Engine::new(cfg, seed);
                    if !train::train_e1(&mut e, lang, *unspaced, *tui)? {
                        println!("arrêt demandé");
                    }
                    e
                }
                (None, None) => unreachable!("clap exige l'une des deux sources"),
            };
            println!(
                "ticks {}  concepts {}  hachage {:016x}",
                engine.tick,
                engine.store.live_count(),
                engine.state_hash()?
            );
            if let Some(out) = out {
                engine.save(out)?;
                println!("état écrit dans {}", out.display());
            }
        }
        Cmd::Eval {
            milestone,
            seed,
            ticks,
        } => {
            let seed = seed.unwrap_or(0);
            let (report, cmd) = match milestone.to_ascii_uppercase().as_str() {
                "M0" => (
                    eval::m0(&cli.config, seed, *ticks)?,
                    format!(
                        "cargo run --release -p noeme-cli -- eval m0 --seed {seed} --ticks {ticks}"
                    ),
                ),
                "M1" => (
                    eval::m1::run(&cfg()?, seed)?,
                    format!("cargo run --release -p noeme-cli -- eval m1 --seed {seed}"),
                ),
                other => {
                    bail!("jalon {other} : pas encore construit (les jalons avancent dans l'ordre)")
                }
            };
            print!("{}", report.to_markdown(&cmd));
            if !report.passed() {
                bail!(
                    "{} : au moins un critère n'est pas atteint",
                    report.milestone
                );
            }
        }
        Cmd::Chat => bail!("`chat` arrive au jalon M8"),
        Cmd::Inspect { id, state } => {
            let engine = Engine::load(cfg()?, state)?;
            let Some(c) = engine.store.get(*id) else {
                bail!("concept {id} absent ou archivé")
            };
            println!(
                "concept {}  {:?}  parties {:?}",
                c.id,
                c.kind,
                c.parts.as_slice()
            );
            println!("stats  {:?}", c.stats);
            println!(
                "next   total {}  {:?}",
                c.next.total,
                &c.next.items[..c.next.items.len().min(16)]
            );
            println!(
                "prev   total {}  {:?}",
                c.prev.total,
                &c.prev.items[..c.prev.items.len().min(16)]
            );
            println!("liens  {:?}", c.links.as_slice());
            println!("enfants {:?}", engine.store.children(*id));
        }
        Cmd::Snapshot { state } => {
            let engine = Engine::load(cfg()?, state)?;
            println!(
                "tick {}  vivants {}  archivés {}  hachage {:016x}",
                engine.tick,
                engine.store.live_count(),
                engine.store.archived_count(),
                engine.state_hash()?
            );
        }
    }
    Ok(())
}
