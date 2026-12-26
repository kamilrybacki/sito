# sito

[![ci](https://github.com/kamilrybacki/sito/actions/workflows/ci.yml/badge.svg)](https://github.com/kamilrybacki/sito/actions/workflows/ci.yml)

Takes secrets out of text before an agent, a model or a log gets to see it. *Sito* is Polish for sieve.

```sh
kubectl logs my-pod 2>&1 | sito
```

```text
commit 3f786850e387550fdab836ed7e6dc881de23001b
DATABASE_URL=postgres://app:[secret]@db.internal:5432/shop
"clientSecret": "[secret-daa6]"
sha256-Kd8vN2xQwR7yT5uJ3mZ1cL9pB6hF4gS0aE8iO2tY7nM= integrity ok
worker-node-europe-west-12 used [secret-daa6] after 35 ms
```

The commit and the checksum stay. The same key always gets the same name, even in another text, so whoever reads it can still tell
that the worker used the client secret. Nothing leaves your machine.

**[Try it in your browser](https://kamilrybacki.github.io/sito/)**, or read the [documentation](docs/pages/quickstart.md).

## Install

```sh
cargo install --locked --git https://github.com/kamilrybacki/sito
```

The [releases](https://github.com/kamilrybacki/sito/releases) have finished programs for Linux, macOS and Windows.

## Use it

**Mask** secrets, so that nobody gets to see them:

- [In a terminal](docs/pages/masking.md): `docker compose logs --follow 2>&1 | sito`
- [In Claude Code](docs/pages/agents.md), by itself: hooks pass on what tools return and what you type, without the secrets

**Scan** for them. That says where they are and changes nothing:

- [Files and commits](docs/pages/scan.md): `sito scan`, or `sito scan --staged` before every commit
- [Every pull request](docs/pages/github-action.md): `- uses: kamilrybacki/sito@v1`. It needs no account and no token, and only looks at what's new

**Correct** it when it's wrong:

- [It misses something](docs/pages/always.md): put the comment `sito:secret` into the line, or a name such as `DOOR_CODE =` into `.sito/always.txt`
- It reports something harmless: put the comment `sito:allow` into the line
- [It should know that by itself](docs/pages/learning.md): `sito learn` learns from these comments, if you want with a [language model as judge](docs/pages/judge.md)

**A secret that was pushed is no longer one.** Replace it where it comes from. Deleting the line isn't enough, because it stays in the
history.

## How well it works

Keys with a known format, web tokens, private keys, and passwords with a name in front or in a command such as `curl -u …` are found by
ordinary code. The hard part is a random string that could be a key or just a hash. That's decided by a [neural network of 1204 bytes](docs/pages/how-it-works.md), made with
[Kintsugi](https://github.com/kamilrybacki/kintsugi) and compiled into the program.

These are 98 real projects from [CredData](https://github.com/Samsung/CredData) that it wasn't trained on, with 1,013 random keys and tokens
in them:

| | Random keys found | False alarms |
|---|---|---|
| **sito, masking** | **89.2%** | **445** |
| **sito, scanning** | **84.5%** | **305** |
| [detect-secrets](https://github.com/Yelp/detect-secrets) 1.5.0 | 51.6% | 3,612 |
| [gitleaks](https://github.com/gitleaks/gitleaks) 8.30.1 | 45.6% | 50 |
| [betterleaks](https://github.com/betterleaks/betterleaks) 2.0.3 | 43.5% | 282 |

Of short passwords it finds 79%, because it [knows what they're called](docs/pages/always.md#names-that-sito-knows). The next best is detect-secrets with 59%.
[Compared with others](docs/pages/benchmark.md) has eight scanners, more data and everything that's needed to repeat it.

**It misses about one in nine random keys and one in five short passwords.** A key with a name that says nothing and a password such as `admin123`, which looks
like an example, stay in the text. Read
[what gets through](docs/pages/what-it-finds.md#what-gets-through) before you rely on it.

## More

[Reference](docs/pages/reference.md) |
[Measurements](docs/pages/measurements.md) |
[Security](docs/pages/security.md) |
[Troubleshooting](docs/pages/troubleshooting.md) |
[Rust library](docs/pages/library.md) |
[Working on sito](docs/pages/development.md)

[MIT](LICENSE). CredData is published by Samsung under the Apache License 2.0.
