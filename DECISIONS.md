# Décisions

Choix faits là où le cahier des charges laisse une ambiguïté : on retient l'option la plus simple compatible avec le document (règle de travail n° 4).

| Id | Date | Section | Option retenue | Raison |
| --- | --- | --- | --- | --- |
| D-001 | 2026-12-17 | Architecture globale, M0 | En M0, un tick lit un octet et ne met à jour que les comptes `next`/`prev` de deux atomes et les stats de l'atome courant. Pas de prédiction ni de naissance. | M0 ne demande que le squelette et le déterminisme ; la prédiction Witten-Bell arrive en M2. |
| D-002 | 2026-12-17 | Apprentissage § 4 | Le champ `prev: SparseCounts` existe sur tous les concepts, vide hors `Atom` et `Chunk`. | Un seul type `Concept`, sans variante ; le coût d'un `SparseCounts` vide est négligeable. |
| D-003 | 2026-12-17 | Structures, règles d'intégrité | Pendant une division par 2, la masse « autre » (`total − Σ comptes`) est aussi divisée par 2 (arrondi supérieur). `total` est recalculé comme Σ nouveaux comptes + autre. Après la division, l'ordre (compte décroissant, puis id croissant) est rétabli. | Diviser `total` directement peut le rendre inférieur à la somme des comptes arrondis. |
| D-004 | 2026-12-17 | Boucle principale | `snapshot_every = 1 000 000` ticks. | Le document utilise ce paramètre sans lui donner de valeur. |
| D-005 | 2026-12-17 | Stockage, `ConceptStore::insert` | `insert` d'un couple (`kind`, `parts`) qui existe déjà renvoie l'identifiant existant. S'il était archivé, le concept est réveillé avec ses compteurs. Une arité invalide panique (`try_insert` renvoie l'erreur). | Garantit l'unicité de `by_parts` avec la signature imposée du trait. |
| D-006 | 2026-12-17 | Oublier | Jusqu'à M3, l'archive froide est une table en RAM incluse dans le snapshot. Le fichier append-only dans `archive_dir` arrive avec l'oubli (M3). | Rien n'est archivé avant M3. |
| D-007 | 2026-12-17 | Panneau d'observabilité | `noeme-tui` est un crate vide en M0, rempli à partir de M1 avec les premières métriques. | Aucun critère de M0 ne porte sur le panneau. |
| D-008 | 2026-12-17 | Tests | Hachage d'état : FNV-1a 64 bits sur l'image `bincode` de l'état durable (tick, RNG, store). | Stable entre processus et plateformes, sans dépendance supplémentaire. |
| D-009 | 2026-12-17 | Configuration | `noeme.toml` est la seule source des valeurs : aucun `Default` dans le code, toute clé manquante ou inconnue est refusée, les plages de réglage du document sont vérifiées au chargement. La section TOML `[gen]` est lue dans le champ Rust `generation` (`gen` est réservé en Rust 2024). | Règle de travail n° 3 : aucune constante dans le code. |
| D-010 | 2026-12-17 | Stack, crates | Le moteur (boucle principale, état durable) vit dans `noeme-cli` (bibliothèque + binaire). | Le document ne crée pas de crate dédié ; ajouter un module est interdit. |
