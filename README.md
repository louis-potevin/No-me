# No-me

Noème est un modèle d'IA construit de zéro, sans transformer, sans tokenizer, sans poids pré-entraînés et sans rétropropagation globale. Son savoir vit dans un graphe de concepts qui grandit et apprend localement, en continu.

## État

| Jalon | Objectif | État |
| --- | --- | --- |
| M0 | Squelette | atteint ([rapport](reports/M0.md)) |
| M1 | Perception | à faire |

## Utilisation

```sh
cargo test --workspace                                         # tous les tests
cargo run --release -p noeme-cli -- eval m0 --seed 0           # critères de M0
cargo run --release -p noeme-cli -- train --seed 0 --random-bytes 1000000 --out data/state.bin
cargo run --release -p noeme-cli -- inspect 97 --state data/state.bin
```

Les paramètres sont dans `noeme.toml`. Les choix d'interprétation sont dans `DECISIONS.md`.
