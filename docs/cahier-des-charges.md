# Noème — cahier des charges technique

Dec 14, 2026 · @Unkn0wn

Noème est un modèle d'IA construit de zéro, sans transformer, sans tokenizer, sans poids pré-entraînés et sans rétropropagation globale. Ce document est la seule source de vérité pour l'IA qui le développe. Il fixe l'architecture, les algorithmes, les formules, les valeurs par défaut et les critères de réussite de chaque jalon.

C'est un projet de recherche. Le jalon M5 (attribution du mérite sur l'arithmétique) décide si l'approche tient. Un échec mesuré proprement est un résultat valable ; un succès obtenu en trichant ne l'est pas.

## Mode d'emploi pour l'IA développeuse

### Ordre de lecture

1. Lire tout le document une fois avant d'écrire du code.
2. Relire la section « Pièges connus et interdits » avant chaque jalon.
3. Pendant un jalon, ne relire que les sections listées dans sa ligne du tableau des jalons.

### Règles de travail non négociables

1. **Jalons dans l'ordre.** Ne jamais commencer M(n+1) tant que tous les critères d'acceptation de M(n) ne sont pas mesurés et atteints. Les mesures sont écrites dans `reports/M<n>.md`.
2. **Aucune technologie interdite** (liste en fin de document), même temporairement, même « pour tester ». Une baseline de comparaison n'est autorisée que dans `bench/baselines/`, jamais importée par le cœur.
3. **Tout paramètre vit dans `noeme.toml`**, avec la valeur par défaut donnée ici. Aucune constante magique dans le code.
4. **Ambiguïté = option la plus simple** compatible avec ce document. Chaque choix de ce type est consigné dans `DECISIONS.md` (date, section concernée, option retenue, raison en une phrase).
5. **Ne pas inventer de mécanisme supplémentaire.** Si un critère n'est pas atteint, régler les paramètres listés dans la section concernée, dans les plages indiquées. Si ça ne suffit pas, écrire un rapport d'échec et s'arrêter : ne pas improviser une nouvelle architecture.
6. **Déterminisme.** Toute exécution prend une graine (`--seed`). Même graine + mêmes données = même état final, octet pour octet. Un test le vérifie à chaque jalon.
7. **Tests obligatoires.** Chaque module a des tests unitaires, et chaque formule de ce document a un test qui vérifie sa valeur sur un petit exemple calculé à la main.
8. **Pas de triche sur les tâches.** Aucune connaissance spécifique à une tâche (algorithme de l'addition, règle de grammaire, liste de mots) ne doit être codée en dur. Le système reçoit des octets et des signaux de vérification, rien d'autre.

### Format de rapport à la fin de chaque jalon

- Ce qui a été construit (modules, nombre de lignes, tests).
- Le tableau des critères : valeur visée, valeur mesurée, commande pour reproduire.
- Les écarts par rapport à ce document et leur justification (renvoi à `DECISIONS.md`).
- Les problèmes ouverts.

## Vision et principes non négociables

Noème ne stocke pas son savoir dans une matrice de poids figée. Il le stocke dans un **graphe de concepts qui grandit** : chaque concept est un petit objet qui reconnaît une situation, prédit ce qui suit, se relie à d'autres concepts et peut contenir une procédure exécutable. Le modèle apprend en continu, localement, pendant qu'il fonctionne.

### Ce qu'on remplace

| Paradigme actuel | Noème |
| --- | --- |
| Tokenizer fixé avant l'entraînement | Segmentation découverte par le modèle, qui évolue (module Perception) |
| Matrice de poids de taille fixe | Graphe de concepts qui naissent, fusionnent et s'effacent |
| Rétropropagation globale | Mises à jour locales + attribution du mérite par provenance |
| Entraînement puis inférence | Une seule boucle : percevoir, prédire, agir, apprendre |
| Prédire le token suivant | Prédire + simuler + vérifier ; le langage n'est qu'une sortie |
| Une passe de calcul par token | Espace de travail limité où les concepts rivalisent sur plusieurs pas |
| Savoir dans la VRAM | Savoir sur SSD, seul le voisinage actif est chargé |

### Principes

1. **Localité.** Une mise à jour ne touche que les concepts qui ont participé à l'événement. Aucune opération ne parcourt tout le graphe pendant l'apprentissage en ligne.
2. **Croissance sur surprise.** Un concept naît seulement quand une surprise se répète. Rien n'est pré-alloué.
3. **Rien n'est détruit d'un coup.** L'oubli déplace un concept vers l'archive froide ; il peut être réveillé.
4. **Vérifiable d'abord.** On apprend en priorité là où la vérité se vérifie (exécution, arithmétique, transformations de séquences). Le texte vient nommer et relier ce qui est compris.
5. **Traçabilité.** Toute sortie garde la liste des concepts qui l'ont produite (graphe de provenance). C'est la base de l'attribution du mérite et du débogage.
6. **Observabilité.** L'état interne (concepts actifs, naissances, fusions, oublis, crédit) est visible en direct dans un panneau terminal.

## Stack technique imposée

Le cœur est écrit en **Rust stable (édition 2024)**, en un seul workspace Cargo. Python n'est autorisé que dans `bench/` et `analysis/` pour les baselines et les graphiques.

### Machine cible

| Ressource | Valeur | Budget alloué à Noème |
| --- | --- | --- |
| CPU | AMD Ryzen 9 9900X, 12 cœurs / 24 threads | 20 threads max (`threads = 20`) |
| RAM | 64 Go DDR5 | 48 Go max (`ram_budget_gb = 48`) |
| GPU | NVIDIA RTX 5070 Ti, 16 Go | 12 Go max, et seulement à partir de M7 (`vram_budget_gb = 12`) |
| Stockage | SSD NVMe | Dossier `data_dir` configurable, prévoir 500 Go |
| OS | CachyOS (Linux, base Arch) | Aucune dépendance Windows |

### Crates du workspace

| Crate | Rôle |
| --- | --- |
| `noeme-core` | Types communs : `ConceptId`, `Concept`, `Link`, `Kind`, configuration, erreurs |
| `noeme-store` | Stockage : mémoire vive (M0–M6), puis segments mmap sur SSD (M7) |
| `noeme-perception` | Segmentation sans tokenizer, naissance des chunks |
| `noeme-learn` | Prédiction, mises à jour locales, naissance, abstraction, oubli |
| `noeme-workspace` | Espace de travail, activation, boucle de raisonnement |
| `noeme-vm` | Machine virtuelle des procédures et induction de programmes |
| `noeme-credit` | Graphe de provenance, traces, attribution du mérite |
| `noeme-gen` | Génération : plan de concepts → octets |
| `noeme-env` | Environnements vérifiables et curriculum |
| `noeme-cli` | Binaire `noeme` : `train`, `eval`, `chat`, `inspect`, `snapshot` |
| `noeme-tui` | Panneau d'observabilité en direct |

### Dépendances autorisées

- **Données et mémoire** : `hashbrown`, `ahash`, `smallvec`, `bytemuck`, `memmap2` (M7).
- **Sérialisation** : `serde`, `bincode` 2 pour les snapshots, `toml` pour la configuration.
- **Parallélisme** : `rayon`, `crossbeam-channel`, `arc-swap`.
- **Aléatoire déterministe** : `rand` + `rand_pcg` (Pcg64), jamais `thread_rng`.
- **Outils** : `clap`, `tracing`, `tracing-subscriber`, `anyhow`, `thiserror`.
- **Interface** : `ratatui` + `crossterm` pour le panneau.
- **GPU (M7 seulement)** : `wgpu` avec des compute shaders WGSL. Pas de CUDA, pas de cuDNN.
- **Tests** : `proptest`, `criterion`, `insta`.

Toute autre dépendance doit être consignée dans `DECISIONS.md`. Les bibliothèques de machine learning sont interdites (voir la liste des interdits).

### Arborescence du dépôt

```
noeme/
  Cargo.toml          # workspace
  noeme.toml          # paramètres par défaut
  DECISIONS.md
  crates/<un dossier par crate>
  envs/data/          # corpus téléchargés, hors git
  bench/baselines/    # Python, comparaison uniquement
  analysis/           # scripts de graphiques
  reports/M0.md … M9.md
```

## Architecture globale

Une seule boucle fait tourner tout le système : un « tick » traite une unité d'entrée ou un pas de raisonnement. Chaque tick perçoit, active, prédit, agit si besoin, puis applique les mises à jour locales. Il n'y a pas de phase d'entraînement séparée.

### Rôle des modules

- **Perception** transforme le flux d'octets en une suite de concepts (atomes puis chunks).
- **Mémoire** (le graphe) fournit les concepts, leurs prédictions et leurs liens.
- **Prédicteur** calcule la distribution du prochain concept à partir des contextes actifs.
- **Espace de travail** garde au plus 16 concepts actifs, choisit les candidats et pilote le raisonnement.
- **VM** exécute les concepts procéduraux.
- **Vérificateurs** (fournis par l'environnement) disent si une sortie est juste, et où elle est fausse.
- **Crédit** remonte le graphe de provenance et ajuste la valeur des concepts responsables.
- **Apprentissage** fait naître, renforce, fusionne et oublie les concepts.
- **Génération** transforme un plan de concepts en octets.

### Boucle principale (pseudo-code de référence)

```
loop {
    let unit = env.next_input();               // octet(s) ou tâche
    let segs = perception.feed(unit);          // concepts reconnus ce tick
    workspace.inject(segs);
    let pred = predictor.distribution(&workspace.contexts());
    store.log_surprise(&pred, &segs);          // -log2 p(observé)
    if let Some(task) = env.pending_task() {
        let episode = workspace.reason(task, budget);   // simuler, vérifier, revenir
        let outcome = env.verify(&episode.output);
        credit.assign(&episode.provenance, &outcome);
    }
    learn.local_updates(&workspace, &pred, &segs);  // compteurs, naissances
    if tick % cfg.consolidate_every == 0 { learn.consolidate(); } // abstraction, oubli
    if tick % cfg.snapshot_every == 0 { store.snapshot(); }
    tui.publish(&metrics);
    tick += 1;
}
```

### Concurrence

Un seul thread **apprenant** possède le graphe en écriture. Les épisodes de raisonnement tournent en parallèle dans un pool `rayon` sur une vue en lecture (`arc-swap` d'un snapshot léger). Chaque épisode renvoie un **journal de mises à jour** (liste d'opérations) que l'apprenant applique dans l'ordre de l'identifiant d'épisode. C'est ce qui garantit le déterminisme malgré le parallélisme.

Le schéma des flux entre modules est donné à la fin de cette section.

*Diagram: Un seul graphe de concepts, lu et modifié par tous les modules (architecture de Noème · 10 modules autour du graphe)*

Le graphe de concepts est le seul état durable : la Perception et le Prédicteur le lisent, l'Apprentissage le modifie, et le Crédit ajuste la valeur des concepts à partir du verdict des Vérificateurs.

## Structures de données

Tout le savoir de Noème tient dans un type, `Concept`, et dans les liens entre concepts. Les 256 octets possibles existent dès le départ sous forme de concepts `Atom` (identifiants 0 à 255) ; tout le reste naît pendant l'apprentissage.

### Types de référence (Rust)

```rust
pub type ConceptId = u32;           // 0..=255 réservés aux atomes
pub type Tick = u64;

#[repr(u8)]
pub enum Kind {
    Atom,      // un octet
    Chunk,     // concaténation ordonnée de deux concepts (A·B)
    Context,   // contexte de prédiction : suite de 1 à MAXN concepts
    Class,     // abstraction : regroupe des concepts au comportement proche
    Template,  // contexte ou chunk dont au moins un élément est une Class
    Proc,      // procédure exécutable par la VM
    Goal,      // but courant pendant le raisonnement
}

pub struct Concept {
    pub id: ConceptId,
    pub kind: Kind,
    pub parts: SmallVec<[ConceptId; 4]>,   // composition (vide pour Atom)
    pub next: SparseCounts,                // prédictions : concept suivant -> compte
    pub links: SmallVec<[Link; 8]>,
    pub emb: [i8; 64],                     // vecteur de similarité, quantifié
    pub stats: Stats,
    pub proc_id: Option<ProcId>,           // seulement pour Kind::Proc
}

pub struct SparseCounts {          // trié par compte décroissant
    pub items: SmallVec<[(ConceptId, u32); 8]>,
    pub total: u32,
}

pub struct Link { pub target: ConceptId, pub rel: Rel, pub w: f32 }

#[repr(u8)]
pub enum Rel { IsA, PartOf, Precedes, Predicts, Causes, ExecutesAs, SameAs }

pub struct Stats {
    pub born: Tick,
    pub last_used: Tick,
    pub uses: u32,
    pub surprise_ema: f32,   // moyenne glissante de -log2 p quand ce concept prédit
    pub value: f32,          // crédit accumulé, dans [-1, 1]
    pub protected: bool,     // non oubliable (voir Oubli)
}
```

### Index obligatoires

| Index | Clé | Valeur | Usage |
| --- | --- | --- | --- |
| `by_parts` | hachage de (`kind`, `parts`) | `ConceptId` | Retrouver un chunk ou un contexte existant en O(1) |
| `children` | `ConceptId` | liste des concepts qui le contiennent | Activation ascendante, naissance de chunks |
| `members` | `ConceptId` d'une `Class` | membres | Généralisation |
| `class_of` | `ConceptId` | classes dont il est membre | Remplacer un élément par sa classe |
| `emb_index` | vecteur `emb` | k plus proches voisins | Analogie (exacte en M3–M6, approximative en M7) |

### Règles d'intégrité

- Un couple (`kind`, `parts`) n'existe qu'une fois (vérifié par `by_parts`).
- Un `Chunk` a exactement 2 parties. Un `Context` en a de 1 à `MAXN = 6`.
- `SparseCounts` garde au plus `max_next = 64` entrées. Au-delà, l'entrée la plus faible est retirée et son compte reste dans `total` (masse « autre »).
- Quand un compte dépasse `count_cap = 65 535`, tous les comptes du concept sont divisés par 2 (arrondi supérieur). Cela donne un poids naturel à la récence.
- Les identifiants ne sont jamais réutilisés, même après l'oubli.

## Module Perception : segmentation sans tokenizer

La Perception reçoit des octets bruts et découpe le flux en segments là où sa propre incertitude remonte. Les segments qui reviennent deviennent des concepts `Chunk`. Un prototype Python de cette méthode a déjà obtenu un F1 de 63 % sur les frontières de mots du corpus Europarl français sans espaces (contre 22 % au hasard) ; c'est le niveau plancher à reproduire.

### 1. Statistiques maintenues en ligne

Pour chaque contexte c de longueur n = 1 à `seg_maxn = 6` (en octets) :

- `fwd[c]` : comptes des octets qui suivent c ;
- `bwd[c]` : comptes des octets qui précèdent c (c lu de gauche à droite, voisin à gauche).

Les `fwd` sont partagés avec les concepts `Context` au niveau octet. Les `bwd` vivent dans une table propre à la Perception (`BackwardStats`, même structure `SparseCounts`). Les deux sont mis à jour à chaque octet.

### 2. Entropie de branchement

```latex
H(c) = -\sum_{x} \frac{n(c,x)}{N(c)} \log_2 \frac{n(c,x)}{N(c)}
```

n(c, x) est le compte de l'octet x après c, N(c) le total. Un contexte avec N(c) < `seg_min_count = 3` est ignoré. H(c) est mis en cache dans le concept et recalculé seulement quand N(c) a augmenté de plus de 10 %.

### 3. Votes de frontière

Pour une position i entre deux octets du flux s, on compte les votes avant et arrière :

```latex
V(i) = \sum_{n=1}^{5} \mathbb{1}\left[H_{fwd}(s_{i-n..i}) > H_{fwd}(s_{i-n-1..i-1})\right] + \sum_{n=1}^{5} \mathbb{1}\left[H_{bwd}(s_{i..i+n}) > H_{bwd}(s_{i+1..i+n+1})\right]
```

Une frontière est posée en i si V(i) ≥ `seg_threshold`. Valeur par défaut : **7** (sur 10 votes). La partie arrière nécessite d'attendre `seg_maxn` octets : la Perception travaille donc avec un retard fixe de 6 octets.

Réglage autorisé : `seg_threshold` entre 5 et 9, choisi sur un jeu de **validation** distinct, jamais sur le jeu de test.

### 4. Naissance et reconnaissance des chunks

1. Chaque segment est d'abord une suite d'atomes.
2. On le compose de gauche à droite en chunks binaires : ((a·b)·c)·d. Chaque chunk intermédiaire est cherché dans `by_parts`.
3. Un chunk absent est **candidat**. On compte ses occurrences dans une table de candidats bornée (`candidate_cap = 1 000 000`, éviction LRU).
4. Un candidat devient un concept `Chunk` quand son compte atteint `chunk_min_count = 5` **et** que son information mutuelle ponctuelle dépasse le seuil :

```latex
\mathrm{PMI}(A,B) = \log_2 \frac{P(A \cdot B)}{P(A)\,P(B)} \geq 3
```

5. Reconnaissance : la Perception émet, pour chaque segment, le plus long chunk existant qui le couvre (recherche gloutonne dans `by_parts`). Les octets non couverts sont émis comme atomes.

### 5. Sorties

Pour chaque segment, la Perception émet une `Percept { concept: ConceptId, span: (u64, u64), confidence: f32 }`. La `confidence` vaut V(i)/10 à la frontière droite. Les prédictions se font à deux niveaux en parallèle : octet et chunk (voir module Apprentissage).

### 6. Non-texte

Le même module traite n'importe quel flux d'octets (code, nombres, données binaires). Aucune règle spécifique aux espaces, à la ponctuation ou à une langue n'est autorisée.

## Module Apprentissage local

L'apprentissage repose sur quatre mécanismes : **prédire**, **renforcer**, **faire naître**, **abstraire**, plus un cinquième de maintenance, **oublier**. Tous sont locaux : ils ne touchent que les concepts actifs au tick courant. Le prototype de ce module a montré un oubli de +9 % seulement sur le français après apprentissage de l'anglais, contre +50 % pour un réseau entraîné par rétropropagation.

### 1. Prédire (interpolation Witten-Bell)

Les contextes actifs forment une chaîne du plus court au plus long : c₀ (vide), c₁, …, c\_k, où c\_k est le plus long contexte existant dans le graphe (k ≤ `MAXN = 6`). La probabilité d'un symbole x est calculée récursivement :

```latex
p_0(x) = \frac{1}{|V|}, \qquad p_j(x) = \frac{n(c_j, x) + T(c_j)\, p_{j-1}(x)}{N(c_j) + T(c_j)}
```

n(c\_j, x) est le compte de x après c\_j, N(c\_j) le total, T(c\_j) le nombre de symboles distincts vus après c\_j, |V| la taille de l'alphabet du niveau (256 au niveau octet). La prédiction finale est p\_k.

Deux niveaux tournent en parallèle :

- **niveau octet** : contextes d'octets, sert à la mesure de référence (bits par octet) ;
- **niveau concept** : contextes de chunks, sert à l'espace de travail et à la génération.

À partir de M3, la probabilité d'un octet mélange les deux niveaux : p = λ·p\_octet + (1 − λ)·p\_concept→octet, où p\_concept→octet est la masse des chunks prédits dont l'octet suivant est x. Valeur par défaut : `lambda_mix = 0.5`, réglable entre 0,2 et 0,8.

### 2. Renforcer

Après observation de x, pour **chaque** contexte c\_j de la chaîne active : n(c\_j, x) += 1. C'est la seule mise à jour de prédiction. On met aussi à jour `stats.uses`, `stats.last_used` et :

```latex
\text{surprise\_ema} \leftarrow 0{,}99 \cdot \text{surprise\_ema} + 0{,}01 \cdot (-\log_2 p_k(x))
```

### 3. Faire naître

| Type créé | Déclencheur | Paramètres par défaut |
| --- | --- | --- |
| `Context` de longueur k+1 | p\_k(x) < `birth_p` et k < `MAXN` | `birth_p = 0.3` (plage 0,1–0,5) |
| `Chunk` | voir module Perception | `chunk_min_count = 5`, PMI ≥ 3 |
| `Class` | consolidation, voir § 4 | `js_max = 0.15` |
| `Template` | consolidation, voir § 4 | gain ≥ 0 sur la validation |
| `Proc` | induction réussie, voir module VM | — |

Un concept qui naît commence avec des compteurs vides et `stats.born = tick`.

### 4. Abstraire (consolidation, tous les `consolidate_every = 100 000` ticks)

**Profil d'un concept.** Pour chaque `Atom` et `Chunk` avec `uses ≥ 50`, on construit son profil : distribution droite (`next`) et distribution gauche. Pour cela, ajouter le champ `prev: SparseCounts` aux concepts de type `Atom` et `Chunk` (mis à jour comme `next`, avec le voisin de gauche).

**Distance.** Divergence de Jensen-Shannon moyenne sur les deux côtés :

```latex
D(a,b) = \tfrac{1}{2}\,\mathrm{JS}(\text{next}_a,\text{next}_b) + \tfrac{1}{2}\,\mathrm{JS}(\text{prev}_a,\text{prev}_b), \qquad \mathrm{JS}(P,Q) = \tfrac{1}{2}\mathrm{KL}(P\|M) + \tfrac{1}{2}\mathrm{KL}(Q\|M),\; M = \tfrac{P+Q}{2}
```

**Regroupement.**

1. Pour chaque concept éligible, prendre ses 20 plus proches voisins dans `emb_index`.
2. Calculer D sur ces paires seulement (jamais toutes les paires).
3. Fusion gloutonne : trier les paires par D croissante. Si D < `js_max = 0.15` bit, mettre les deux dans la même `Class` (créer la classe si aucune n'existe ; fusionner deux classes si les deux en ont une et que la distance entre leurs profils moyens est aussi < `js_max`).
4. Les membres ne sont **jamais** supprimés. On ajoute des liens `IsA` membre → classe et on met à jour `members` et `class_of`.
5. Le `next` et le `prev` d'une classe sont la somme de ceux de ses membres.

**Templates.** Pour chaque `Context` dont un élément appartient à une `Class`, créer le `Template` où cet élément est remplacé par la classe. Son `next` est la somme des `next` des contextes concrets correspondants. Le Template est conservé seulement si, sur le tampon de validation (les 50 000 derniers octets, non utilisés pour les comptes de ce cycle), le remplacer dans la chaîne quand le contexte concret est absent **réduit** la perte moyenne. Sinon il est supprimé immédiatement (pas archivé).

En prédiction, quand le plus long contexte concret est c\_k, on regarde aussi les Templates de longueur k+1 et k+2 qui correspondent ; s'il en existe, ils prolongent la chaîne.

### 5. Vecteurs de similarité (`emb`)

Initialisés aléatoirement (Pcg64, uniforme sur \[−0,1 ; 0,1\]). À chaque tick, pour chaque paire de concepts (a, b) adjacents dans le flux de percepts ou co-actifs dans l'espace de travail, et un concept r tiré au hasard parmi les concepts actifs récents :

```latex
e_a \leftarrow e_a + \eta\,(e_b - e_a) - \eta_{neg}\,(e_r - e_a), \qquad \eta = 0{,}05,\; \eta_{neg} = 0{,}01
```

Les vecteurs sont gardés en `f32` pour les concepts chauds et stockés en `i8` (valeur × 127, coupée à \[−1 ; 1\]). Ils ne servent qu'à trouver des candidats (voisins, analogies). Les décisions se prennent toujours sur les comptes.

### 6. Oublier

Score d'utilité calculé à chaque consolidation :

```latex
u(c) = \text{uses}(c)\cdot e^{-(t - \text{last\_used}(c))/\tau} + 10 \cdot \max(0,\, \text{value}(c)), \qquad \tau = 10^7 \text{ ticks}
```

Un concept avec u(c) < `forget_u = 0.5` est déplacé vers l'archive froide, sauf s'il est protégé. Est protégé : un atome, une `Class` ayant au moins 2 membres vivants, un concept référencé par une `Proc`, un concept de `value ≥ 0.5`.

L'archive est un fichier append-only sur le HDD (`archive_dir`). Un concept archivé est réveillé (rechargé avec ses compteurs) si son couple (`kind`, `parts`) est redemandé par `by_parts` : l'index garde une entrée « archivé » pointant vers son offset.

## Espace de travail et raisonnement par simulation

L'espace de travail contient au plus **16 concepts actifs** (`ws_slots = 16`). Raisonner, c'est enchaîner des pas dans cet espace : proposer une action, la simuler, l'évaluer, la garder ou revenir en arrière, dans un budget fixe.

### 1. Activation

À chaque pas, chaque concept i présent ou candidat reçoit une activation :

```latex
a_i(t+1) = 0{,}7\, a_i(t) + \sum_{j \in WS} w_{ji}\, a_j(t) + 1{,}0 \cdot \mathrm{goal}(i) + 0{,}5 \cdot \mathrm{value}_i + 0{,}3 \cdot \mathrm{pred}_i
```

- w\_ji : poids du lien de j vers i (`Link.w`), 0 sans lien ;
- goal(i) : 1 si i est le but courant ou une de ses parties, 0,5 s'il est lié au but par `IsA`, `PartOf` ou `Causes`, sinon 0 ;
- value\_i : crédit du concept (`stats.value`) ;
- pred\_i : probabilité que i soit le prochain concept selon le prédicteur.

**Candidats** à chaque pas, au plus `ws_candidates = 256` : les voisins par liens des concepts actifs, les concepts qui les contiennent (`children`), leurs classes (`class_of`), les 8 plus proches voisins par `emb` du but, et les 16 concepts les plus prédits. On garde les 16 meilleures activations. Les autres repassent à 0.

### 2. Épisode de raisonnement

Un épisode commence quand l'environnement donne une tâche (entrée + vérificateur). Il produit une sortie et un graphe de provenance.

```
fn reason(task, budget) -> Episode {
    ws.set_goal(task.goal_concept);
    ws.inject(perception.parse(task.input));
    let mut beam = vec![State::initial(&ws)];          // largeur beam_width = 4
    for step in 0..budget.max_steps {                  // max_steps = 256
        let mut next = vec![];
        for s in &beam {
            for a in propose_actions(s).take(8) {      // 8 actions par état
                let s2 = simulate(s, a);               // VM, prédicteur ou rappel
                s2.score = evaluate(&s2, task);
                next.push(s2);
            }
        }
        beam = top_k(next, beam_width);
        if let Some(done) = beam.iter().find(|s| s.is_final()) { return done.into(); }
    }
    best(beam).into()                                   // meilleure tentative, même incomplète
}
```

### 3. Actions possibles

| Action | Effet |
| --- | --- |
| `Apply(proc, args)` | exécuter une `Proc` sur des valeurs de l'état (VM) |
| `Predict(n)` | prolonger la sortie de n concepts avec le prédicteur |
| `Recall(concept)` | suivre un lien et charger le concept cible dans l'espace |
| `Decompose(concept)` | remplacer un concept par ses parties (`parts`) |
| `Generalize(concept)` | remplacer un concept par sa classe |
| `Compose(p1, p2)` | créer une Proc temporaire « p2 après p1 » |
| `Emit` | figer la sortie courante comme réponse finale |

`propose_actions` classe les actions par activation des concepts qu'elles utilisent, puis par coût (VM : nombre d'instructions prévu ; Predict : n).

### 4. Évaluer un état

```latex
\mathrm{score}(s) = 2{,}0 \cdot \mathrm{partial}(s) + 0{,}5 \cdot \overline{\mathrm{value}}(s) + 0{,}2 \cdot \overline{\log p}(s) - 0{,}01 \cdot \mathrm{steps}(s)
```

- partial(s) : fraction de la sortie déjà vérifiable et juste, quand le vérificateur accepte des sorties partielles (sinon 0) ;
- value moyen : moyenne des `value` des concepts utilisés ;
- log p moyen : vraisemblance moyenne de la sortie selon le prédicteur, normalisée par octet ;
- steps : nombre de pas utilisés.

Les poids 2,0 / 0,5 / 0,2 / 0,01 sont réglables dans `noeme.toml`, entre la moitié et le double de leur valeur.

### 5. Provenance

Chaque valeur produite dans un état garde un `Origin { action, concepts: SmallVec<[ConceptId; 4]>, inputs: SmallVec<[ValueId; 4]> }`. Le graphe des `Origin` de l'état final est la **provenance** de l'épisode. Il est transmis au module Crédit.

## Concepts exécutables : VM et induction de programmes

Un concept `Proc` contient un petit programme pour une machine virtuelle à pile, conçue pour Noème. Les procédures ne sont jamais écrites à la main : elles sont **trouvées par recherche** à partir d'exemples, puis **factorisées** en sous-procédures réutilisables. Le jeu d'instructions est volontairement générique, pour qu'aucune tâche ne soit résolue d'avance.

### 1. Valeurs

```rust
pub enum Value {
    Int(i64),              // borné : |x| ≤ 1023, sinon faute OVERFLOW
    Bool(bool),
    Sym(ConceptId),        // un concept (souvent un atome = un octet)
    Seq(Vec<Value>),       // longueur ≤ 4096
}
```

La borne de 1023 est voulue : elle empêche de résoudre l'addition de grands nombres en un seul `ADD`. Le système doit découvrir le travail chiffre par chiffre.

### 2. Jeu d'instructions (fermé)

| Famille | Instructions |
| --- | --- |
| Pile | `PUSH v`, `POP`, `DUP`, `SWAP`, `OVER`, `ROT` |
| Entiers | `ADD`, `SUB`, `MUL`, `DIVMOD`, `NEG`, `INC`, `DEC` |
| Comparaison | `EQ`, `LT`, `GT`, `NOT`, `AND`, `OR` |
| Symboles | `ORD` (Sym d'un atome → Int de son octet), `CHR` (inverse), `SAMECLASS` (Bool : deux Sym dans la même Class) |
| Séquences | `EMPTY`, `LEN`, `AT`, `HEAD`, `TAIL`, `CONS`, `APPEND`, `CONCAT`, `REVERSE`, `SLICE` |
| Contrôle | `IF a b` (deux blocs), `MAP blk`, `FOLD blk`, `FILTER blk`, `ZIPWITH blk`, `REPEAT n blk`, `CALL proc_id`, `RET` |
| Monde | `INPUT k` (k-ième argument de la tâche), `ASK concept` (demande au prédicteur le concept suivant le plus probable) |

Interdits explicites : aucune instruction qui convertit une chaîne de chiffres en nombre ou un nombre en chaîne, aucune instruction de tri, de recherche ou d'arithmétique multi-chiffres. Ces capacités doivent être **apprises** comme procédures.

Chaque exécution reçoit un carburant de `vm_fuel = 10 000` instructions. Faute (pile vide, type incorrect, dépassement, carburant épuisé) = échec de la procédure, jamais un panic.

### 3. Induction (phase « éveil »)

Entrée : une tâche avec 1 à `induce_max_examples = 8` paires entrée → sortie. Sortie : une procédure qui les satisfait toutes, ou rien.

1. **Recherche énumérative typée**, du plus probable au moins probable, programmes de longueur ≤ `induce_max_len = 12` (un `CALL` vers la bibliothèque compte pour 1).
2. **Probabilité a priori** d'un élément e (instruction ou procédure de la bibliothèque) :

```latex
P(e) = \frac{\text{uses}(e) + 1}{\sum_{e'} \text{uses}(e') + |E|}, \qquad \log P(\text{prog}) = \sum_{e \in \text{prog}} \log P(e)
```

3. **Élagage par équivalence observationnelle** : deux sous-programmes qui donnent les mêmes valeurs sur toutes les entrées d'exemple sont fusionnés ; on garde le plus court.
4. **Budget** : `induce_budget = 200 000` candidats ou 2 secondes par tâche, en premier atteint. Parallélisée sur `rayon` par préfixes de programme.
5. **Validation** : la procédure trouvée doit réussir sur 2 exemples tenus à l'écart. Sinon elle est rejetée.
6. Une procédure validée devient un concept `Proc` avec un lien `ExecutesAs` depuis le concept de la tâche.

### 4. Factorisation (phase « sommeil »)

Tous les `sleep_every = 50` tâches résolues :

1. Lister toutes les sous-séquences d'instructions de longueur 2 à 6 dans les procédures de la bibliothèque.
2. Garder celles qui apparaissent dans au moins `sleep_min_support = 3` procédures **distinctes**.
3. Pour chacune, calculer le gain de compression : (nombre d'occurrences × (longueur − 1)) − longueur.
4. Créer une nouvelle `Proc` pour la meilleure, réécrire les procédures qui la contiennent avec un `CALL`, recommencer tant que le gain est positif (au plus 10 nouvelles procédures par phase).

C'est ce mécanisme qui doit faire émerger, par exemple, « additionner deux chiffres avec retenue » comme brique réutilisable.

### 5. Lien avec le reste du graphe

- Une `Proc` a des `parts` = les concepts qu'elle appelle (procédures, symboles). Elle profite donc de l'activation et du crédit comme n'importe quel concept.
- Le prédicteur peut proposer une `Proc` comme concept suivant : c'est ainsi qu'un contexte comme « 37+48= » finit par activer la procédure d'addition.

## Attribution du mérite

Quand un épisode réussit ou échoue, il faut savoir quels concepts récompenser ou corriger, sans rétropropagation. Noème combine trois mécanismes, appliqués dans cet ordre : **blâme par provenance**, **rejeu contrefactuel**, **traces d'éligibilité**. C'est le point le plus risqué du projet : le jalon M5 mesure s'il fonctionne.

### 1. Signal de l'environnement

Le vérificateur renvoie un `Outcome { r: f32, wrong: Vec<OutputPos>, right: Vec<OutputPos> }` :

- r ∈ \[−1 ; 1\] : +1 si tout est juste, −1 si rien ne l'est, fraction des positions justes ramenée sur \[−1 ; 1\] sinon ;
- `wrong` et `right` : positions de la sortie fausses et justes, quand le vérificateur sait les localiser (arithmétique : chiffre par chiffre ; séquences : élément par élément ; tests de code : test par test).

### 2. Blâme par provenance

Pour chaque position de sortie, on remonte le graphe d'`Origin` jusqu'aux entrées de la tâche. Chaque concept rencontré à la profondeur d (0 = celui qui a produit la valeur) reçoit un poids 1/(d+1).

```latex
B_c = \sum_{o \in \text{wrong}} \frac{1}{d_o(c)+1}, \qquad C_c = \sum_{o \in \text{right}} \frac{1}{d_o(c)+1}, \qquad r_c = \frac{C_c - B_c}{C_c + B_c}
```

Mise à jour de la valeur de chaque concept c présent dans la provenance :

```latex
\text{value}_c \leftarrow \text{value}_c + \alpha\,(r_c - \text{value}_c), \qquad \alpha = 0{,}1
```

Pour chaque lien j → i suivi par une action de l'épisode : w ← w + 0,05·(1 − w) si r\_i > 0, w ← w − 0,05·w si r\_i < 0. Les poids restent dans \[0 ; 1\].

Un concept utilisé seulement sur des positions justes n'est jamais blâmé, même si l'épisode échoue globalement. C'est la différence essentielle avec une récompense globale.

### 3. Rejeu contrefactuel

Après un échec (r < 0), pour les 3 concepts de plus fort B\_c :

1. Rejouer l'épisode avec la même graine et le même budget, en **interdisant** ce concept (il ne peut pas entrer dans l'espace de travail).
2. Si le nouveau r est meilleur d'au moins 0,2 : value\_c −= 0,3, et chaque concept qui le remplace dans la nouvelle provenance reçoit value += 0,3 (bornes \[−1 ; 1\]).
3. Si le rejeu n'améliore rien, ne rien changer de plus.

Limites : au plus `cf_replays = 3` rejeux par échec, uniquement si l'épisode original a coûté moins de `cf_max_ms = 1 000` ms. Les rejeux tournent dans le pool parallèle.

### 4. Traces d'éligibilité (récompense différée)

Certaines tâches ne donnent leur verdict qu'après plusieurs épisodes (dialogue, projet en plusieurs étapes). Chaque concept garde une trace e\_c, remise à jour à chaque épisode :

```latex
e_c \leftarrow \lambda\, e_c + \mathbb{1}[c \text{ utilisé}], \qquad \text{value}_c \leftarrow \text{value}_c + \alpha\, r\, e_c \text{ à l'arrivée de } r, \qquad \lambda = 0{,}9
```

Les traces sont stockées seulement pour les concepts avec e\_c > 0,01 (table creuse), et effacées après application.

### 5. Ce qui n'est pas autorisé

- Calculer un gradient à travers plusieurs concepts.
- Mettre à jour un concept absent de la provenance de l'épisode.
- Donner la même récompense à tous les concepts de l'épisode (c'est justement le défaut à éviter).

## Génération : de la pensée aux mots

Noème décide d'abord **quoi dire** (un plan de concepts produit par le raisonnement), puis **comment le dire** (une suite de chunks puis d'octets). Le langage est une sortie comme une autre ; aucune règle de grammaire n'est codée.

### 1. Le plan

Un épisode qui doit répondre en texte se termine par `Emit` avec un `Plan { items: Vec<PlanItem> }`. Chaque `PlanItem` est un concept ou une valeur VM, dans l'ordre où le raisonnement les a produits. L'ordre peut être changé par la réalisation (§ 3).

### 2. Ancrages lexicaux (comment un concept se dit)

- Un `Atom` ou un `Chunk` se dit lui-même.
- Une `Class` se dit par l'un de ses membres, choisi par le prédicteur dans le contexte courant.
- Une valeur `Int` ou `Seq` se dit par une procédure apprise qui la convertit en symboles (elle doit avoir été induite, voir VM).
- Tout autre concept (abstrait, `Proc`, `Goal`) se dit par son **nom**. Le nom s'apprend ainsi : chaque fois qu'un concept non lexical est actif dans l'espace de travail pendant que la Perception reconnaît un chunk, on incrémente `naming[concept][chunk]`. Le chunk de plus fort compte, s'il dépasse `name_min = 5` et représente au moins 30 % du total, reçoit un lien `SameAs` vers le concept.

### 3. Réalisation par recherche en faisceau

On génère chunk par chunk. Chaque candidat de suite de chunks y est noté :

```latex
S(y) = \sum_t \log p_{concept}(y_t \mid y_{<t}) + \beta \cdot \mathrm{cover}(y, \text{plan}) - \gamma \cdot \mathrm{repeat}(y)
```

- cover : nombre d'éléments du plan déjà exprimés (via les ancrages), ordre libre mais chaque élément compté une seule fois ;
- repeat : nombre de chunks d'au moins 3 octets répétés dans les 64 derniers octets ;
- valeurs : β = 2,0 ; γ = 1,0 ; faisceau `gen_beam = 4` ; candidats par pas = les 32 chunks les plus probables + les ancrages des éléments du plan non encore couverts.

Arrêt quand tout le plan est couvert **et** que la Perception place une frontière avec V ≥ 9, ou à `gen_max_bytes = 512`.

### 4. Sortie de code

Pour une tâche de code, la sortie générée est le texte d'un programme dans le langage de l'environnement. Elle passe par le même mécanisme : le plan contient la `Proc` trouvée et la réalisation la traduit grâce aux ancrages appris sur les exemples de code lus. Le vérificateur exécute le programme ; l'échec remonte au module Crédit comme toute autre sortie.

## Curriculum et environnements vérifiables

Noème apprend dans des environnements codés à la main (le « monde »), qui fournissent des entrées et des vérificateurs. Le monde peut contenir n'importe quelle connaissance ; c'est le **modèle** qui ne doit rien contenir d'avance.

### Interface commune

```rust
pub trait Env {
    fn name(&self) -> &str;
    fn next_stream(&mut self, n: usize) -> Option<Vec<u8>>;        // flux à lire (peut être vide)
    fn next_task(&mut self, rng: &mut Pcg64) -> Option<Task>;      // tâche à résoudre
    fn verify(&self, task: &Task, output: &Output) -> Outcome;     // voir Attribution du mérite
    fn split(&self) -> Split;                                      // Train | Validation | Test
}

pub struct Task {
    pub id: u64,
    pub input: Vec<u8>,          // ce que la Perception lit
    pub examples: Vec<(Vec<u8>, Vec<u8>)>, // paires d'exemple (induction)
    pub difficulty: f32,         // paramètre du générateur
}
```

### Environnements

| Id | Contenu | Données ou générateur | Vérificateur | Jalon |
| --- | --- | --- | --- | --- |
| E1 | Lecture de texte | Europarl FR/EN (corpus `europarl_raw` de NLTK, dépôt GitHub `nltk/nltk_data`), puis dump Wikipédia FR | Aucun : seule la prédiction est mesurée | M1, M2, M3 |
| E2 | Arithmétique écrite | Générateur `a+b=`, `a-b=`, `a*b=` en chiffres décimaux | Comparaison chiffre par chiffre | M5 |
| E3 | Transformations de séquences | Copier, inverser, trier, compter, filtrer, décaler, sur des listes de 1 à 20 symboles | Élément par élément | M4 |
| E4 | Compositions | Enchaînements de 2 à 4 transformations de E3 et E2 | Élément par élément | M6 |
| E5 | Faits en français | Petits textes générés décrivant des objets et relations, puis questions | Réponse attendue, correspondance de concepts | M8 |
| E6 | Code « Mini » | Langage jouet (entiers, listes, `if`, `while`, fonctions, `print`) avec un interpréteur dans `noeme-env` | Exécution sur tests cachés | M9 |

### Découpage obligatoire

- E1 : 80 % entraînement, 10 % validation, 10 % test, découpés par fichier, pas au hasard.
- E2 : entraînement sur des opérandes de 1 à 3 chiffres ; test sur 4 à 8 chiffres. **Aucun exemple de plus de 3 chiffres ne doit être vu avant le test.**
- E3, E4 : entraînement sur des longueurs 1 à 8 ; test sur 9 à 20.
- E5, E6 : jeux de test générés avec une graine distincte, jamais vus.

### Auto-curriculum

Pour E2 à E6, le générateur reçoit un paramètre `difficulty`. Le curriculum maintient pour chaque famille de tâches un taux de réussite glissant sur les 200 dernières tâches :

- taux > 80 % : difficulty += 0,1 ;
- taux < 20 % : difficulty −= 0,1 ;
- sinon on reste (zone d'apprentissage).

Noème peut aussi proposer ses propres tâches : une variation d'une tâche réussie (longueur + 1, autre opérande, autre symbole) qui reste dans la plage d'entraînement. Le vérificateur de l'environnement juge la réponse. Ces tâches auto-générées ne dépassent jamais 50 % des tâches d'un cycle.

### Mélange flux / tâches

Par défaut, chaque cycle de 10 000 ticks consacre 70 % des ticks à la lecture de flux (E1) et 30 % aux tâches (`task_ratio = 0.3`). Le ratio est réglable entre 0,1 et 0,7.

## Stockage, cache et performances

Jusqu'à M6, tout le graphe vit en RAM et est sauvegardé par snapshots `bincode`. À partir de M7, le graphe passe sur SSD et seule la partie chaude reste en RAM. Le format disque est fixé ici pour que la migration ne change pas le reste du code : tout accès passe par le trait `ConceptStore`.

```rust
pub trait ConceptStore {
    fn get(&self, id: ConceptId) -> Option<ConceptRef<'_>>;
    fn get_mut(&mut self, id: ConceptId) -> Option<&mut Concept>;   // marque dirty
    fn insert(&mut self, c: Concept) -> ConceptId;
    fn find(&self, kind: Kind, parts: &[ConceptId]) -> Option<ConceptId>; // by_parts
    fn archive(&mut self, id: ConceptId);
    fn snapshot(&mut self) -> anyhow::Result<()>;
}
```

### Format disque (M7)

| Fichier | Contenu | Accès |
| --- | --- | --- |
| `headers.dat` | Tableau dense, un enregistrement de 128 octets par concept à l'offset id × 128 : kind, flags, stats, `emb`, offset et longueur dans l'arène | mmap (`memmap2`) |
| `arena.N` | Segments append-only de 1 Gio : `parts`, `next`, `prev`, `links`, encodés en `bincode` | mmap en lecture, écriture par ajout |
| `index.by_parts` | Table de hachage sur disque, adressage ouvert, clé 64 bits | mmap |
| `wal.log` | Journal des opérations depuis le dernier snapshot | ajout + `fsync` toutes les 1 000 opérations |
| `archive/*.arc` | Concepts oubliés, append-only, sur le HDD | lecture rare |

- **Mise à jour** : copie sur écriture. La nouvelle version est ajoutée en fin d'arène, l'en-tête pointe vers elle. L'ancienne devient du déchet.
- **Compactage** : quand le déchet dépasse 30 % d'un segment, ses entrées vivantes sont recopiées et le segment est supprimé. Tâche de fond, jamais pendant un snapshot.
- **Reprise après crash** : charger le dernier snapshot cohérent, rejouer `wal.log`. Un test le vérifie en tuant le processus au hasard.

### Cache chaud

Les concepts utilisés sont désérialisés dans une table en RAM, avec éviction par algorithme CLOCK sous le budget `ram_budget_gb`. Les concepts modifiés sont réécrits à l'éviction ou au snapshot. Les 256 atomes, toutes les `Class` et toutes les `Proc` sont épinglés en RAM.

### Recherche de voisins (`emb_index`)

- M3–M6 : recherche exacte par force brute sur CPU, en `i8`, parallélisée avec `rayon`.
- M7 : force brute sur GPU via un compute shader `wgpu` (100 M de vecteurs × 64 octets = 6,4 Go de VRAM, sous le budget de 12 Go), requêtes par lots de 256. Repli CPU : index IVF (k-means à 4 096 listes, 8 listes sondées par requête).

### Objectifs de performance

| Mesure | Objectif | Jalon |
| --- | --- | --- |
| Lecture de texte (Perception + prédiction + mises à jour), 1 thread | ≥ 1 Mo/s | M2 |
| `get` d'un concept chaud | p99 ≤ 1 µs | M2 |
| `get` d'un concept froid sur SSD | p99 ≤ 200 µs | M7 |
| Consolidation sur 10 M de concepts | ≤ 60 s | M3 |
| Lot de 256 requêtes de voisins sur 100 M de vecteurs (GPU) | ≤ 5 ms | M7 |
| Taille du graphe tenue sous budget RAM | 100 M de concepts, RAM ≤ 48 Go | M7 |

### Panneau d'observabilité (`noeme-tui`)

Affiché en direct, rafraîchi chaque seconde : ticks/s, bits par octet glissants, nombre de concepts par type, naissances/fusions/oublis par minute, les 16 concepts de l'espace de travail avec leur activation, la dernière provenance d'épisode (arbre), le taux de réussite par famille de tâches, l'usage RAM/VRAM/SSD. Commande `noeme inspect <id>` : affiche un concept, ses parties, ses prédictions, ses liens et son historique de valeur.

## Jalons de développement

Le projet avance en 10 jalons, dans l'ordre strict. **M5 est le point de décision** : si l'attribution du mérite ne fait pas apprendre l'addition généralisée, on s'arrête et on documente l'échec avant d'aller plus loin. Le passage d'un jalon à l'autre suit le schéma de feuille de route placé à la fin de cette section.

| Jalon | Objectif | Sections à relire | Critères d'acceptation (tous obligatoires) |
| --- | --- | --- | --- |
| M0 | Squelette | Stack, Architecture, Structures | Workspace compilé, `cargo test` vert ; `noeme.toml` chargé avec toutes les valeurs par défaut de ce document ; snapshot puis restauration = état identique (hachage) ; deux exécutions de 1 M ticks d'octets aléatoires avec la même graine = même hachage final |
| M1 | Perception | Perception | F1 des frontières de mots ≥ 63 % sur le test Europarl FR sans espaces (objectif 70 %) ; seuil choisi sur la validation ; aucun traitement spécifique aux espaces ou à la langue |
| M2 | Prédiction continue | Apprentissage § 1–3, Stockage | Bits par octet sur le test FR ≤ 1,80 après tout l'entraînement FR ; après l'entraînement EN, dégradation sur le test FR ≤ 10 % ; débit ≥ 1 Mo/s sur 1 thread |
| M3 | Abstraction | Apprentissage § 4–6 | Sur un flux mélangeant E1 et des écritures arithmétiques de E2, une `Class` contient ≥ 9 des 10 chiffres avec une pureté ≥ 90 %, sans supervision ; les Templates baissent les bits par octet du test d'au moins 2 % par rapport à M2 à données égales ; consolidation de 10 M de concepts ≤ 60 s ; l'oubli ne dégrade pas M2 de plus de 1 % |
| M4 | VM et induction | VM | Sur E3 (test longueurs 9–20), ≥ 80 % des familles de tâches résolues à partir de ≤ 5 exemples ; bibliothèque contenant ≥ 5 procédures factorisées réutilisées ≥ 3 fois ; zéro procédure écrite à la main |
| M5 | Attribution du mérite (décision) | Espace de travail, Crédit, Curriculum | Addition E2 entraînée sur 1–3 chiffres : exactitude ≥ 95 % sur 4–8 chiffres ; soustraction ≥ 90 % ; ablation : la même chose avec une récompense globale (même valeur pour tous les concepts) doit donner un résultat **plus bas**, sinon le mécanisme n'est pas validé ; baseline transformer rapportée. Si l'addition reste < 50 % : arrêt et rapport d'échec |
| M6 | Raisonnement composé | Espace de travail | E4 : ≥ 70 % de réussite à 3 transformations enchaînées, ≥ 50 % à 4 |
| M7 | Passage à l'échelle | Stockage | 100 M de concepts avec RAM ≤ 48 Go ; tous les objectifs de performance atteints ; lecture de Wikipédia FR complète ; aucune régression de plus de 2 % sur M1–M6 ; test de crash et reprise réussi |
| M8 | Langage | Génération, Curriculum | E5 : ≥ 80 % de bonnes réponses en français (concept attendu présent, aucun concept contradictoire) ; au moins 20 noms appris par `SameAs` vérifiés à la main |
| M9 | Code | Génération § 4, Curriculum | E6 : ≥ 60 % des tâches de test réussies du premier coup (tests cachés) |

### Ce qui vient après M9 (hors périmètre)

Lecture de code réel (Rust, TypeScript), dialogue, outils système (fichiers, commandes). Ces extensions ne doivent pas être commencées sans une nouvelle version de ce document.

*Diagram: M5 décide si le projet continue (feuille de route · 10 jalons, 1 point de décision)*

Les jalons M0 à M4 construisent les briques ; M5 décide si l'attribution du mérite fonctionne ; M6 à M9 ne commencent que si elle fonctionne.

## Protocole de tests, métriques et baselines

Une mesure ne compte que si elle est reproductible par une seule commande, sur un jeu de test jamais vu, avec une graine indiquée. Chaque chiffre des rapports doit pouvoir être recalculé avec `noeme eval <jalon> --seed <n>`.

### Métriques

| Métrique | Définition | Utilisée en |
| --- | --- | --- |
| F1 des frontières | Précision P = frontières justes / frontières posées ; rappel R = frontières justes / vraies frontières ; F1 = 2PR/(P+R) | M1 |
| Bits par octet | Moyenne de −log₂ p(octet réel) sur le test, sans mise à jour pendant la mesure | M2, M3, M7 |
| Oubli | (bpo\_FR après EN − bpo\_FR après FR) / bpo\_FR après FR | M2 |
| Pureté de classe | Part des membres d'une classe qui appartiennent à la catégorie attendue | M3 |
| Exactitude de tâche | Part des tâches de test avec r = 1 | M4–M6, M8, M9 |
| Généralisation en longueur | Exactitude ventilée par longueur de test (4, 5, 6, 7, 8 chiffres ; 9 à 20 éléments) | M4, M5 |
| Efficacité en exemples | Nombre d'exemples d'entraînement vus avant d'atteindre 90 % sur la validation | M4, M5 |

Pendant une mesure, l'apprentissage est **gelé** (`--frozen`) : aucune naissance, aucune mise à jour de compte ni de valeur.

### Baselines (dans `bench/baselines/`, Python)

- **M2** : réseau à couche cachée entraîné par rétropropagation, fenêtre de 6 caractères, mêmes données et même ordre (français puis anglais). Référence du prototype : 2,63 bits par lettre sur le français après la phase FR, oubli +50 %.
- **M5** : petit transformer (4 couches, 256 dimensions) entraîné avec PyTorch sur exactement les mêmes exemples d'addition (1–3 chiffres), évalué sur 4–8 chiffres.
- **M4, M6** : recherche énumérative sans bibliothèque ni factorisation, même budget de candidats.

Les baselines servent uniquement à situer les résultats. Elles ne sont jamais appelées par le cœur et ne conditionnent pas l'acceptation d'un jalon, sauf l'ablation de M5.

### Tests automatiques obligatoires

- Une formule = un test unitaire avec un petit exemple calculé à la main (Witten-Bell, votes de frontière, PMI, JS, score d'utilité, blâme par provenance, traces).
- Tests de propriétés (`proptest`) : unicité de `by_parts`, identifiants jamais réutilisés, la VM ne panique jamais sur un programme aléatoire, snapshot/restauration identiques.
- Test de déterminisme à chaque jalon.
- Test de non-fuite : un hachage de chaque exemple de test est stocké ; le chargeur d'entraînement échoue s'il en rencontre un.
- Benchmarks `criterion` pour chaque objectif de performance.

## Pièges connus et interdits

La dérive la plus probable est de retomber sur un réseau de neurones classique « parce que ça marche mieux ». C'est interdit : Noème existe pour tester une autre voie, et un résultat obtenu avec un transformer caché n'a aucune valeur.

### Technologies interdites dans le cœur

- Transformers, attention, RNN, LSTM, convolutions, tout réseau de neurones entraîné par descente de gradient.
- Bibliothèques de ML ou d'autodifférentiation : PyTorch, TensorFlow, JAX, `candle`, `burn`, `tch`, `ort`, `dfdx`, ONNX.
- Tokenizers pré-entraînés ou BPE exécuté hors ligne avant l'apprentissage.
- Poids, embeddings ou vocabulaires pré-entraînés, quelle que soit leur origine.
- Appels à un LLM (API ou local) pendant l'exécution, y compris pour évaluer ou générer des tâches.
- CUDA, cuDNN, ROCm (seul `wgpu` est autorisé pour le GPU).

Autorisé : les algorithmes classiques (tables de hachage, k-means pour l'index IVF, recherche en faisceau, statistiques). La mise à jour locale des vecteurs `emb` (Apprentissage § 5) est la seule règle de type gradient autorisée, parce qu'elle ne touche qu'une paire de concepts à la fois.

### Pièges techniques

| Piège | Symptôme | Parade imposée |
| --- | --- | --- |
| Explosion du nombre de contextes | La RAM grimpe linéairement avec le texte lu | Respecter `birth_p` ; l'oubli doit tourner dès M2 ; surveiller concepts/octet (cible < 0,15) |
| Fuite de données de test | Résultats trop beaux en M5 | Test de non-fuite ; aucun nombre de plus de 3 chiffres dans l'entraînement E2 |
| Classes « fourre-tout » | Une classe absorbe des milliers de membres sans rapport | Comparer les profils moyens avant de fusionner deux classes ; plafond `class_max = 5 000` membres |
| Explosion combinatoire de l'induction | Le budget de 200 000 candidats est toujours atteint | Vérifier l'élagage par équivalence observationnelle ; vérifier que la factorisation tourne |
| Récompense globale déguisée | Tous les concepts d'un épisode prennent la même valeur | Test unitaire : un concept utilisé seulement sur des positions justes ne perd jamais de valeur |
| Non-déterminisme | Deux exécutions divergent | Aucun `HashMap` itéré dans un ordre qui influence le résultat (trier les clés ou utiliser `BTreeMap`) ; RNG unique passé explicitement |
| Biais de langue | Code qui traite l'espace, la ponctuation ou les accents à part | Revue de code : aucune constante d'octet hors `0..=255` générique |
| Optimiser avant de mesurer | Temps perdu sur M7 avant que M5 soit validé | L'ordre des jalons est strict |

### Ce que l'IA développeuse ne doit pas faire

- Changer une formule, un seuil hors de sa plage ou une structure de données sans l'avoir consigné et justifié dans `DECISIONS.md`.
- Ajouter un module qui n'est pas décrit ici.
- Annoncer un jalon réussi sans le tableau de mesures et les commandes de reproduction.
- Contourner un échec en baissant un critère d'acceptation.

## Glossaire

| Terme | Sens dans ce document |
| --- | --- |
| Ablation | Expérience où l'on retire un mécanisme pour mesurer ce qu'il apporte |
| Atome | Concept représentant un octet (identifiants 0 à 255) |
| Bits par octet (bpo) | Coût moyen de prédiction d'un octet ; plus bas = meilleur |
| Chunk | Concept formé de deux concepts qui se suivent souvent |
| Class | Concept qui regroupe des concepts au comportement proche |
| Concept | Unité de savoir de Noème : reconnaît, prédit, se relie, peut s'exécuter |
| Consolidation | Passage périodique d'abstraction et d'oubli |
| Context | Concept représentant une suite de 1 à 6 concepts, porteur de prédictions |
| Entropie de branchement | Incertitude sur ce qui suit un contexte ; sa remontée signale une frontière |
| Espace de travail | Ensemble d'au plus 16 concepts actifs où se déroule le raisonnement |
| Factorisation | Phase « sommeil » qui extrait des sous-procédures communes |
| Induction | Phase « éveil » qui cherche une procédure à partir d'exemples |
| Proc | Concept contenant un programme pour la VM |
| Provenance | Graphe qui relie chaque valeur produite aux concepts qui l'ont produite |
| Rejeu contrefactuel | Rejouer un épisode sans un concept pour mesurer sa responsabilité |
| Template | Context ou Chunk généralisé dont un élément est une Class |
| Tick | Un pas de la boucle principale |
| Trace d'éligibilité | Mémoire décroissante de l'usage d'un concept, pour les récompenses différées |
| Vérificateur | Fonction de l'environnement qui dit si une sortie est juste, et où |
