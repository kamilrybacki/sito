# Learning

Every project has strings that look like keys and aren't, and maybe a key that looks like nothing. You can teach both to sito. It
learns on your machine, within a few seconds, and keeps the result in the folder `.sito/`.

## From false alarms

Mark the lines with `sito:allow`, then let it learn from all of them:

```rust title="tests/vectors.rs"
const KEY: &str = "3f786850e387550fdab836ed7e6dc881"; // sito:allow, from the standard
const KEY_2: &str = "9a0364b9e99bb480dd25e1f0284c8555"; // sito:allow
const KEY_3: &str = "1121cfccd5913f0a63fec40a6ffd44ea"; // sito:allow
```

```console
$ sito learn
3 new strings from `sito:allow` comments.
3 strings known in total.
New weights get 3 of 3 right, before it was 0.
On other strings it's 96.2% right, before 97.0%.
Stored in .sito/weights.bin.
```

The more examples it has seen, the more similar strings it leaves alone without a comment.

## It learns a shape, not a name

**Read this before you teach it that something is harmless.** Sito only sees the [16 numbers](how-it-works.md#3-the-network). For it,
`KEY: &str = "3f78…"` and `password: "3f78…"` are the same: a word that hints at a secret, a quote, and 32 hexadecimal digits. If it learns
to overlook one, it overlooks the other.

This is what `sito scan` still reports after it has learned from lines like those above. For each case, it got 1,000 new random
strings, ten times:

| Lessons | `KEY: &str = "4f…"` | `password: "4f…"` | `api_key=4f…` | `password: "x7Kq…"` |
|---|---|---|---|---|
| 0 | 88% | 87% | 100% | 100% |
| 1 | 82% | 82% | 100% | 100% |
| 3 | 35% | 34% | 100% | 100% |
| 10 | 1% | 1% | 99% | 100% |
| 30 | 1% | 0% | 99% | 100% |

After ten lessons the test vectors are quiet, and so is a real password of the same shape. Other shapes are found as before. So ask
yourself whether a real secret in your project could look like this.

- **If not**, let it learn.
- **If it could**, keep the comments, or leave the files out when you scan. To keep sito from learning from them, leave them out there, too:
  `sito learn --skip tests/vectors.rs`.

## From your own examples

You can also tell it directly. Pipe in a line with the string and what stands around it, because that's what it learns from:

```sh
echo 'door code = kx93mfhq20vbz71p' | sito learn --secret      # this was missed
echo 'KEY: 5a19f3173586b4c42f84' | sito learn --harmless       # this was a false alarm
```

A line counts as one lesson with `--secret`, where sito takes the most suspicious string in it. With `--harmless` it takes them all.

What a person says this way counts for more than a comment, and a comment counts for more than a [judge](judge.md).

## Keep the result

Commit the folder `.sito/`. `sito scan` and the [action](github-action.md) use it from then on.

| File | What's in it |
|---|---|
| `.sito/labels.csv` | what was learned and where it comes from, one line per string. It has numbers such as the length and the share of digits, not the string itself |
| `.sito/weights.bin` | the weights of the network, 1216 bytes |

`sito scan` looks for `.sito/` in the current folder, so call it at the top of the repository.

The pipe and the hook don't use it by themselves, because a folder that you cloned could bring weights that let secrets through.
If you trust it, name the file:

```sh
export SITO_WEIGHTS=.sito/weights.bin
```

## What new weights have to pass

A few wrong lessons must not make sito blind. New weights are only stored if they

- get more of your strings right than the ones before,
- pass all of sito's own cases,
- keep [both rules](how-it-works.md#two-rules-that-always-hold) for every possible input, and
- lose at most one percentage point on strings that you never mentioned.

If they don't, the old ones stay and `sito learn` says so. The labels are kept, so the next lesson may help.

These checks catch weights that are broken in general. They don't notice if sito becomes blind for
[one shape](#it-learns-a-shape-not-a-name).

Every time weights are read from a file, sito checks the cases and the rules again.

## Take something back

Delete the line from `.sito/labels.csv`, delete `.sito/weights.bin` and run `sito learn` again. To start over, delete the folder.

**Look at new lines that say `no` before you merge them.** They say what sito will overlook.

## What it can't learn

The network only decides about strings that have at least 16 characters, among them a letter and a digit, and no
[known format](what-it-finds.md#known-formats). For anything else, a comment still keeps `sito scan` quiet, but it teaches nothing.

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
away. With `skip` you keep it from learning from [files where it shouldn't](#it-learns-a-shape-not-a-name).

With the token of the job, other workflows for this pull request wait until somebody with write access approves them. With a token of
its own, they start right away.
