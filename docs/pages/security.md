# Security

What sito protects you from, what it doesn't, and what it does with your data.

## What leaves your machine

Nothing, with one exception that you have to turn on yourself. Sito has no network code. If you set `SITO_JUDGE_URL`,
[`sito learn`](judge.md) starts `curl` and sends lines to that address, with random characters in place of the strings that it asks about.

It collects no statistics and doesn't look for updates. The action downloads the program from the release on GitHub, and that's all.

The sieve on the start page of the [website](https://kamilrybacki.github.io/sito/) runs in your browser. The page tells the browser not
to connect to any other address.

## What it writes down

- `sito scan` prints the first four characters of a secret and its length.
- The pipe and the hook replace a secret with a name made of 16 bits, such as `[secret-f91c]`.
- `.sito/labels.csv` describes strings in numbers, with three digits after the point.
- Error messages name a file or a line, never its content.

For a random key, none of this helps anybody. **A weak password is different.** Somebody who has a list of common passwords can
calculate the names of all of them and see which ones fit. If a weak password was in a log that you passed on, change it.

## What it doesn't protect you from

Sito prevents accidents. It's no lock:

- It misses about one in eight random keys and [most short passwords](what-it-finds.md#what-gets-through).
- Somebody who wants to get a secret past it can encode it.
- An [agent](agents.md#its-no-lock) can use a secret without printing it.
- A secret that was pushed stays in the history. Replace it where it comes from.

## Weights from somebody else

The network does what its weights say, and nobody can see from the outside what that is. Somebody could make weights that never find
anything, put them into a repository as `.sito/weights.bin`, and wait for you to clone it. So:

- The pipe and the hook only use weights that you name in `SITO_WEIGHTS`.
- `sito scan` does use `.sito/weights.bin` in the current folder. You run it to check that folder, and its owner can also write
  `sito:allow`. To use only the weights in the program, set `SITO_WEIGHTS` to an empty value: `SITO_WEIGHTS= sito scan`.
- Every time weights are read from a file, they have to pass all of sito's own cases, keep
  [both rules](how-it-works.md#two-rules-that-always-hold) and find 2,400 typical keys about as well as the weights in the program. A
  network that finds nothing, or that is blind for one common shape, doesn't get through.

## Pull requests from strangers

Whoever opens a pull request can change any file in it. The action takes that into account:

- It uses the weights of the branch that the pull request goes to, not those that it brings.
- `sito:allow` does count in a pull request. It's in plain sight, so look for it in a review.
- The action that learns refuses to run for pull requests.
- Settings reach the scripts as variables and never as a part of a script, so no value can become a command.
- File names are escaped before they're printed, so a name can't give commands to GitHub.

The action works with `permissions: contents: read` and needs no secret, so `pull_request` is the right event. Don't use
`pull_request_target` for it.

## The program itself

The code has no `unsafe`. The programs in a release are compiled on GitHub from the commit with that tag, and `SHA256SUMS` has their
checksums. That protects you from a damaged download. It doesn't protect you from somebody who can change the release, so if that
matters to you, [compile it yourself](quickstart.md#install) or [pin a commit](github-action.md#which-version-you-get).

## Reporting a hole

If you find a way to make sito leak something that it shouldn't, please don't put a real secret into the report. A made-up one of the
same shape is enough. Open an [issue](https://github.com/kamilrybacki/sito/issues), and if it can hurt people before it's fixed, ask in
it for a private way to send the details.
