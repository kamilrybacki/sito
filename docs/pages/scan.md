# Files and commits

Scanning says where secrets are and changes nothing. If you want to take them out of a text, [mask](masking.md) them.

```sh
sito scan                      # everything in this folder
sito scan src logs/app.log     # only these
sito scan --staged             # the lines you're about to commit
sito scan --since main         # the lines that were committed after main
sito scan --skip tests/data    # leaves something out, can be repeated
sito scan --careful            # finds more, with more false alarms
```

Each line of the result has the file, the line, up to four characters from the beginning and the length. That's enough to find the secret and not
enough to use it. If the same secret stands somewhere else without a name, that place may be missing, so search for it before you call the
job done.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | there are no secrets |
| 1 | there's at least one |
| 2 | it couldn't look, for example because a file doesn't exist |

A script that only checks for 1 would take a typing mistake for a clean result, so check for 0.

## What it looks at

It reads all text files in a folder, also hidden ones and those in `.gitignore`. A `.env` that you never commit shows up. If that
bothers you, use `--staged`, or leave it out with `--skip .env`.

It leaves out:

- the folders `.git`, `.sito`, `node_modules`, `target`, `.venv` and `__pycache__`
- links, because they could lead in circles
- files larger than 5 MB in a folder. If you name the file yourself, its size doesn't matter
- files with a zero byte. Those are images, archives and programs, but also text in UTF-16

## Before every commit

A hook for Git can stop a secret before it's in the history. Put this into `.git/hooks/pre-commit` and make the file executable:

```sh title="pre-commit"
#!/bin/sh
exec sito scan --staged
```

Git doesn't copy hooks when somebody clones a repository. To share it, keep it in a folder such as `.githooks` and have everybody run
`git config core.hooksPath .githooks` once. Somebody may still skip it with `--no-verify`, so check on the
[server](github-action.md), too.

## Only what's new

`--staged` looks at added lines in the index. `--since` takes a commit, a branch or a tag and looks at what was added between it and
your last commit. Changes that aren't committed yet don't count.

<!-- run: git init --quiet --initial-branch main && echo 'old_key = "7Hq2LxT7vRb0WmZ3nYcK"' > config.py && git add config.py && git commit --quiet --message start && git switch --quiet --create feature -->

```console
$ echo 'new_key = "9fKq2LxT7vRb0WmZ3nYc"' >> config.py
$ git commit --all --quiet --message 'Add a key'
$ sito scan --since main
config.py:2: 9fKq… (20 characters)
1 secret found
$ sito scan
config.py:1: 7Hq2… (20 characters)
config.py:2: 9fKq… (20 characters)
2 secrets found
```

That way you can start with sito in a project that has old findings, and deal with those later. In a subfolder, both options only
look at that folder, so call them at the top of the repository.

## When it's wrong

Put `sito:allow` into the line, in a comment if there are comments:

```python title="colors.py"
PALETTE_KEY = "4d2e9fKq2LxT7vRb0WmZ"  # sito:allow, only a name
```

```console
$ sito scan colors.py
0 secrets found
```

For a private key, the comment belongs in the line with `BEGIN`. The rest of the line can say why, which helps whoever reads it next.
From these comments, sito can [learn](learning.md) what your project looks like.

If it misses something, put `sito:secret` into the line, or write down what is [always secret](always.md).

## In another CI

Everywhere else, download the program and call it yourself. This works in every Linux job that has `curl`, `tar` and `git`:

```sh
name=sito-x86_64-unknown-linux-musl.tar.gz
release=https://github.com/kamilrybacki/sito/releases/download/v1.4.0
curl -sSfLO "$release/$name"
curl -sSfL "$release/SHA256SUMS" | grep " $name\$" | sha256sum --check
tar -xzf "$name" ./sito
./sito scan --since origin/main
```

For `--since`, the commit has to be there. Many systems only fetch the last one, so turn that off.
