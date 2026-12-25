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
[Kintsugi](https://github.com/kamilrybacki/kintsugi) and compiled into the program. Nothing leaves your machine.

[In GitHub Actions](#in-github-actions) |
[Between your agent and your secrets](#between-your-agent-and-your-secrets) |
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
| `changes-only` | `true` | `false` looks at all files |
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
| [`src/hook.rs`](src/hook.rs) | the format of Claude Code |

[MIT](LICENSE). CredData is published by Samsung under the Apache License 2.0.
