//! Environnements vérifiables et curriculum (« Curriculum et environnements vérifiables »).
//!
//! - interface commune [`Env`] ;
//! - [`RandomBytes`] : flux aléatoire du critère de déterminisme (M0) ;
//! - [`e1`] : lecture de texte, Europarl (M1–M3) ;
//! - [`leak`] : garde contre la fuite des données de test.
//!
//! E2 à E6 arrivent avec leurs jalons.

pub mod e1;
pub mod leak;

use noeme_core::Outcome;
use rand::RngCore;
use rand_pcg::Pcg64;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Split {
    Train,
    Validation,
    Test,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub id: u64,
    /// Ce que la Perception lit.
    pub input: Vec<u8>,
    /// Paires d'exemple (induction).
    pub examples: Vec<(Vec<u8>, Vec<u8>)>,
    /// Paramètre du générateur.
    pub difficulty: f32,
}

/// Sortie d'un épisode, telle que l'environnement la vérifie.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Output {
    pub bytes: Vec<u8>,
}

pub trait Env {
    fn name(&self) -> &str;
    /// Flux à lire (peut être vide) ; `None` quand le flux est épuisé.
    fn next_stream(&mut self, n: usize) -> Option<Vec<u8>>;
    fn next_task(&mut self, rng: &mut Pcg64) -> Option<Task>;
    fn verify(&self, task: &Task, output: &Output) -> Outcome;
    fn split(&self) -> Split;
}

/// Flux d'octets uniformes, de longueur fixée, tirés d'un Pcg64 propre à l'environnement.
/// Aucune tâche. Sert au critère de déterminisme de M0.
pub struct RandomBytes {
    rng: Pcg64,
    remaining: u64,
}

impl RandomBytes {
    pub fn new(rng: Pcg64, len: u64) -> Self {
        Self {
            rng,
            remaining: len,
        }
    }
}

impl Env for RandomBytes {
    fn name(&self) -> &str {
        "random-bytes"
    }

    fn next_stream(&mut self, n: usize) -> Option<Vec<u8>> {
        if self.remaining == 0 {
            return None;
        }
        let k = (n as u64).min(self.remaining) as usize;
        let mut buf = vec![0u8; k];
        self.rng.fill_bytes(&mut buf);
        self.remaining -= k as u64;
        Some(buf)
    }

    fn next_task(&mut self, _rng: &mut Pcg64) -> Option<Task> {
        None
    }

    fn verify(&self, _task: &Task, _output: &Output) -> Outcome {
        Outcome {
            r: -1.0,
            wrong: Vec::new(),
            right: Vec::new(),
        }
    }

    fn split(&self) -> Split {
        Split::Train
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    #[test]
    fn random_bytes_is_bounded_and_seeded() {
        let mut a = RandomBytes::new(Pcg64::seed_from_u64(3), 10);
        let mut b = RandomBytes::new(Pcg64::seed_from_u64(3), 10);
        let x = a.next_stream(7).unwrap();
        assert_eq!(x, b.next_stream(7).unwrap());
        assert_eq!(a.next_stream(7).unwrap().len(), 3);
        assert_eq!(a.next_stream(7), None);
    }
}
