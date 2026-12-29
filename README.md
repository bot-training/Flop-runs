# flop-runs

Players that learn poker by playing against themselves, and flops solved in daily batches with the open source [postflop-solver](https://github.com/b-inary/postflop-solver).

- `solver/`: a small runner that solves one flop after another.
- `play/`: the self-play engine (Monte Carlo counterfactual regret minimisation): a full table before the flop, two or three players after it, tournaments and cash games, up to 5-bets.
- `tools/play.sh`: one session of self-play.
- `tools/batch.sh`: one batch. It stops by itself, and the next batch goes on from the same place.
- `jobs/spots.gpg`: what the number of each flop stands for. Every run saves its results to `main` as it goes, and the next run skips whatever is there.
- `jobs/`, `results/`: the input and the solutions, encrypted (GnuPG, AES-256). The key is not in this repository.

License: AGPL-3.0, like the solver it uses.

Self-play plays whole hands, from the first card to the river. A result holds every place before the flop and the 250 places after it that the players reach most. `jobs/start.gpg` is what is known already: the players start from it and correct it.
