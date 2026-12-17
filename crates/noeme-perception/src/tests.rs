use super::*;
use noeme_core::Config;
use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};

fn cfg() -> Config {
    Config::reference()
}

fn new_store(cfg: &Config) -> (MemStore, Pcg64) {
    let mut rng = Pcg64::seed_from_u64(11);
    let store = MemStore::new(cfg, &mut rng);
    (store, rng)
}

fn learn(p: &mut Perception, store: &mut MemStore, rng: &mut Pcg64, bytes: &[u8]) -> Vec<Percept> {
    let mut out = Vec::new();
    for (t, &b) in bytes.iter().enumerate() {
        out.extend(p.feed(store, rng, b, t as u64, Mode::Learn));
    }
    out.extend(p.end_stream(store, rng, bytes.len() as u64, Mode::Learn));
    out
}

/// Texte synthétique : mots d'un vocabulaire aléatoire, concaténés sans séparateur.
/// `vocab_seed` fixe le vocabulaire, `seed` le texte : deux flux de même `vocab_seed`
/// parlent la même « langue ».
fn synthetic(
    vocab_seed: u64,
    seed: u64,
    alphabet: &[u8],
    vocab: usize,
    len: usize,
) -> (Vec<u8>, Vec<usize>) {
    let mut vrng = Pcg64::seed_from_u64(vocab_seed);
    let words: Vec<Vec<u8>> = (0..vocab)
        .map(|_| {
            (0..vrng.random_range(2..8))
                .map(|_| alphabet[vrng.random_range(0..alphabet.len())])
                .collect()
        })
        .collect();
    let mut rng = Pcg64::seed_from_u64(seed);
    let mut text = Vec::new();
    let mut bounds = Vec::new();
    while text.len() < len {
        // Loi de type Zipf : les premiers mots reviennent plus souvent.
        let r: f64 = rng.random();
        let w = &words[((r * r * r) * vocab as f64) as usize];
        if !text.is_empty() {
            bounds.push(text.len());
        }
        text.extend_from_slice(w);
    }
    (text, bounds)
}

#[test]
fn votes_by_hand() {
    // vote_n = 1, contextes de 1 à 2 octets, aucun seuil de compte.
    // Flux appris « abac » :
    //   fwd  a→{b,c}  b→{a}           bwd  b←{a}  a←{b}  c←{a}
    // V(1) a|b : avant impossible (i < 2) ; arrière H(b)=0 > H(a)=0 ? non → 0
    // V(2) b|a : avant H(b)=0 > H(a)=1 ? non ; arrière H(a)=0 > H(c)=0 ? non → 0
    // V(3) a|c : avant H(a)=1 > H(b)=0 ? oui ; arrière hors flux → 1
    let c = cfg();
    let mut params = Params::from_config(&c);
    params.vote_n = 1;
    params.seg_maxn = 2;
    params.threshold = 1;
    params.table.min_count = 1;
    let mut p = Perception::with_params(params);
    let (mut store, mut rng) = new_store(&c);
    learn(&mut p, &mut store, &mut rng, b"abac");
    assert_eq!(p.score_stream(b"abac"), vec![0, 0, 0, 1]);
}

#[test]
fn pmi_by_hand() {
    // c(A·B) = 5, c(A) = 10, c(B) = 100, N = 1000 : log2(5 · 1000 / (10 · 100)) = log2 5
    assert!((pmi_from_counts(5, 10, 100, 1000) - 5f64.log2()).abs() < 1e-12);
    // Indépendance : P(B|A) = P(B) → 0
    assert!(pmi_from_counts(1, 10, 100, 1000).abs() < 1e-12);
}

#[test]
fn recognize_is_greedy_longest_prefix() {
    let c = cfg();
    let (mut store, _) = new_store(&c);
    let ab = store.insert(Concept::new(0, Kind::Chunk, smallvec![97, 98], [0; 64], 0));
    let abc = store.insert(Concept::new(0, Kind::Chunk, smallvec![ab, 99], [0; 64], 0));
    let mut out = Percepts::new();
    recognize(&store, b"abcabx", 100, 0.7, &mut out);
    let got: Vec<_> = out.iter().map(|p| (p.concept, p.span)).collect();
    assert_eq!(
        got,
        vec![(abc, (100, 103)), (ab, (103, 105)), (120, (105, 106))]
    );
    assert!(out.iter().all(|p| p.confidence == 0.7));
}

