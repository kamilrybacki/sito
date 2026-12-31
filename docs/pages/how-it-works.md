# How it works

Text goes through three steps. Two are ordinary code. The third is a neural network, small enough to be compiled into the program.

![Text goes to ordinary code that knows formats, is cut into strings, and the network decides about those that are left](../images/steps.svg)

## 1. What gives itself away

Many keys say what they are. `ghp_` begins a token for GitHub, `-----BEGIN PRIVATE KEY-----` begins what it says, and in
`postgres://app:kT9vLm2x@db` the password stands between the colon and the `@`. Ordinary code looks for these.
[What it finds](what-it-finds.md#known-formats) has the whole list.

A name in front can say it, too. What stands behind `DB_PASSWORD` is a password, if it's a value that somebody could use and not an example, a text or a
piece of code. [These are the names](always.md#names-that-sito-knows).

## 2. What's left

Everything else is cut into strings: letters, digits, `_`, `-`, `+` and `/` in a row, from 16 to 512 characters, among them at least one letter
and one digit. In an address, each step of the path is a string of its own.

Some of them are settled without a guess. [What is meant to be seen](what-it-finds.md#what-it-leaves-alone), such as a public key, stays. What stands behind `sha256:` or `commit` is a checksum. Words and numbers with a line between
them, such as `gift_card_3481935`, are an identifier, unless something in front calls them a secret. UUIDs, numbers such as
`6.366197723675814e+39`, coordinates of a drawing and names of emoji have shapes of their own. They all stay.

What remains is the hard part. Is `7Hq2LxT7vRb0WmZ3nYcK` a key, or the name of a file that a build tool has made up?

## 3. The network

A person would look at how random the string is and at what stands in front of it. Sito does the same. It describes the string in 16
numbers:

| Number | What it is |
|---|---|
| `length` | how many characters |
| `digits` | share of digits |
| `capitals` | share of capital letters |
| `hex` | whether there are only hexadecimal digits |
| `dashes` | share of `_` and `-` |
| `slashes` | share of `/` |
| `wordy` | share of neighbouring letters that are common in words |
| `turns` | how often digits, small and capital letters take turns |
| `variety` | how many different characters |
| `longest_word` | most letters of the same case in a row |
| `steps` | how often a character is followed by the same one or the next, as in `1234` |
| `written` | share of characters in parts that look like `Name` or `NAME` |
| `called_secret` | whether the text in front has a word such as `password`, `key` or `token` |
| `called_public` | whether it has a word such as `commit`, `hash` or `version`, or ends with `id` |
| `quoted` | whether a quote stands right in front |
| `assigned` | whether `=` or `:` stands right in front |

The text in front is at most 45 bytes long and ends at the beginning of the line.

The network turns these numbers into one between 0 and 1, which is how sure it is that the string is a secret. Masking takes
it out from 0.25, scanning reports it from 0.5. On the [website](https://kamilrybacki.github.io/sito/) you can look at the numbers of any
string.

It has one layer of 16 neurons and takes 1204 bytes. It's made with [Nemalite](https://github.com/kamilrybacki/nemalite), which turns
examples and rules into a function in Rust.

## Two rules that always hold

Examples only show what a network does with those examples. For two rules, Nemalite proves that no possible input breaks them:

- A name that says key or token, followed by a long random mix of letters and digits, is always taken out.
- A long name made of words is never touched, unless the text in front of it mentions a secret.

The exact limits, for example what counts as "long", are in [`src/guess.rs`](../../src/guess.rs). If somebody trains the network again and a
rule doesn't hold any more, the build fails. Weights that a repository [has learned](learning.md) have to keep them, too.

## Where the examples come from

From [CredData](https://github.com/Samsung/CredData), a collection of lines from real projects in which people have marked the
secrets. Sito keeps 7,035 examples in `.nemalite/labels/`. They consist of the 16 numbers and the answer, so there's no
string in the repository that somebody could take for a secret.

The training always gives the same weights, on every machine. `cargo nemalite check` repeats it and compares.

## Why not only rules?

The usual way is to look for a telling name and to measure how random the string is, as [other scanners](benchmark.md) do. [Compared](measurements.md) on projects that
sito hasn't seen, this finds about as many secrets with nearly three times the false alarms, or little more than half as many with fewer.

And why not a large language model? Because the text would have to go there first, and because this takes about
two microseconds per string.
