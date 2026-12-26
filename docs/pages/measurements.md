# Measurements

All numbers here were measured, most of them on projects that sito hadn't seen before. You can [repeat them](#repeat-it).
[Compared with others](benchmark.md) has the results next to those of eight other scanners.

## On real projects

[CredData](https://github.com/Samsung/CredData) has lines from 337 real projects in which people have marked the secrets. Before it was
published, the real ones were replaced by random strings of the same kind. The network learned from most of the projects. These are 97
others, with 1,059 secrets and 8,931 other strings:

| | Secrets found | False alarms |
|---|---|---|
| Telling name and entropy above 3 | 83.8% | 417 |
| Telling name and entropy above 4 | 46.8% | 95 |
| [detect-secrets](https://github.com/Yelp/detect-secrets) 1.5.0 | 53.6% | 2,274 |
| Sito without the network and without names | 20.6% | 5 |
| sito, scanning | 84.1% | 125 |
| sito, masking | 90.3% | 198 |

![Masking finds 90.3 percent with 198 false alarms, detect-secrets 53.6 percent with 2,274](../images/measurements.svg)

The first two rows are the usual rule: a name like `password` or `token`, followed by a string that is random enough. The fourth is what
sito finds by [known formats](what-it-finds.md#known-formats) alone. The last two are formats and network together, still without the
[names that sito knows](always.md#names-that-sito-knows). What these add is in [Compared with others](benchmark.md#with-and-without-names). Most secrets have none. Masking is more careful than
scanning, because a leak is worse than a word too many.

### How to read this

- A string counts if it has at least 16 characters, among them a letter and a digit. detect-secrets also looks for shorter
  passwords. They aren't part of this.
- Some false alarms are keys that nobody has marked.
- The secrets in CredData are random. Real passwords may be harder, because people like words.
- The network wasn't trained on these 97 projects, but they are part of the same collection. A project that looks very different
  may do worse.

## On code without secrets

In 391 MB of source code from 491 Rust packages, `sito scan` complains about 410 strings. That's about one per megabyte. 8 of them only because of a
[name for secrets](always.md#names-that-sito-knows).

## Speed

`sito scan` reads at least 20 MB per second on one core. A call of the [hook](agents.md) takes about 2 milliseconds, most of it for starting
the program.

## What learning costs

[Learning](learning.md) is supposed to change nothing but what the lessons are about. To see whether that's so, sito learned from random
false alarms in the source code of 430 Rust packages, eight times for each number of lessons. This is how the number of false alarms
changed in all packages that no lesson came from. ×0.90 means a tenth fewer:

| Lessons | learned | scanning, in the middle | at worst | masking, in the middle | at worst |
|---|---|---|---|---|---|
| 1 | 100% | ×1.02 | ×1.11 | ×0.96 | ×1.07 |
| 3 | 100% | ×1.11 | ×1.22 | ×0.97 | ×1.02 |
| 9 | 97% | ×0.87 | ×1.18 | ×0.86 | ×1.34 |
| 25 | 99% | ×0.80 | ×1.11 | ×0.62 | ×0.84 |

So a few lessons help with the strings that they are about and change little elsewhere. Many of them also help there. In version 1.1.1, the same test gave up
to twelve times as many false alarms.

Masking only changes if you [name the weights](learning.md#keep-the-result).

## Repeat it

```sh
git clone https://github.com/kamilrybacki/sito && cd sito
git clone https://github.com/Samsung/CredData
(cd CredData && pip install -r requirements.txt && python download_data.py --jobs 4)
./teach.sh CredData
```

The download takes a while, the training a minute. `teach.sh` trains the network again from its labels and prints the rows of sito and those of the
usual rule. For learning, give it a folder with packages of source code, for example the one where Cargo keeps them:

```sh
cargo run --release --features tune --bin teach -- lessons ~/.cargo/registry/src/index.crates.io-*
```
