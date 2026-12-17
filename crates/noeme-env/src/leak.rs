//! Test de non-fuite (« Protocole de tests ») : un hachage de chaque exemple de test est
//! stocké ; le chargeur d'entraînement échoue s'il en rencontre un.

use std::collections::BTreeSet;

use anyhow::bail;
use noeme_core::hash::fnv1a64;

#[derive(Clone, Debug, Default)]
pub struct LeakGuard {
    test: BTreeSet<u64>,
}

impl LeakGuard {
    pub fn new<'a>(test_examples: impl IntoIterator<Item = &'a [u8]>) -> Self {
        Self {
            test: test_examples.into_iter().map(fnv1a64).collect(),
        }
    }

    pub fn len(&self) -> usize {
        self.test.len()
    }

    pub fn is_empty(&self) -> bool {
        self.test.is_empty()
    }

    /// Échoue si `example` est un exemple de test.
    pub fn check(&self, what: &str, example: &[u8]) -> anyhow::Result<()> {
        if self.test.contains(&fnv1a64(example)) {
            bail!("fuite de données : {what} est un exemple du jeu de test");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_test_examples() {
        let g = LeakGuard::new([b"secret".as_slice(), b"autre".as_slice()]);
        assert_eq!(g.len(), 2);
        assert!(g.check("x", b"secret").is_err());
        assert!(g.check("x", b"secret ").is_ok());
    }
}
