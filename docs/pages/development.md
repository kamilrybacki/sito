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
| [`src/command.rs`](../../src/command.rs) | where programs expect a password on the command line |
| [`src/piece.rs`](../../src/piece.rs) | cuts text into strings and describes them in 16 numbers |
| [`src/guess.rs`](../../src/guess.rs) | the network, its cases and its rules |
| [`src/always.rs`](../../src/always.rs) | what is secret because of its name, or because somebody said so |
| [`src/common.rs`](../../src/common.rs) | the names that sito knows, and what people write in place of a secret |
| [`src/public.rs`](../../src/public.rs) | what looks like a secret and is meant to be seen |
| [`src/clean.rs`](../../src/clean.rs) | puts it all together and masks what they find |
| [`src/scan.rs`](../../src/scan.rs) | files, folders and commits |
| [`src/hook.rs`](../../src/hook.rs) | the format of Claude Code |
| [`src/learn.rs`](../../src/learn.rs) | learning, and what new weights have to pass |
| [`src/typical.rs`](../../src/typical.rs) | random keys that no learned weights may overlook |
| [`src/judge.rs`](../../src/judge.rs) | what the language model gets to see |
| [`src/weights.rs`](../../src/weights.rs) | the file with the weights |
| [`action/`](../../action) | the scripts of both actions |
| [`.nemalite/`](../../.nemalite) | the labels, and the weights that follow from them |
| [`bench/`](../../bench) | the comparison with other scanners |
| [`docs/`](../../docs) | this documentation |

[`AGENTS.md`](../../AGENTS.md) has the checks that CI runs and what has to stay true.

## Add a format

If a service has keys that begin with something of their own, add it to `PREFIXES` in `src/known.rs`: the beginning, and how many
characters follow at least. Add the service to [Known formats](what-it-finds.md#known-formats), too. A test compares the two.

Take a beginning that is long enough, or many characters behind it. `cio` alone would find *cioccolato*, with 32 more characters it
doesn't.

## Add a command

If a program takes a password behind an option that doesn't say so, add it to `COMMANDS` in `src/command.rs`, and to the table under
[Commands](what-it-finds.md#commands). A test compares the two. Look into the documentation of the program first: is there a form without a
space, and what does the option mean for its other commands? An option such as `--password` needs no entry.

## Add a name

What passwords are called stands in `src/common.rs`, and [Names that sito knows](always.md#names-that-sito-knows) has the same list. A test compares the two. Count before you
add one: how many secrets does it find in real projects, and how much else stands behind it? `token` and `key` aren't on the list for that reason.
[With and without names](benchmark.md#with-and-without-names) says how the others were chosen.

## Train it again

After a change in `src/known.rs`, `src/command.rs` or `src/public.rs`, measure again. After one in `src/piece.rs` or the network, the labels have to be made again, too. That's what `new` is for:

```sh
./teach.sh CredData
./teach.sh CredData new
```

[Measurements](measurements.md#repeat-it) says how to get CredData. Write the new numbers into the documentation.

**New labels are a draw.** Large projects have more strings than are needed, and it matters which ones become labels. Of nine networks that only
differed in that, the loudest raised nearly four times as many alarms in ordinary code as the quietest, and the quietest found less than the one in the program. So compare a new
network with the old one, and only keep it if it's better.

## The documentation

The pages are in [`docs/pages/`](../../docs/pages). You can read them on GitHub, and `docs/source/build.py` makes the website from them:

```sh
pip install -r docs/source/requirements.txt
python3 docs/source/build.py
```

`cargo test` runs every example that begins with `$` and compares what it prints. A block with a `title` becomes a file with that name for
the examples below it. The examples of secrets are made up. Please don't use real ones, also not old ones.
