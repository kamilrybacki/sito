# Masking

Masking takes every secret out of a text and puts a name in its place, so that nobody gets to see it. Everything else stays as it is. Put
`| sito` behind a program:

```sh
kubectl logs my-pod 2>&1 | sito
docker compose logs --follow 2>&1 | sito
journalctl --unit nginx --since today | sito
terraform plan -no-color 2>&1 | sito | tee plan.txt
```

Use it before you paste something into a chat or a ticket, when you attach a log to a bug report, or in front of a program that
sends text to a model. In Claude Code, it [happens by itself](agents.md).

If you only want to know where secrets are, [scan](scan.md) for them. That changes nothing.

## Don't forget stderr

A `|` only takes what a program writes to stdout. Error messages go past it, and they like to quote addresses with passwords.
`2>&1` in front of it sends both through:

```console
$ sh -c 'echo "cannot reach redis://:hunter2@cache" >&2' 2>&1 | sito
cannot reach redis://:[secret]@cache
sito: replaced 1 secret
```

## Names

A secret becomes a name such as `[secret-d7e2]`. The four characters are calculated from the secret, so the same secret has the same
name in every text and on every machine. You can follow a key through several logs without seeing it.

Different secrets usually have different names. There are 65,536 of them, so once in a while two share one. Everything that is shorter than 16
characters is only called `[secret]`. A PIN or a short password could be found out from the four characters, just by trying.

Once sito has recognized a secret, it also takes it out of later lines where nothing says what it is:

```text title="login.log"
retrying with 3f786850e387550fdab836ed7e6dc881
api_key=3f786850e387550fdab836ed7e6dc881
retrying with 3f786850e387550fdab836ed7e6dc881
```

```console
$ sito < login.log
retrying with 3f786850e387550fdab836ed7e6dc881
api_key=[secret-d7e2]
retrying with [secret-d7e2]
sito: replaced 1 secret
```

The first line shows the limit of this. On its own, the string could be a hash, and the line is gone before the second one arrives.

## Live logs

Each line comes out as soon as it's complete, so `--follow` and `tail -f` work. There are two exceptions:

- A line without an end, such as a progress bar, waits until the end comes.
- When a private key begins, sito waits for its last line, or for 200 lines at most. A key has to be seen as a whole.

## Exit codes

`sito` returns 0, also if it has replaced something. The exit code of the program in front of it gets lost, as with every pipe. In
Bash and Zsh, `pipefail` keeps it:

```console
$ set -o pipefail; sh -c 'echo starting; exit 4' | sito; echo "exit code $?"
starting
exit code 4
```

## What it doesn't do

- It's made for text. Bytes that aren't UTF-8 are replaced by `�`, so don't send an archive or an image through it.
- `sito:allow` has no effect here. It's a comment for [`sito scan`](scan.md). `sito:secret` does count, and so does what is
  [always secret](always.md) in the current folder. A name that raises false alarms can only be switched off
  [together with all others](always.md#names-that-sito-knows).
- It doesn't use the weights that a repository has [learned](learning.md) unless you name the file in `SITO_LEARNED_WEIGHTS_FILE`.
  [Security](security.md#weights-from-somebody-else) says why.

Masking is more careful than scanning, because here a leak is worse than a word too many. [Measurements](measurements.md) has the numbers
for both.
