//! Critères de M0, rejoués à chaque `cargo test`.

use noeme_cli::{Engine, run_random};
use noeme_core::Config;

const TICKS: u64 = 1_000_000;

#[test]
fn same_seed_same_hash_after_1m_ticks() {
    let cfg = Config::reference();
    let a = run_random(&cfg, 42, TICKS).unwrap();
    let b = run_random(&cfg, 42, TICKS).unwrap();
    assert_eq!(a.tick, TICKS);
    assert_eq!(a.state_hash().unwrap(), b.state_hash().unwrap());
}

#[test]
fn different_seed_different_hash() {
    let cfg = Config::reference();
    let a = run_random(&cfg, 1, 10_000).unwrap();
    let b = run_random(&cfg, 2, 10_000).unwrap();
    assert_ne!(a.state_hash().unwrap(), b.state_hash().unwrap());
}

#[test]
fn snapshot_restore_is_identical_and_resumes_identically() {
    let cfg = Config::reference();
    let mut a = run_random(&cfg, 9, 50_000).unwrap();
    let dir = std::env::temp_dir().join(format!("noeme-m0-{}", std::process::id()));
    let path = dir.join("state.bin");
    a.save(&path).unwrap();
    let mut b = Engine::load(cfg.clone(), &path).unwrap();
    assert_eq!(a.state_hash().unwrap(), b.state_hash().unwrap());
    for i in 0..5_000u32 {
        let byte = (i.wrapping_mul(2_654_435_761) >> 24) as u8;
        a.step_byte(byte).unwrap();
        b.step_byte(byte).unwrap();
    }
    assert_eq!(a.state_hash().unwrap(), b.state_hash().unwrap());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn periodic_snapshots_are_written() {
    let mut cfg = Config::reference();
    cfg.run.snapshot_every = 1_000;
    let dir = std::env::temp_dir().join(format!("noeme-m0-snap-{}", std::process::id()));
    let mut e = Engine::new(cfg.clone(), 3).with_snapshot_dir(&dir);
    for i in 0..2_500u32 {
        e.step_byte(i as u8).unwrap();
    }
    let s = Engine::load(cfg, &dir.join("engine-000000002000.bin")).unwrap();
    assert_eq!(s.tick, 2_000);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn integrity_after_long_run() {
    let cfg = Config::reference();
    let e = run_random(&cfg, 5, 200_000).unwrap();
    for c in e.store.iter() {
        assert!(c.next.items.len() <= cfg.graph.max_next);
        assert!(c.next.is_sorted());
        assert!(c.next.items.iter().all(|(_, n)| *n <= cfg.graph.count_cap));
    }
    // Uniforme sur 256 symboles avec max_next = 64 : la masse « autre » existe.
    assert!(e.store.iter().any(|c| c.next.other() > 0));
}
