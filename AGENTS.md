# Working on sito

For agents and people who change sito itself. How to use it is in [`docs/pages/`](docs/pages/quickstart.md), and what each file does is
in [Working on sito](docs/pages/development.md).

## What has to stay true

- **Nothing leaves the machine** unless somebody has named a judge. Then the judge gets lines without the secret in them.
- **No secret in any output.** `scan` prints four characters at most and never more than a quarter, `.sito/labels.csv` has only numbers, `.sito/always.txt` has only names, and error messages name
  a line and not what is in it.
- **Whoever opens a pull request can't teach sito to overlook it.** Its scan uses the weights of the other branch. For the same
  reason masking only uses learned weights that somebody has named in `SITO_LEARNED_WEIGHTS_FILE`.
- **`.sito/always.txt` can only add secrets.** That's why masking uses it without being told, and why a broken one must not stop it. Names that sito knows
  by itself can only be taken away with `SITO_BUILT_IN_SECRET_NAMES=off`, by whoever runs it.
- **Weights from a file are never trusted.** They have to pass all cases and both laws each time they are read.
- **The numbers in the documentation were measured.** After a change of the network, of `src/piece.rs`, `src/known.rs`, `src/command.rs`, `src/public.rs` or `src/common.rs` run
  `./teach.sh CredData` and `python3 docs/source/measure.py target/release/sito`, and write down what they say, in `docs/pages/` and in
  the README. If you can't measure a number, leave it out.
- **Labels stay unless there's a reason.** `./teach.sh CredData new` draws other ones, and the network can get better or much worse by that alone. See
  [Train it again](docs/pages/development.md#train-it-again).
- **What sito leaves alone has an exact form.** A rule in `src/public.rs` or `src/common.rs` must not lose a single secret in the projects that `teaches` picks.
- **A program is on the list because of its documentation.** `COMMANDS` in `src/command.rs` says where a program expects a password. Don't guess: the
  same option is a port, a path or a question for others. Each command is read once, so that one long line can't stop anybody's work.
- **A built-in name has to earn its place.** Those in `src/common.rs` count for everybody. Try a new one on the projects of CredData that `teaches` in `src/bin/teach.rs`
  picks, never on the others, and on code that isn't in `bench/`.
- **The comparison with other scanners is fair.** Its rules are in [Compared with others](docs/pages/benchmark.md#the-rules). After a change in what
  sito finds, run [`bench/`](bench/README.md) again, `names` last, and publish what comes out, also where sito gets worse. If a result leads to a change in
  sito, say so on that page and test it on data that nobody has looked at.
- **Learning must not make sito blind.** `src/typical.rs` has the keys that no weights may overlook. To see what learning does to code that no
  lesson is about, run `cargo run --release --features tune --bin teach -- lessons <folder with packages>`.
- **`action/*.sh` has to work with Bash 3.2**, because macOS has nothing newer. Settings reach the scripts as variables and never as
  a part of the script, so no value can become a command.

## Checks

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --all-targets --features tune -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --locked
cargo test --locked
cargo nemalite check                             # the weights follow from the labels
shellcheck -x action/run.sh action/learn.sh
```

CI does all of this and then uses the action and `learn/` on Linux, macOS and Windows. The examples of secrets in the tests are made up.

## Documentation

Write in `docs/pages/`, one file per page. `docs/source/web/` has the start page and the frame, `docs/assets/` the style, the scripts
and the fonts. Then run `python3 docs/source/build.py`. It writes `docs/*.html`, `docs/search.json`, `docs/llms*.txt` and
`docs/images/measurements.svg`, so don't edit those.

- **What the pages say is tested.** `cargo test` runs every command behind `$` and compares the output, compiles the code of
  [the library](docs/pages/library.md), follows the links and compares the tables with the code. A block with a `title` becomes a file, and
  `<!-- run: … -->` runs a command that readers don't see.
- **The sieve on the start page is sito itself.** After a change in `src/`, build it again:

  ```sh
  cd docs/source/demo && rustup target add wasm32-unknown-unknown
  cargo test && cargo build --release --target wasm32-unknown-unknown
  cp target/wasm32-unknown-unknown/release/demo.wasm ../../assets/sito.wasm && node check.mjs
  ```

- **The website loads nothing from elsewhere**, and its `Content-Security-Policy` forbids it. Keep that, people paste logs into it.
- Short sentences and plain words. Say what doesn't work as clearly as what does.
- **Sito masks, or it scans.** Those are the two names, everywhere. *Masking* takes secrets out of a text, behind `| sito` or in `sito hook`.
  *Scanning* says where they are. "Hook" is only for what Claude Code or Git calls one.
- The website explains these words in a note under each of them. They are in `TERMS` in `docs/source/build.py`, two sentences each. Mark
  nothing in the pages.

## A new version

1. Change `version` in `Cargo.toml` and in `Cargo.lock`, and the version in `docs/pages/`, and push.
2. When CI is green, publish a [release](https://github.com/kamilrybacki/sito/releases/new) with the tag `vX.Y.Z`.
3. The workflow `release` adds the programs and moves `v1`. After that `published action` uses it like everybody else.

Until there is a release for the version in `Cargo.toml`, the action compiles sito itself, which takes half a minute.
