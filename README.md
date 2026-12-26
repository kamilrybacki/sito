# sito

[![ci](https://github.com/kamilrybacki/sito/actions/workflows/ci.yml/badge.svg)](https://github.com/kamilrybacki/sito/actions/workflows/ci.yml)

Takes secrets out of text before an agent, a model or a log gets to see it. *Sito* is Polish for sieve.

```sh
kubectl logs my-pod 2>&1 | sito
```

```text
commit 3f786850e387550fdab836ed7e6dc881de23001b
DATABASE_URL=postgres://app:[secret-f91c]@db.internal:5432/shop
"clientSecret": "[secret-daa6]"
sha256-Kd8vN2xQwR7yT5uJ3mZ1cL9pB6hF4gS0aE8iO2tY7nM= integrity ok
worker-node-europe-west-12 used [secret-daa6] after 35 ms
```

The commit and the checksum stay. The same secret always gets the same name, even in another text, so whoever reads it can still tell
that the worker used the client secret. Nothing leaves your machine.

**[Try it in your browser](https://kamilrybacki.github.io/sito/)**, or read the [documentation](docs/pages/quickstart.md).

## Install

```sh
cargo install --locked --git https://github.com/kamilrybacki/sito
```

The [releases](https://github.com/kamilrybacki/sito/releases) have finished programs for Linux, macOS and Windows.

## Use it

| | |
|---|---|
| **[Behind any program](docs/pages/pipe.md)** | `docker compose logs --follow 2>&1 \| sito` |
| **[Between your agent and the model](docs/pages/agents.md)** | with hooks for Claude Code, which pass on what tools return and what you type |
| **[In every pull request](docs/pages/github-action.md)** | `- uses: kamilrybacki/sito@v1`. It needs no account and no token, and only looks at what's new |
| **[Before every commit](docs/pages/scan.md#before-every-commit)** | `exec sito scan --staged` in `.git/hooks/pre-commit` |

If a string only looks like a secret, put the comment `sito:allow` into its line. Sito can also
[learn from your repository](docs/pages/learning.md), if you want with a [language model as judge](docs/pages/judge.md).

**A secret that was pushed is no longer one.** Replace it where it comes from. Deleting the line isn't enough, because it stays in the
history.

## How well it works

Keys with a known format, web tokens, private keys and passwords in addresses are found by ordinary code. The hard part is a random
string that could be a key or just a hash. That's decided by a [neural network of 1204 bytes](docs/pages/how-it-works.md), made with
[Kintsugi](https://github.com/kamilrybacki/kintsugi) and compiled into the program.

These are 97 projects from [CredData](https://github.com/Samsung/CredData) that it wasn't trained on, with 1,059 secrets and 8,931 other
strings:

| | Secrets found | False alarms |
|---|---|---|
| Telling name and entropy above 3 | 83.8% | 417 |
| [detect-secrets](https://github.com/Yelp/detect-secrets) 1.5.0 | 53.6% | 2,274 |
| `sito scan` | 84.1% | 154 |
| The pipe and the hook | 90.3% | 232 |

[Measurements](docs/pages/measurements.md) says what these numbers mean and how to repeat them.

**It misses about one in ten.** A key with a name that says nothing, a short password and a UUID stay in the text. Read
[what gets through](docs/pages/what-it-finds.md#what-gets-through) before you rely on it.

## More

[Reference](docs/pages/reference.md) |
[Security](docs/pages/security.md) |
[Troubleshooting](docs/pages/troubleshooting.md) |
[Rust library](docs/pages/library.md) |
[Working on sito](docs/pages/development.md)

[MIT](LICENSE). CredData is published by Samsung under the Apache License 2.0.
