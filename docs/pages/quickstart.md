# Quickstart

Sito can do two things:

- **Mask** secrets in a text, so that nobody gets to see them. That's for logs, and for what an agent sends to a model.
- **Scan** files and commits, and say where secrets are. That changes nothing.

Try both. This takes about five minutes.

## Install

With [Rust](https://rustup.rs):

```sh
cargo install --locked --git https://github.com/kamilrybacki/sito
```

Without Rust, take a finished program. This is for Linux on x86-64:

```sh
curl -sSfL https://github.com/kamilrybacki/sito/releases/latest/download/sito-x86_64-unknown-linux-musl.tar.gz | tar -xz ./sito
sudo mv sito /usr/local/bin/
```

| System | File |
|---|---|
| Linux, x86-64 | `sito-x86_64-unknown-linux-musl.tar.gz` |
| Linux, ARM | `sito-aarch64-unknown-linux-musl.tar.gz` |
| macOS, Apple silicon | `sito-aarch64-apple-darwin.tar.gz` |
| macOS, Intel | `sito-x86_64-apple-darwin.tar.gz` |
| Windows, x86-64 | `sito-x86_64-pc-windows-msvc.tar.gz` |

It's one file of about 2 MB. It needs no settings, no account and no network.

## Mask the secrets in a log

Here is a log with three things in it that shouldn't leave your machine, and two that only look like it:

```text title="app.log"
commit 3f786850e387550fdab836ed7e6dc881de23001b
DATABASE_URL=postgres://app:kT9vLm2x@db.internal:5432/shop
"clientSecret": "q8Zt-4nVxR2_kLw7JpYd0sHb3MfGc5Ea"
sha256-Kd8vN2xQwR7yT5uJ3mZ1cL9pB6hF4gS0aE8iO2tY7nM= integrity ok
worker-node-europe-west-12 used q8Zt-4nVxR2_kLw7JpYd0sHb3MfGc5Ea after 35 ms
```

Pour it through:

```console
$ sito < app.log
commit 3f786850e387550fdab836ed7e6dc881de23001b
DATABASE_URL=postgres://app:[secret]@db.internal:5432/shop
"clientSecret": "[secret-daa6]"
sha256-Kd8vN2xQwR7yT5uJ3mZ1cL9pB6hF4gS0aE8iO2tY7nM= integrity ok
worker-node-europe-west-12 used [secret-daa6] after 35 ms
sito: replaced 2 secrets
```

The commit and the checksum are still there. The client secret has the same name both times, so you can still see that the
worker used it. The last line goes to stderr and isn't part of the result.

In real life there's a program in front: `kubectl logs my-pod 2>&1 | sito`. [Masking](masking.md) has more of these.

## Scan a folder

`sito scan` changes nothing. It says where the secrets are and shows how they begin:

```console
$ sito scan
app.log:2: kT… (8 characters)
app.log:3: q8Zt… (32 characters)
2 secrets found
$ echo $?
1
```

The exit code is 1 if there's a secret and 0 if there's none, so it fits into scripts. Line 5 isn't on the list, because nothing in it
says what the string is. Masking is more careful and remembers what it has seen before.

## Stop one before it's committed

<!-- run: git init --quiet --initial-branch main -->

In a repository, make a hook for Git that looks at what you're about to commit:

```console
$ echo 'exec sito scan --staged' > .git/hooks/pre-commit
$ chmod +x .git/hooks/pre-commit
$ git add app.log && git commit --quiet --message 'Add a log'
app.log:2: kT… (8 characters)
app.log:3: q8Zt… (32 characters)
2 secrets found
```

Git doesn't make this commit.

## When it's wrong

- **It reports something harmless.** Put the comment `sito:allow` into the line. Then `sito scan` leaves the line alone.
- **It misses a secret.** Put `sito:secret` into the line. Then it's found, whatever it looks like.

If the same kind of thing comes up again and again, run `sito learn`. It [learns from these comments](learning.md), so that you don't need them any more.
If something always is a secret in your project, such as what stands behind `DOOR_CODE`, [write its name down](always.md).

## Where to go next

- [Put it between your agent and your secrets](agents.md), so that a model never gets to see them.
- [Check every pull request](github-action.md) on GitHub.
- See [what it finds and what it doesn't](what-it-finds.md) before you rely on it.
