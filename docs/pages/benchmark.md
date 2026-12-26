# Compared with others

Sito and eight other scanners on public data that anybody can download. Sito is in it twice, because it does two things. When it *scans*, it
says where secrets are, as the others do. When it *masks*, it takes them out of a text, and is more careful. In short:

- **For random keys and tokens, it finds the most by far:** 81% in real projects when it scans, and 88% when it masks. The next best finds 52%, with eleven
  times as many false alarms.
- **For short passwords and words, others are better at first.** Sito finds 11% of them, detect-secrets 59%. With [four names in a file](#with-four-names), sito finds
  70%.
- **It raises more alarms than the strictest ones.** Gitleaks finds a little more than half as many random keys, but with 50 false alarms where
  sito has 332. In ordinary code, too, sito is louder than most.
- **Two find more than one.** Next to betterleaks, sito raises what is found from 46% to 68%.
- **In logs and in what an agent sees, it rarely gets in the way.** Most of the others never do.

![Masking finds 87.6 percent of random secrets with 478 false alarms, detect-secrets 51.6 percent with 3,612](../images/scanners.svg)

## Real projects

[CredData](https://github.com/Samsung/CredData) has files from real projects in which people have marked the secrets. These are the 98 projects that
sito's network hasn't learned from. The number behind each kind says how many there are:

| Scanner | random strings (1,013) | private keys (127) | short ones and words (1,116) | UUIDs (739) | false alarms |
|---|---|---|---|---|---|
| sito, scanning | 81.3% | 93.7% | 11.1% | 1.1% | 332 |
| sito, masking | 87.6% | 96.9% | 11.3% | 1.4% | 478 |
| betterleaks | 43.5% | 93.7% | 42.7% | 2.3% | 282 |
| detect-secrets | 51.6% | 64.6% | 58.7% | 4.1% | 3,612 |
| gitleaks | 45.6% | 93.7% | 1.4% | 1.9% | 50 |
| kingfisher | 5.5% | 61.4% | 3.9% | 0.4% | 34 |
| noseyparker | 20.9% | 90.6% | 42.0% | 0.0% | 289 |
| ripsecrets | 39.9% | 96.1% | 4.4% | 0.1% | 62 |
| secretlint | 0.5% | 75.6% | 3.8% | 0.0% | 22 |
| trufflehog | 1.0% | 11.8% | 2.0% | 0.1% | 101 |

- *Random strings* have at least 16 characters, among them a letter and a digit. This is what sito is made for.
- *Short ones and words* are mostly passwords such as `admin123`.
- CredData counts many UUIDs as secrets. Hardly any scanner agrees.
- A false alarm is a line that people have marked as harmless, or not at all.
- **Sito has an advantage here.** Its network has learned from the other projects of this collection, and nobody else's has. In the next two
  parts, it has none.
- Before CredData was published, its secrets were replaced by random ones. That's hard on scanners that look for exact formats or check
  sums, above all trufflehog and kingfisher. Don't read their numbers here as a verdict.

### Together

They miss different things. 193 of the 1,013 random strings are found by `sito scan` alone, by none of the other eight. The others
find passwords that sito overlooks. So it's worth running two of them:

| Scanner | alone, of 2,256 secrets without UUIDs | together with `sito scan` |
|---|---|---|
| betterleaks | 46.0% | 68.4% |
| detect-secrets | 55.9% | 76.4% |
| gitleaks | 26.5% | 49.7% |
| kingfisher | 7.9% | 47.7% |
| noseyparker | 35.3% | 68.0% |
| ripsecrets | 25.5% | 49.6% |
| secretlint | 6.3% | 47.3% |
| trufflehog | 2.1% | 47.6% |

### With four names

Sito can be told what is [always secret](always.md). This is what changes with the names `password`, `passwd`, `pwd` and `passphrase` in `.sito/always.txt`.
The last two columns are from the parts below, [planted secrets](#planted-secrets) and [ordinary code](#ordinary-code):

| | random strings (1,013) | short ones and words (1,116) | false alarms | planted secrets (96) | alarms in ordinary code |
|---|---|---|---|---|---|
| sito, scanning | 81.3% | 11.1% | 332 | 27 | 10,157 |
| with the four names | 83.0% | 69.8% | 587 | 44 | 11,671 |

That's more short passwords than any of the others finds, and more planted secrets. It isn't in the tables for all scanners, because there everybody has
default settings. Others may also do better with settings of your own.

People will also use it another way: they see something that was missed and point it out. For this test, one line with a missed secret went to
`sito learn --secret` in every project. Which one it was, was drawn ten times, and only the name that sito wrote down counted, not what
the network learned:

| One line in each of 85 projects | that line itself | the other 1,827 missed secrets | more false alarms per project |
|---|---|---|---|
| found after that | 78% | 20% | 2.3 |

The other 22% have no name, one that says nothing, or a value that a scan takes for code or for a text.

- **This test has changed sito.** In the first run, there were 788 new false alarms, and 492 of them came from a single name, `value`. Since then,
  `sito learn` doesn't write down names that can stand in front of anything. The rules for what is a name and what is a value were made with the projects
  of CredData that aren't counted here.
- **Real passwords may be harder.** Those in CredData were replaced by random letters. A scan leaves out values with the word `password` in them, and
  texts with spaces, because they are mostly something that a program says to people.

## What others test themselves with

Four of the scanners have lists in their tests of what they have to find and what they must not. Each of them says what its authors think
matters. This is how much every scanner finds in the lists of the others:

| Scanner | of gitleaks (90) | of noseyparker (429) | of kingfisher (261) | of trufflehog (228) | all of others | harmless texts of others |
|---|---|---|---|---|---|---|
| sito, scanning | 52.2% | 52.4% | 68.6% | 86.4% | 64.3% | 27.0% |
| sito, masking | 60.0% | 56.6% | 70.5% | 86.4% | 67.3% | 32.2% |
| betterleaks | 80.0% | 61.1% | 64.8% | 82.9% | 68.7% | 18.8% |
| detect-secrets | 34.4% | 44.5% | 50.2% | 76.8% | 52.4% | 25.5% |
| gitleaks | own: 94.4% | 45.7% | 59.8% | 81.1% | 58.5% | 24.2% |
| kingfisher | 75.6% | 35.2% | own: 82.8% | 11.4% | 32.8% | 1.0% |
| noseyparker | 28.9% | own: 84.6% | 45.2% | 38.2% | 39.9% | 19.3% |
| ripsecrets | 26.7% | 27.3% | 51.0% | 48.2% | 38.1% | 15.4% |
| secretlint | 24.4% | 15.6% | 0.0% | 2.2% | 9.3% | 3.4% |
| trufflehog | 38.9% | 26.1% | 10.0% | own: 92.1% | 22.2% | 5.8% |

Sito has 56 known beginnings of keys, others have rules for hundreds of services. Still, it finds about as much here as the best,
because it doesn't have to know a service to recognize a key.

It also reports more of the *harmless* texts. Part of that is a matter of definition. Many of them are random strings that only aren't a key of one
service, for example because a check sum is wrong. Betterleaks comes from gitleaks, and kingfisher has rules of betterleaks, so these lists
aren't quite foreign to them.

## Planted secrets

[leaky-repo](https://github.com/Plazmaz/leaky-repo) has configuration files with made-up secrets, many of them short passwords:

| Scanner | lines with a risk (96) | files |
|---|---|---|
| sito, scanning | 27 | 17 |
| sito, masking | 31 | 18 |
| betterleaks | 40 | 23 |
| detect-secrets | 37 | 23 |
| gitleaks | 21 | 13 |
| kingfisher | 4 | 4 |
| noseyparker | 28 | 19 |
| ripsecrets | 4 | 4 |
| secretlint | 5 | 5 |
| trufflehog | 10 | 8 |

This is where sito's limit shows. If you have many files like these, [tell it what passwords are called](#with-four-names), or let one of the others
[run next to it](#together).

## Logs, and what an agent sees

Here is hardly a secret, so whatever is reported is in the way. The number behind each kind says how many lines there are. The logs are from
[Loghub](https://github.com/logpai/loghub), the answers of tools from [SWE-agent](https://github.com/SWE-agent/SWE-agent),
[tau2-bench](https://github.com/sierra-research/tau2-bench) and [tau-bench](https://github.com/sierra-research/tau-bench):

| Scanner | logs of 16 systems (31,987) | a terminal (5,929) | a telecom company (18,297) | a shop and flights (14,285) |
|---|---|---|---|---|
| sito, scanning | 6 | 3 | 0 | 12 |
| sito, masking | 25 | 6 | 0 | 196 |
| betterleaks | 0 | 0 | 0 | 0 |
| detect-secrets | 1 | 3 | 0 | 0 |
| gitleaks | 0 | 0 | 0 | 0 |
| kingfisher | 0 | 0 | 0 | 0 |
| noseyparker | 0 | 0 | 0 | 0 |
| ripsecrets | 0 | 0 | 0 | 0 |
| secretlint | 0 | 0 | 0 | 0 |
| trufflehog | 0 | 0 | 0 | 0 |

The other scanners aren't made to take secrets out of a stream. They can afford to be silent.

**This test has changed sito.** In the first run, masking took 1,353 strings out of the answers from the shop. Nearly all of them were
identifiers such as `gift_card_3481935`, which an agent needs. Version 1.2 has a rule for them. The answers of the telecom company and of the
terminal were added after that, to see whether it's also right elsewhere. On CredData the rule changed nothing.

## Ordinary code

Well-known projects in many languages, and the most downloaded packages of PyPI and npm. Nobody has marked anything here. What is
reported are mostly made-up keys in tests, so fewer isn't always better:

| Scanner | with an alarm, of 25 projects | with an alarm, of 200 PyPI packages | with an alarm, of 200 npm packages | alarms per million lines | MB per second |
|---|---|---|---|---|---|
| sito, scanning | 21 | 87 | 9 | 304 | 50 |
| sito, masking | 22 | 100 | 13 | 438 | 50 |
| betterleaks | 22 | 70 | 5 | 125 | 118 |
| detect-secrets | 24 | 104 | 20 | 932 | 0.3 |
| gitleaks | 16 | 49 | 6 | 52 | 19 |
| kingfisher | 12 | 38 | 1 | 13 | 162 |
| noseyparker | 18 | 53 | 1 | 65 | 201 |
| ripsecrets | 17 | 55 | 9 | 50 | 4.1 |
| secretlint | 12 | 36 | 3 | 16 | 5.3 |
| trufflehog | 17 | 50 | 5 | 27 | 20 |

Here, sito is among the loudest. It reports something in about as many projects as betterleaks and in more of the packages. For
each million lines, it has more than twice as many alarms. A few packages with tests for cryptography, such as grpcio and pynacl, make up most
of them. In a repository that has many such files, leave them out with `--skip`, or look only at [what's new](scan.md#only-whats-new).

Detect-secrets has no result for two of the packages: at aiohttp it stops with an error, and at pytest it was still busy after seven minutes.

## The rules

They were written down before the first run:

- Every scanner has its default settings. None may ask a server whether a key works. For trufflehog and kingfisher, that switches
  off what they are best at.
- What counts is the line. All of them say in which line something is, but not all say where in the line.
- Lines that people marked as "hard to say" count neither way.

Three things changed after that. The answers of the telecom company and of the terminal came later, as described above. The table for ordinary
code only counted alarms at first, until four packages turned out to make up most of them. And the list of secretlint was left out, because it
has only seven entries that are written out.

The versions are betterleaks 2.0.3, detect-secrets 1.5.0, gitleaks 8.30.1, kingfisher 2.25.0, noseyparker 0.24.0, ripsecrets 0.1.11, secretlint
13.1.0 with the recommended rules, and trufflehog 3.101.0. The data is from December 2026, and
[`bench/sources.json`](../../bench/sources.json) says exactly which.

**The author of a test is never neutral**, so repeat it. Everything is in [`bench/`](../../bench), and
[`bench/results.json`](../../bench/results.json) has the raw numbers:

```sh
python3 bench/fetch.py /tmp/bench/data
TOOLS=/tmp/bench/tools python3 bench/bench.py /tmp/bench/data /path/to/CredData
python3 bench/tables.py
```

[Measurements](measurements.md#repeat-it) says how to get CredData. `bench/README.md` says where the other scanners have to be. It takes about two
hours, most of it for detect-secrets.