#[test]
fn contexts_never_cross_streams() {
    let c = cfg();
    let mut p = Perception::new(&c);
    let (mut store, mut rng) = new_store(&c);
    learn(&mut p, &mut store, &mut rng, b"ab");
    learn(&mut p, &mut store, &mut rng, b"cd");
    assert!(p.fwd.get(ngram::key(b"b")).is_none());
    assert!(p.bwd.get(ngram::key(b"c")).is_none());
    assert!(p.fwd.get(ngram::key(b"c")).is_some());
}

#[test]
fn online_frozen_equals_score_stream() {
    let c = cfg();
    let (train, _) = synthetic(1, 1, b"abcdefghijklmnop", 60, 40_000);
    let (test, _) = synthetic(1, 2, b"abcdefghijklmnop", 60, 5_000);
    let mut p = Perception::new(&c);
    let (mut store, mut rng) = new_store(&c);
    learn(&mut p, &mut store, &mut rng, &train);
    let votes = p.score_stream(&test);
    let mut online = Vec::new();
    let mut ends = Vec::new();
    let start = p.pos();
    let segments_before = p.stats().segments;
    for (t, &b) in test.iter().enumerate() {
        let before = p.stats().segments;
        online.extend(p.feed(&mut store, &mut rng, b, t as u64, Mode::Frozen));
        if p.stats().segments > before {
            ends.push(online.last().unwrap().span.1 - start);
        }
    }
    online.extend(p.end_stream(&mut store, &mut rng, 0, Mode::Frozen));
    // Les fins de segment sont exactement les positions où V(i) ≥ seuil.
    let expected: Vec<u64> = (1..test.len())
        .filter(|&i| votes[i] >= p.params().threshold)
        .map(|i| i as u64)
        .collect();
    assert!(
        expected.len() > 500,
        "{} frontières seulement",
        expected.len()
    );
    let decided_online = ends.len();
    assert_eq!(ends, expected[..decided_online]);
    // Les frontières restantes sont décidées par end_stream, plus le segment final.
    assert_eq!(
        p.stats().segments - segments_before,
        expected.len() as u64 + 1
    );
    // Les percepts couvrent le flux sans trou ni recouvrement.
    let mut cursor = start;
    for q in &online {
        assert_eq!(q.span.0, cursor);
        cursor = q.span.1;
    }
    assert_eq!(cursor, start + test.len() as u64);
}

#[test]
fn frozen_changes_nothing() {
    let c = cfg();
    let (train, _) = synthetic(3, 3, b"abcdefgh", 40, 20_000);
    let mut p = Perception::new(&c);
    let (mut store, mut rng) = new_store(&c);
    learn(&mut p, &mut store, &mut rng, &train);
    let fwd = p.fwd.to_sorted();
    let concepts = store.id_count();
    for (t, &b) in train[..3000].iter().enumerate() {
        p.feed(&mut store, &mut rng, b, t as u64, Mode::Frozen);
    }
    p.end_stream(&mut store, &mut rng, 0, Mode::Frozen);
    assert_eq!(p.fwd.to_sorted(), fwd);
    assert_eq!(store.id_count(), concepts);
}

