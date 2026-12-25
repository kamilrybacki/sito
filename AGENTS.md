# Working on sito

For agents and people who change sito itself. How to use it is in the [README](README.md), and what each file in `src/` does is
in the table at its end.

## What has to stay true

- **Nothing leaves the machine** unless somebody has named a judge. Then the judge gets lines without the secret in them.
- **No secret in any output.** `scan` prints the first four characters, `.sito/labels.csv` has only numbers, and error messages name
  a line and not what is in it.
- **Whoever opens a pull request can't teach sito to overlook it.** Its scan uses the weights of the other branch. For the same
  reason the pipe and the hook only use learned weights that somebody has named in `SITO_WEIGHTS`.
- **Weights from a file are never trusted.** They have to pass all cases and both laws each time they are read.
- **The numbers in the README were measured.** After a change of the network, of `src/piece.rs` or of `src/known.rs` run
  `./teach.sh CredData` and write down what it says.
- **`action/*.sh` has to work with Bash 3.2**, because macOS has nothing newer. Settings reach the scripts as variables and never as
  a part of the script, so no value can become a command.

## Checks

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --all-targets --features tune -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --locked
cargo test --locked
cargo kintsugi check                             # the weights follow from the labels
shellcheck -x action/run.sh action/learn.sh
```

CI does all of this and then uses the action and `learn/` on Linux, macOS and Windows. The examples of secrets in the tests are made up.

## A new version

1. Change `version` in `Cargo.toml` and in `Cargo.lock`, and push.
2. When CI is green, publish a [release](https://github.com/kamilrybacki/sito/releases/new) with the tag `vX.Y.Z`.
3. The workflow `release` adds the programs and moves `v1`. After that `published action` uses it like everybody else.

Until there is a release for the version in `Cargo.toml`, the action compiles sito itself, which takes half a minute.
