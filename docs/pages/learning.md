# Learning

Every project has strings that look like keys and aren't, and maybe a key that looks like nothing. You can teach both to sito. It
learns on your machine, within a few seconds, and keeps the result in the folder `.sito/`.

Learning is for kinds of strings. If you want sure results for one name or one line, write down what is [always secret](always.md).

## From false alarms

Mark the lines with `sito:allow`, then let it learn from all of them:

```rust title="src/keys.rs"
fn from(key: PrivatePkcs8KeyDer) -> Self; // sito:allow
let key = RsaPkcs1KeyParserV2; // sito:allow
let secret: SecP256r1MLKEM768Secret; // sito:allow
const KEY: &str = "3f786850e387550fdab836ed7e6dc881"; // sito:allow, from the standard
```

```console
$ sito learn
4 new strings from `sito:allow` comments.
4 strings known in total.
1 of them can't be told from a random key. Learning such strings would make sito blind for real keys, so these places still need a comment:
  src/keys.rs:4
New weights get 3 of 3 right, before it was 0.
On other strings it's 97.2% right, before 97.0%.
Stored in .sito/weights.bin.
```

From now on, the three names don't need a comment, and it has become a little more careful with other names of this kind:

```console
$ echo 'fn from(key: PrivatePkcs8KeyDer) -> Self;' > src/more.rs
$ sito scan src
0 secrets found
```

## What it refuses to learn

Sito only sees the [16 numbers](how-it-works.md#3-the-network) that describe a string. For it, `KEY: &str = "3f78…"` from a standard and
`token: "3f78…"` from your configuration are the same. If it learned to overlook one, it would overlook the other.

So it compares every string that somebody calls harmless with 2,400 random keys of common shapes. If the string looks just like one of
them, it stays out of the training. The comment in its line still works, and `--skip` leaves out whole files with such strings.

What it does learn are strings that are different in some way: names of types, paths, identifiers. This is what `sito scan` reports
after lessons with names such as `RsaPkcs1KeyParserV2`. For each case, it got 1,000 new strings, ten times:

| Lessons | names of types | `token: "4f…"` | `auth_key=4f…` | `token: "x7Kq…"` |
|---|---|---|---|---|
| 0 | 18% | 87% | 100% | 100% |
| 1 | 18% | 87% | 100% | 99% |
| 3 | 17% | 87% | 100% | 99% |
| 10 | 14% | 92% | 100% | 100% |
| 30 | 7% | 95% | 100% | 99% |

**Before version 1.2, this was different.** Ten test vectors were enough to make sito overlook real keys. If your `.sito/weights.bin` was
made that way, sito notices it, says so and uses the weights in the program. Run `sito learn` again.

## From missed secrets

Put `sito:secret` into the line of a secret that sito has missed. `sito learn` reads these comments, too. If the string has at least 16 characters, with a
letter and a digit, the network learns what it looks like and finds similar ones. In every case, sito makes sure that it finds this name again,
if necessary by [writing it down](always.md#let-sito-write-the-list).

## From your own examples

You can also tell it directly. Pipe in a line with the string and what stands around it, because that's what it learns from:

```sh
echo 'door code = kx93mfhq20vbz71p' | sito learn --secret      # this was missed
echo 'KEY: 5a19f3173586b4c42f84' | sito learn --harmless       # this was a false alarm
```

With `--secret`, sito takes the value behind the name. If there are several names, it takes those that say password, key or the like, and asks if
none does. With `--harmless` it takes all strings in the line.

What a person says this way counts for more than a comment, and a comment counts for more than a [judge](judge.md).

## Keep the result

Commit the folder `.sito/`. `sito scan` and the [action](github-action.md) use it from then on.

| File | What's in it |
|---|---|
| `.sito/labels.csv` | what was learned and where it comes from, one line per string. It has numbers such as the length and the share of digits, not the string itself |
| `.sito/weights.bin` | the weights of the network, 1216 bytes |
| `.sito/always.txt` | the names of secrets that no network can learn, if there are any |

`sito scan` looks for `.sito/` in the current folder, so call it at the top of the repository.

Masking doesn't use the weights by itself, because a folder that you cloned could bring weights that let secrets through.
If you trust it, name the file:

```sh
export SITO_LEARNED_WEIGHTS_FILE=.sito/weights.bin
```

## What new weights have to pass

New weights are only stored if they

- get more of your strings right than the ones before,
- find as many typical keys as the weights in the program, or at most a tenth fewer of one shape,
- pass all of sito's own cases,
- keep [both rules](how-it-works.md#two-rules-that-always-hold) for every possible input, and
- lose at most one percentage point on strings that you never mentioned.

If they don't, the old ones stay and `sito learn` says so. The labels are kept, so the next lesson may help. Every time weights are read
from a file, sito checks the cases, the rules and the typical keys again.

Everything that you didn't mention is supposed to stay as it was. [Measurements](measurements.md#what-learning-costs) says how well that
works.

## Take something back

Delete the line from `.sito/labels.csv`, delete `.sito/weights.bin` and run `sito learn` again. To start over, delete the folder.

**Look at new lines that say `no` before you merge them.** They say what sito will overlook.

## What it can't learn

What stands behind a [name that sito knows](always.md#names-that-sito-knows), such as `password`, is found without the network. New weights change nothing about
that, so keep `sito:allow` there. `sito learn` says how many of these comments there are.

The network only decides about strings that have at least 16 characters, among them a letter and a digit, and no
[known format](what-it-finds.md#known-formats). For anything else, `sito:allow` still keeps `sito scan` quiet, but it teaches nothing. A secret
of another kind needs a [name](always.md).

## On GitHub

This learns from new comments after each push to `main` and opens a pull request with the result:

```yaml title="learn.yml"
name: sito learns
on:
  push: { branches: [main] }
  workflow_dispatch:
permissions:
  contents: write
  pull-requests: write
jobs:
  learn:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: kamilrybacki/sito/learn@v1
```

GitHub only lets it open one if *Allow GitHub Actions to create and approve pull requests* is on, in the settings of the repository
under Actions, General. If it's off, it pushes the branch and gives you a link.

| Setting | Default | What it does |
|---|---|---|
| `path` | everything | files or folders to learn from, one per line |
| `skip` | nothing | files or folders to leave out, one per line |
| `branch` | `sito/learned` | the branch for the pull request. It is overwritten |
| `propose` | `true` | `false` only changes the files in `.sito/` |
| `token` | the one of the job | opens the pull request |

The output `changed` says whether there's something new. It refuses to run for pull requests, because strangers could teach it to look
away.

With the token of the job, other workflows for this pull request wait until somebody with write access approves them. With a token of
its own, they start right away.
