# flop-runs

Solves poker flops in daily batches with the open source [postflop-solver](https://github.com/b-inary/postflop-solver).

- `solver/`: a small runner that solves one flop after another.
- `tools/batch.sh`: one batch. It stops by itself, and the next batch goes on from the same place.
- `jobs/`, `results/`: the input and the solutions, encrypted (GnuPG, AES-256). The key is not in this repository.

License: AGPL-3.0, like the solver it uses.
