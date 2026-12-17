# No-me

Noème est un modèle d'IA construit de zéro, sans transformer, sans tokenizer, sans poids pré-entraînés et sans rétropropagation globale. Son savoir vit dans un graphe de concepts qui grandit et apprend localement, en continu.

## État

| Jalon | Objectif | État |
| --- | --- | --- |
| M0 | Squelette | atteint ([rapport](reports/M0.md)) |
| M1 | Perception | atteint, F1 64,22 % ([rapport](reports/M1.md)) |
| M2 | Prédiction continue | à faire |

## Utilisation

```sh
envs/fetch_europarl.sh                                         # corpus E1 (Europarl, nltk_data)
cargo test --workspace                                         # tous les tests
cargo run --release -p noeme-cli -- eval m0 --seed 0           # critères de M0
cargo run --release -p noeme-cli -- eval m1 --seed 0           # critères de M1
cargo run --release -p noeme-cli -- train --corpus french --tui # lecture avec panneau en direct
cargo run --release -p noeme-cli -- train --seed 0 --random-bytes 1000000 --out data/state.bin
cargo run --release -p noeme-cli -- inspect 97 --state data/state.bin
```

Les paramètres sont dans `noeme.toml`. Les choix d'interprétation sont dans `DECISIONS.md`.
