//! E1 — lecture de texte (Europarl FR/EN, corpus `europarl_raw` de nltk_data).
//!
//! Découpage obligatoire : 80 % entraînement, 10 % validation, 10 % test, **par fichier**,
//! dans l'ordre des noms de fichier (D-014). Le jeu « sans espaces » du critère M1 est
//! produit ici, côté monde : on retire les blancs ASCII et on garde la position des
//! frontières de mots comme vérité de référence. Le modèle ne voit que les octets.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail};
use noeme_core::Config;

use crate::Split;
use crate::leak::LeakGuard;

#[derive(Clone, Debug)]
pub struct CorpusFile {
    pub name: String,
    pub bytes: Vec<u8>,
}

/// Les fichiers d'une langue, triés par nom.
pub fn load_language(root: &Path, language: &str) -> anyhow::Result<Vec<CorpusFile>> {
    let dir = root.join(language);
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
        .with_context(|| {
            format!(
                "corpus introuvable : {} (lancer envs/fetch_europarl.sh)",
                dir.display()
            )
        })?
        .map(|e| e.map(|e| e.path()))
        .collect::<Result<_, _>>()?;
    paths.retain(|p| p.is_file());
    paths.sort();
    if paths.is_empty() {
        bail!("aucun fichier dans {}", dir.display());
    }
    paths
        .into_iter()
        .map(|p| {
            let bytes = std::fs::read(&p).with_context(|| format!("lecture de {}", p.display()))?;
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            Ok(CorpusFile { name, bytes })
        })
        .collect()
}

#[derive(Clone, Debug)]
pub struct SplitFiles {
    pub train: Vec<CorpusFile>,
    pub validation: Vec<CorpusFile>,
    pub test: Vec<CorpusFile>,
}

impl SplitFiles {
    pub fn get(&self, s: Split) -> &[CorpusFile] {
        match s {
            Split::Train => &self.train,
            Split::Validation => &self.validation,
            Split::Test => &self.test,
        }
    }

    /// Garde anti-fuite construite sur les fichiers de test.
    pub fn leak_guard(&self) -> LeakGuard {
        LeakGuard::new(self.test.iter().map(|f| f.bytes.as_slice()))
    }

    /// Fichiers d'entraînement et de validation, vérifiés par la garde anti-fuite.
    pub fn checked(&self, s: Split) -> anyhow::Result<&[CorpusFile]> {
        if s != Split::Test {
            let guard = self.leak_guard();
            for f in self.get(s) {
                guard.check(&f.name, &f.bytes)?;
            }
        }
        Ok(self.get(s))
    }
}

/// Découpe par fichier, dans l'ordre : les premiers `train_share` pour l'entraînement, les
/// `val_share` suivants pour la validation, le reste pour le test (au moins 1 fichier chacun).
pub fn split_by_file(
    files: Vec<CorpusFile>,
    train_share: f64,
    val_share: f64,
) -> anyhow::Result<SplitFiles> {
    let n = files.len();
    if n < 3 {
        bail!(
            "{n} fichiers : il en faut au moins 3 pour un découpage entraînement / validation / test"
        );
    }
    let n_train = ((n as f64 * train_share).round() as usize).clamp(1, n - 2);
    let n_val = ((n as f64 * val_share).round() as usize).clamp(1, n - n_train - 1);
    let mut it = files.into_iter();
    let train = it.by_ref().take(n_train).collect();
    let validation = it.by_ref().take(n_val).collect();
    let test = it.collect();
    Ok(SplitFiles {
        train,
        validation,
        test,
    })
}

pub fn load_split(cfg: &Config, language: &str) -> anyhow::Result<SplitFiles> {
    let files = load_language(Path::new(&cfg.env.e1_dir), language)?;
    split_by_file(files, cfg.env.e1_train_share, cfg.env.e1_val_share)
}

/// Flux sans blancs et frontières de mots de référence.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Unspaced {
    pub bytes: Vec<u8>,
    /// Positions i (1 ≤ i < len) telles qu'un blanc séparait `bytes[i-1]` et `bytes[i]`.
    pub boundaries: Vec<usize>,
}

/// Retire les blancs ASCII (espace, tabulation, fins de ligne…) et note les frontières.
/// Les fichiers sont concaténés : la fin d'un fichier est une frontière.
pub fn unspace<'a>(files: impl IntoIterator<Item = &'a [u8]>) -> Unspaced {
    let mut out = Unspaced::default();
    for f in files {
        let mut gap = true;
        for &b in f {
            if b.is_ascii_whitespace() {
                gap = true;
            } else {
                if gap && !out.bytes.is_empty() && out.boundaries.last() != Some(&out.bytes.len()) {
                    out.boundaries.push(out.bytes.len());
                }
                gap = false;
                out.bytes.push(b);
            }
        }
    }
    out
}

/// Le texte d'une partie du corpus, sans blancs.
pub fn unspaced(split: &SplitFiles, s: Split) -> anyhow::Result<Unspaced> {
    Ok(unspace(
        split.checked(s)?.iter().map(|f| f.bytes.as_slice()),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, s: &str) -> CorpusFile {
        CorpusFile {
            name: name.into(),
            bytes: s.as_bytes().to_vec(),
        }
    }

    #[test]
    fn unspace_marks_word_boundaries() {
        let u = unspace([b" le grand  bogue\n".as_slice(), b"de l' an".as_slice()]);
        assert_eq!(u.bytes, b"legrandboguedel'an");
        assert_eq!(u.boundaries, vec![2, 7, 12, 14, 16]);
    }

    #[test]
    fn split_is_by_file_and_in_order() {
        let files: Vec<_> = (0..10).map(|i| file(&format!("f{i}"), "x")).collect();
        let s = split_by_file(files, 0.8, 0.1).unwrap();
        let names = |v: &[CorpusFile]| v.iter().map(|f| f.name.clone()).collect::<Vec<_>>();
        assert_eq!(
            names(&s.train),
            (0..8).map(|i| format!("f{i}")).collect::<Vec<_>>()
        );
        assert_eq!(names(&s.validation), vec!["f8"]);
        assert_eq!(names(&s.test), vec!["f9"]);
    }

    #[test]
    fn leaked_test_file_is_refused() {
        let s = split_by_file(
            vec![file("a", "un"), file("b", "deux"), file("c", "un")],
            0.4,
            0.3,
        )
        .unwrap();
        // « c » (test) a le même contenu que « a » (entraînement).
        assert!(s.checked(Split::Train).is_err());
        assert!(s.checked(Split::Validation).is_ok());
    }
}
