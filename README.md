# sito

[![ci](https://github.com/kamilrybacki/sito/actions/workflows/ci.yml/badge.svg)](https://github.com/kamilrybacki/sito/actions/workflows/ci.yml)

Takes secrets out of text before an agent, a model or a log gets to see it. *Sito* is Polish for sieve.

```sh
kubectl logs my-pod | sito
```

```text
commit 3f786850e387550fdab836ed7e6dc881de23001b
DATABASE_URL=postgres://app:[secret-0cea]@db.internal:5432/shop
"clientSecret": "[secret-8fc5]"
sha256-Kd8vN2xQwR7yT5uJ3mZ1cL9pB6hF4gS0aE8iO2tY7nM= integrity ok
worker-node-europe-west-12 used [secret-8fc5] after 35 ms
```

The commit and the checksum stay. The same secret always gets the same name, even in another text, so whoever reads it can
still tell that the worker used the client secret.

Keys with a known format, such as `ghp_…` or `tskey-…`, web tokens, private keys and passwords in addresses are found by
ordinary code. The hard part is a random
string that could be a key or just a hash. That's decided by a neural function of 1204 bytes, made with
[Kintsugi](https://github.com/kamilrybacki/kintsugi) and compiled into the program. It can learn from your repository. Nothing leaves your machine unless you add a judge.

[In GitHub Actions](#in-github-actions) |
[Between your agent and your secrets](#between-your-agent-and-your-secrets) |
[It learns from your repository](#it-learns-from-your-repository) |
[How well it works](#how-well-it-works) |
[What it can't do](#what-it-cant-do)

## In GitHub Actions

Put this into `.github/workflows/sito.yml`:

```yaml
name: secrets
on: [push, pull_request]
permissions:
  contents: read
jobs:
  sito:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: kamilrybacki/sito@v1
```

It marks lines with a secret and fails the job. By default it only looks at what a pull request or a push adds, so old findings
don't get in the way. It needs no account and no token, and nothing leaves the runner. Linux, macOS and Windows work.

| Setting | Default | What it does |
|---|---|---|
| `path` | everything | files or folders to scan, one per line |
| `skip` | | files or folders to leave out, one per line |
| `changes-only` | `true` | looks at what a push or a pull request adds. A new branch or tag is compared with the main branch. `false` looks at all files |
| `careful` | `false` | finds more, with more false alarms |
| `fail` | `true` | `false` only marks the lines |

The output `secrets` says how many there are. If a string only looks like a secret, add the comment `sito:allow` to its line.

**A secret that was pushed is no longer one.** Replace it where it comes from. Deleting the line isn't enough, because it stays in
the history.

## Install

```sh
cargo install --git https://github.com/kamilrybacki/sito
```

The [releases](https://github.com/kamilrybacki/sito/releases) have finished programs for Linux, macOS and Windows.

## Between your agent and your secrets

An agent that runs `cat .env` or reads a log sends the result to a model. With this in `~/.claude/settings.json`, Claude Code
passes the output through `sito` first:

```json
{
  "hooks": {
    "PostToolUse": [{ "matcher": "*", "hooks": [{ "type": "command", "command": "sito hook" }] }],
    "UserPromptSubmit": [{ "hooks": [{ "type": "command", "command": "sito hook" }] }]
  }
}
```

The first one replaces secrets in what tools return. The second one stops a prompt with a secret in it and says why. Agents
without hooks can still use the pipe.

Claude Code only lets `PostToolUse` replace the output of tools that succeed. If a command prints a secret and then fails, the
model sees it. This closes the gap for commands:

```json
"PreToolUse": [{ "matcher": "Bash", "hooks": [{ "type": "command", "command": "sito hook" }] }]
```

It changes `npm test` so that its output goes through `sito` whatever happens. The exit code and the folder stay as they would
be, in bash and in zsh. The price: Claude Code compares its permission rules with the changed command, so a rule like
`Bash(npm test)` no longer fits and it asks more often.

If `sito hook` itself fails, for example because it isn't installed, Claude Code goes on without it. Try it with a made-up key
before you rely on it.

## Files, folders and commits

```sh
sito scan src/ logs/app.log    # exits with 1 if there's a secret, so it fits into CI
sito scan --staged             # only the lines you're about to commit
sito scan --since main         # only what's new compared to a commit or branch
sito scan --skip tests/data    # leaves something out
sito scan --careful            # finds more, with more false alarms
```

It prints the place and the first four characters. To check every commit, put `exec sito scan --staged` into
`.git/hooks/pre-commit` and make that file executable. If a string only looks like a secret, add the comment `sito:allow` to its
line.

## It learns from your repository

Every project has strings that look like keys and aren't, and maybe a key that looks like nothing. You can teach both:

```sh
sito learn                                                  # from all `sito:allow` comments
echo 'door code = kx93mfhq20vbz71p' | sito learn --secret   # this was missed
echo 'KEY: 5a19f3173586b4c42f84' | sito learn --harmless    # this was a false alarm
```

```text
9 new strings from `sito:allow` comments.
9 strings known in total.
New weights get 9 of 9 right, before it was 0.
On other strings it's 96.6% right, before 97.0%.
Stored in .sito/weights.bin.
```

This takes from a tenth of a second to a few seconds, on your machine. Commit the folder `.sito/`, and `sito scan` and the action
use it from then on, also for strings that are only similar.

| File | What's in it |
|---|---|
| `.sito/labels.csv` | what was learned and from where, one line per string. Only numbers such as the length and the share of digits, not the string |
| `.sito/weights.bin` | the weights, 1216 bytes. It can hold several sets, for example for two versions of sito |

New weights are only stored if they get more of your strings right than the old ones, pass all of sito's cases, keep
[both rules](#how-well-it-works) for every input and lose at most one percentage point on other strings. So 300 keys that somebody
calls harmless don't make it blind. A single wrong line may still do harm, so look at the lines with `no` in a review.

To start over, delete `.sito/`. To take something back, delete its line and `weights.bin` and run `sito learn` again.

The pipe and the hook only use learned weights if you name them, as in `SITO_WEIGHTS=.sito/weights.bin`. Otherwise a folder that
you cloned could bring weights that let secrets through.

### In GitHub Actions

```yaml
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
        env: # Only if you want a judge, see below.
          SITO_JUDGE_URL: ${{ vars.SITO_JUDGE_URL }}
          SITO_JUDGE_MODEL: ${{ vars.SITO_JUDGE_MODEL }}
          SITO_JUDGE_KEY: ${{ secrets.SITO_JUDGE_KEY }}
```

If there's something new, it opens a pull request with `.sito/`. GitHub only lets it do that if *Allow GitHub Actions to create and
approve pull requests* is on in the settings of the repository, under Actions. If not, it pushes the branch `sito/learned` and gives you a link.
Settings: `path`, `skip`, `branch`, `token`, and `propose: false` to only change the files.

In a pull request, scans use the weights of the branch it goes to, not the ones it brings. So nobody can teach sito to overlook
their own change.

### With a language model as judge

With `SITO_JUDGE_URL` and `SITO_JUDGE_MODEL`, `sito learn` also asks a language model about up to 60 strings that look like secrets
or almost. Any server with the chat API of OpenAI will do, Ollama too:

```sh
SITO_JUDGE_URL=http://localhost:11434/v1 SITO_JUDGE_MODEL=qwen3:8b sito learn
```

The model never gets the string itself. It sees the line with random characters of the same kind in its place, and with
everything else that sito takes for a secret removed. **The rest of the line does leave your machine** if the server is somewhere
else, and a short password in it would, too. What the judge says is listed with file and line. You overrule it with a comment, or
with `--secret` and `--harmless`.

## How well it works

[CredData](https://github.com/Samsung/CredData) has lines from 337 real projects in which people marked the secrets. The real
ones were replaced by random strings of the same kind. The network learned from most of the projects. These are 97 others, with
1,059 secrets and 8,931 other strings:

| | Secrets found | False alarms |
|---|---|---|
| Telling name and entropy above 3 | 83.8% | 417 |
| Telling name and entropy above 4 | 46.8% | 95 |
| [detect-secrets](https://github.com/Yelp/detect-secrets) 1.5.0 | 53.6% | 2,274 |
| **`sito scan`** | **84.1%** | **154** |
| **The pipe and the hook** | **90.3%** | **232** |

The pipe is more careful because a leak is worse than a word too many. A string counts if it has at least 16 characters, among
them a letter and a digit. detect-secrets also looks for shorter passwords, which aren't part of this. Some of the false alarms
are keys that nobody marked.

In 446 MB of source code from 429 Rust packages, `sito scan` complains about 392 strings. It reads at least
20 MB per second on one core.

Learning doesn't cost much of this. After nine false alarms from that source code, `sito scan` finds 84.7% on the 97 projects
with 144 false alarms. The pipe and the hook, if they use the same weights, find 87.8% with 218. In the source code, 314 strings
are left of the 392.

Two rules are proven for every input:

- A name followed by a long random mix of letters and digits is always taken out.
- Long names made of words are never touched, unless the text in front of them mentions a secret.

[`src/guess.rs`](src/guess.rs) says what "long" and "random" mean exactly.

## What it can't do

- **It misses about one in ten.** Use it as a safety net, not as permission to put secrets into logs.
- **Short passwords get through** unless they're in an address. `hunter2` looks like any other word.
- **Real passwords may be harder.** The ones in the measurement are random, and people like words.
- **UUIDs stay**, even though some services use them as keys.
- **Only text.** A secret in an image, an archive or in Base64 inside of something else isn't found.
- **The judge was only tried with a made-up server**, not with a real model. Look at what it says before you merge it.
- **An agent can still reach a secret** if it uses it without printing it. That's usually what you want, but it's no lock.

## Train it again

```sh
git clone https://github.com/Samsung/CredData
(cd CredData && pip install -r requirements.txt && python download_data.py --jobs 4)
./teach.sh CredData
```

The download takes a while, the training 20 seconds. The labels in `.seams/labels/` only have numbers such as the length and
the share of digits, no strings. `cargo kintsugi check` confirms that the weights follow from them.

| File | What it does |
|---|---|
| [`src/known.rs`](src/known.rs) | secrets with a known format |
| [`src/piece.rs`](src/piece.rs) | cuts text into strings and describes them in 16 numbers |
| [`src/guess.rs`](src/guess.rs) | the neural function, its cases and its rules |
| [`src/clean.rs`](src/clean.rs) | replaces what was found, for the pipe and the hook |
| [`src/scan.rs`](src/scan.rs) | files, folders and commits |
| [`src/hook.rs`](src/hook.rs) | the format of Claude Code |
| [`src/learn.rs`](src/learn.rs) | learning, and what new weights have to pass |
| [`src/judge.rs`](src/judge.rs) | what the language model gets to see |
| [`src/weights.rs`](src/weights.rs) | the file with the weights |

[MIT](LICENSE). CredData is published by Samsung under the Apache License 2.0.
