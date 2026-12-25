# sito

Takes secrets out of text before an agent, a model or a log gets to see it. *Sito* is Polish for sieve.

```sh
kubectl logs my-pod | sito
```

```text
commit 3f786850e387550fdab836ed7e6dc881de23001b
DATABASE_URL=postgres://app:[secret-1]@db.internal:5432/shop
"clientSecret": "[secret-2]"
sha256-Kd8vN2xQwR7yT5uJ3mZ1cL9pB6hF4gS0aE8iO2tY7nM= integrity ok
worker-node-europe-west-12 used [secret-2] after 35 ms
```

The commit and the checksum stay. The same secret always gets the same number, so whoever reads the text can still tell
that the worker used the client secret.

Keys with a known format, such as `ghp_…`, web tokens and private keys, are found by ordinary code. The hard part is a random
string that could be a key or just a hash. That's decided by a neural function of 1140 bytes, made with
[Kintsugi](https://github.com/kamilrybacki/kintsugi) and compiled into the program. Nothing leaves your machine.

## Install

```sh
cargo install --git https://github.com/kamilrybacki/sito
```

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

**Two gaps to know about.** Claude Code only lets hooks replace the output of tools that succeed. If a command prints a
secret and then fails, the model sees it. And if `sito hook` itself fails, for example because it isn't installed, Claude Code
goes on without it.

## Files and folders

```sh
sito scan src/ logs/app.log    # exits with 1 if there's a secret, so it fits into CI
sito scan --careful            # finds more, with more false alarms
```

It prints the place and the first four characters.

## How well it works

[CredData](https://github.com/Samsung/CredData) has lines from 337 real projects in which people marked the secrets. The real
ones were replaced by random strings of the same kind. The network learned from 233 of the projects. 100 of the others have
strings to look at, 1,314 of them secrets and 12,038 not:

| | Secrets found | False alarms |
|---|---|---|
| Telling name and entropy above 3 | 64.6% | 1,368 |
| Telling name and entropy above 4 | 35.1% | 407 |
| [detect-secrets](https://github.com/Yelp/detect-secrets) 1.5.0 | 50.1% | 1,404 |
| Network alone | 72.1% | 477 |
| **sito** | **81.8%** | **512** |

A string counts if it has at least 16 characters, among them a digit. detect-secrets also looks for shorter passwords, which
aren't part of this. Some of the false alarms are keys that nobody marked.

It reads about 40 MB of source code per second on one core.

Two rules are proven for every input:

- A name followed by a long random mix of letters and digits is always taken out.
- Long names made of words are never touched, unless the text in front of them mentions a secret.

[`src/guess.rs`](src/guess.rs) says what "long" and "random" mean exactly.

## What it can't do

- **It misses almost one in five.** Use it as a safety net, not as permission to put secrets into logs.
- **Short passwords get through.** `hunter2` looks like any other word.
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
| [`src/piece.rs`](src/piece.rs) | cuts text into strings and describes them in 15 numbers |
| [`src/guess.rs`](src/guess.rs) | the neural function, its cases and its rules |
| [`src/hook.rs`](src/hook.rs) | the format of Claude Code |

[MIT](LICENSE). CredData is published by Samsung under the Apache License 2.0.