#[test]
fn finds_word_boundaries_and_grows_chunks() {
    let c = cfg();
    let (train, _) = synthetic(4, 4, b"abcdefghijklmnopqrst", 80, 200_000);
    let (test, gold) = synthetic(4, 5, b"abcdefghijklmnopqrst", 80, 20_000);
    let mut p = Perception::new(&c);
    let (mut store, mut rng) = new_store(&c);
    learn(&mut p, &mut store, &mut rng, &train);
    let votes = p.score_stream(&test);
    let pred: std::collections::BTreeSet<usize> = (1..test.len())
        .filter(|&i| votes[i] >= p.params().threshold)
        .collect();
    let gold: std::collections::BTreeSet<usize> = gold.into_iter().collect();
    let tp = pred.intersection(&gold).count() as f64;
    let (prec, rec) = (tp / pred.len() as f64, tp / gold.len() as f64);
    let f1 = 2.0 * prec * rec / (prec + rec);
    assert!(f1 > 0.6, "F1 = {f1:.3} (P {prec:.3}, R {rec:.3})");
    // Des chunks sont nés, dont des chunks de 3 octets ou plus.
    assert!(p.stats().chunk_births > 50);
    assert!(
        store
            .iter()
            .any(|c| c.kind == Kind::Chunk && c.parts[0] >= 256)
    );
}

/// « Aucune règle spécifique aux espaces, à la ponctuation ou à une langue » : renommer les
/// octets par une permutation donne exactement les mêmes votes, segments et chunks.
#[test]
fn equivariant_under_byte_permutation() {
    let c = cfg();
    let alphabet: Vec<u8> = (0..=255).collect();
    let (train, _) = synthetic(6, 6, &alphabet[..30], 70, 60_000);
    let (test, _) = synthetic(6, 7, &alphabet[..30], 70, 8_000);
    let mut perm: Vec<u8> = (0..=255).collect();
    perm.shuffle(&mut Pcg64::seed_from_u64(99));
    let map = |v: &[u8]| v.iter().map(|&b| perm[b as usize]).collect::<Vec<u8>>();

    let run = |train: &[u8], test: &[u8]| {
        let mut p = Perception::new(&c);
        let (mut store, mut rng) = new_store(&c);
        let percepts = learn(&mut p, &mut store, &mut rng, train);
        let spans: Vec<(u64, u64)> = percepts.iter().map(|q| q.span).collect();
        let concepts: Vec<ConceptId> = percepts.iter().map(|q| q.concept).collect();
        (
            p.score_stream(test),
            spans,
            concepts,
            store.id_count(),
            p.stats(),
        )
    };
    let a = run(&train, &test);
    let b = run(&map(&train), &map(&test));
    assert_eq!(a.0, b.0, "votes");
    assert_eq!(a.1, b.1, "segments");
    assert_eq!(a.3, b.3, "nombre de concepts");
    assert_eq!(a.4, b.4, "statistiques");
    // Les chunks portent les mêmes identifiants ; les atomes sont renommés par la permutation.
    let rename = |id: ConceptId| {
        if id < 256 {
            ConceptId::from(perm[id as usize])
        } else {
            id
        }
    };
    assert_eq!(a.2.iter().map(|&x| rename(x)).collect::<Vec<_>>(), b.2);
}

#[test]
fn image_roundtrip_resumes_identically() {
    let c = cfg();
    let (train, _) = synthetic(8, 8, b"abcdefghij", 30, 30_000);
    let mut p = Perception::new(&c);
    let (mut store, mut rng) = new_store(&c);
    // Couper au milieu d'un flux : l'historique en cours doit être sauvegardé aussi.
    for (t, &b) in train[..17_000].iter().enumerate() {
        p.feed(&mut store, &mut rng, b, t as u64, Mode::Learn);
    }
    let mut q = Perception::from_image(&c, p.image());
    let mut store2 = MemStore::from_bytes(&c, &store.to_bytes().unwrap()).unwrap();
    let mut rng2 = rng.clone();
    let mut out1 = Vec::new();
    let mut out2 = Vec::new();
    for (t, &b) in train[17_000..].iter().enumerate() {
        out1.extend(p.feed(&mut store, &mut rng, b, t as u64, Mode::Learn));
        out2.extend(q.feed(&mut store2, &mut rng2, b, t as u64, Mode::Learn));
    }
    assert_eq!(out1, out2);
    assert_eq!(store.to_bytes().unwrap(), store2.to_bytes().unwrap());
    let (i1, i2) = (p.image(), q.image());
    assert_eq!(i1.fwd, i2.fwd);
    assert_eq!(i1.candidates, i2.candidates);
}
