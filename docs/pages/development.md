# Working on sito

You need a stable [Rust](https://rustup.rs) and, for the documentation, Python.

```sh
git clone https://github.com/kamilrybacki/sito && cd sito
cargo test
cargo run -- scan examples
```

## Where things are

| File | What it does |
|---|---|
| [`src/known.rs`](../../src/known.rs) | secrets with a known format |
| [`src/piece.rs`](../../src/piece.rs) | cuts text into strings and describes them in 16 numbers |
| [`src/guess.rs`](../../src/guess.rs) | the network, its cases and its rules |
| [`src/always.rs`](../../src/always.rs) | what is secret because somebody said so |
| [`src/clean.rs`](../../src/clean.rs) | puts the four together and masks what they find |
| [`src/scan.rs`](../../src/scan.rs) | files, folders and commits |
| [`src/hook.rs`](../../src/hook.rs) | the format of Claude Code |
| [`src/learn.rs`](../../src/learn.rs) | learning, and what new weights have to pass |
| [`src/typical.rs`](../../src/typical.rs) | random keys that no learned weights may overlook |
| [`src/judge.rs`](../../src/judge.rs) | what the language model gets to see |
| [`src/weights.rs`](../../src/weights.rs) | the file with the weights |
| [`action/`](../../action) | the scripts of both actions |
| [`.seams/`](../../.seams) | the labels, and the weights that follow from them |
| [`bench/`](../../bench) | the comparison with other scanners |
| [`docs/`](../../docs) | this documentation |

[`AGENTS.md`](../../AGENTS.md) has the checks that CI runs and what has to stay true.

## Add a format

If a service has keys that begin with something of their own, add a line to `PREFIXES` in `src/known.rs`: the beginning, and how many
characters follow at least. Add the service to [Known formats](what-it-finds.md#known-formats), too. A test compares the two.

Take a beginning that is long enough, or many characters behind it. `cio` alone would find *cioccolato*, with 32 more characters it
doesn't.

## Train it again

After a change in `src/piece.rs`, `src/known.rs` or the network, the labels have to be made again:

```sh
./teach.sh CredData
```

[Measurements](measurements.md#repeat-it) says how to get CredData. Write the new numbers into the documentation.

## The documentation

The pages are in [`docs/pages/`](../../docs/pages). You can read them on GitHub, and `docs/source/build.py` makes the website from them:

```sh
pip install -r docs/source/requirements.txt
python3 docs/source/build.py
```

`cargo test` runs every example that begins with `$` and compares what it prints. A block with a `title` becomes a file with that name for
the examples below it. The examples of secrets are made up. Please don't use real ones, also not old ones.
