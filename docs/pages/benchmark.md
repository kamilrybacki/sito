# Compared with others

Sito and eight other scanners on public data that anybody can download. Sito is in it twice, because it does two things. When it *scans*, it
says where secrets are, as the others do. When it *masks*, it takes them out of a text, and is more careful. In short:

- **For random keys and tokens, it finds the most by far:** 85% in real projects when it scans, and 89% when it masks. The next best finds 52%, with twelve
  times as many false alarms.
- **For short passwords and words, too, since version 1.4.** Sito finds 79% of them, detect-secrets 59%. Before it knew [what passwords are
  called](#with-and-without-names), it was 11%.
- **It raises more alarms than the strictest ones.** Gitleaks finds a little more than half as many random keys, but with 50 false alarms where
  sito has 305. In ordinary code, too, sito is louder than most.
- **In logs and in what an agent sees, it rarely gets in the way.** Most of the others never do.

![Masking finds 89.2 percent of random secrets with 445 false alarms, detect-secrets 51.6 percent with 3,612](../images/scanners.svg)

## Real projects

[CredData](https://github.com/Samsung/CredData) has files from real projects in which people have marked the secrets. These are the 98 projects that
sito's network hasn't learned from. The number behind each kind says how many there are:

| Scanner | random strings (1,013) | private keys (127) | short ones and words (1,116) | UUIDs (739) | false alarms |
|---|---|---|---|---|---|
| sito, scanning | 84.5% | 93.7% | 79.0% | 1.4% | 305 |
| sito, masking | 89.2% | 96.9% | 79.0% | 1.6% | 445 |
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
- **Sito has an advantage here.** Its network has learned from the other projects of this collection, and its rules for names were tried out on them. Nobody
  else's were. With the [planted secrets](#planted-secrets), it has none.
- Before CredData was published, its secrets were replaced by random ones. That's hard on scanners that look for exact formats or check
  sums, above all trufflehog and kingfisher. Don't read their numbers here as a verdict.

### Together

193 of the 1,013 random strings are found by `sito scan` alone, by none of the other eight. The other way round, there's less to gain than
before version 1.4: sito finds 82.3% of all secrets here, and a second scanner adds three points at most.

| Scanner | alone, of 2,256 secrets without UUIDs | together with `sito scan` |
|---|---|---|
| betterleaks | 46.0% | 84.5% |
| detect-secrets | 55.9% | 85.2% |
| gitleaks | 26.5% | 83.8% |
| kingfisher | 7.9% | 82.6% |
| noseyparker | 35.3% | 83.2% |
| ripsecrets | 25.5% | 83.6% |
| secretlint | 6.3% | 82.4% |
| trufflehog | 2.1% | 82.5% |

### With and without names

Sito knows [what passwords and keys are usually called](always.md#names-that-sito-knows). This is what that's worth. The first row is with `SITO_BUILT_IN_SECRET_NAMES=off`. The
last two columns are from the parts below, [planted secrets](#planted-secrets) and [ordinary code](#ordinary-code):

| | random strings (1,013) | short ones and words (1,116) | false alarms | planted secrets (96) | alarms in ordinary code |
|---|---|---|---|---|---|
| sito, scanning without names | 81.3% | 11.1% | 199 | 27 | 9,731 |
| with names, as it does by default | 84.5% | 79.0% | 305 | 36 | 10,259 |

**Where the names come from.** The rules of other scanners, studies about passwords in code and the translations of large projects gave the candidates. Each of
them was tried on the 239 projects of CredData that don't count here, and on 1.7 GB of code from 25 projects, 298 PyPI packages and 250 npm packages that
aren't in this comparison either. A name only stayed if it found secrets there without too much else. `token`, `key`, `auth`, `credentials`,
`private key`, `cookie`, `salt` and `pin` didn't.

**What stands behind a name matters more than the name.** In those 239 projects, four names alone found 1,512 more secrets and raised 678 more false alarms. With more
names, and rules for what people write in place of a password, it was 2,137 more secrets and 154 more false alarms.

People can also point out what was missed. For this test, one line with a missed secret went to
`sito learn --secret` in every project. Which one it was, was drawn ten times, and only the name that sito wrote down counted, not what
the network learned:

| One line in each of 66 projects | that line itself | the other 1,055 missed secrets | more false alarms per project |
|---|---|---|---|
| found after that | 61% | 7% | 2.4 |

The other 39% have no name, one that says nothing, or a value that a scan takes for an example, for code or for a text. Of the other secrets in the same project,
few have the same name. In version 1.3 it was a fifth of them, but most of those are found without a hint now.

- **These tests have changed sito.** In version 1.3, a single name, `value`, raised most of the new false alarms. Since then, `sito learn` doesn't write down names that can
  stand in front of anything. Version 1.4 got a rule for types such as `WRONG_PASSWORD: WIN32_ERROR` after the first run. That came from other Rust packages, and
  changed two false alarms and one find here.
- **So have the author's own repositories.** Version 1.6 leaves alone what is [meant to be seen](what-it-finds.md#what-it-leaves-alone), such as
  values that SOPS has encrypted, public keys of SSH and checksums behind the name of a file. Files with infrastructure of the author had raised these alarms. The rules were
  tried on the 239 other projects, and after that, this comparison ran once. It found the same secrets here as before, with 301 false alarms instead of 447.
- **Passwords in commands change little here.** Version 1.7 knows [where 151 programs expect them](what-it-finds.md#commands). The list comes from the documentation of
  the programs. In the 239 projects, that found 13 more secrets and raised 20 more alarms, nearly all of them passwords, too. In these 98, it's none of those that people have marked, and four more alarms. All four are
  passwords in a command that nobody has marked. The [lists of the others](#what-others-test-themselves-with) have more commands, and there it's 14 more.
- **One decision was made with these projects.** A newly trained network was quieter on the other data, but found less here. So the one from version 1.3 stayed. The
  names, the rules for values and the beginnings of keys were settled before.
- **Real passwords may be harder.** Those in CredData were replaced by random letters. Sito leaves out what looks like an example, so a real `admin123` is
  missed.

## What others test themselves with

Four of the scanners have lists in their tests of what they have to find and what they must not. Each of them says what its authors think
matters. This is how much every scanner finds in the lists of the others:

| Scanner | of gitleaks (90) | of noseyparker (429) | of kingfisher (261) | of trufflehog (228) | all of others | harmless texts of others |
|---|---|---|---|---|---|---|
| sito, scanning | 81.1% | 59.0% | 76.6% | 89.9% | 72.5% | 31.2% |
| sito, masking | 82.2% | 61.1% | 78.2% | 89.9% | 73.9% | 36.2% |
| betterleaks | 80.0% | 61.1% | 64.8% | 82.9% | 68.7% | 18.8% |
| detect-secrets | 34.4% | 44.5% | 50.2% | 76.8% | 52.4% | 25.5% |
| gitleaks | own: 94.4% | 45.7% | 59.8% | 81.1% | 58.5% | 24.2% |
| kingfisher | 75.6% | 35.2% | own: 82.8% | 11.4% | 32.8% | 1.0% |
| noseyparker | 28.9% | own: 84.6% | 45.2% | 38.2% | 39.9% | 19.3% |
| ripsecrets | 26.7% | 27.3% | 51.0% | 48.2% | 38.1% | 15.4% |
| secretlint | 24.4% | 15.6% | 0.0% | 2.2% | 9.3% | 3.4% |
| trufflehog | 38.9% | 26.1% | 10.0% | own: 92.1% | 22.2% | 5.8% |

**These lists are no longer neutral for sito.** Since version 1.4, it knows 213 beginnings of keys, and many of them come from the rules of the same scanners.
With 56 of its own, version 1.3 found 64.3% when it scanned and 67.3% when it masked, about as much as the best of the others. That number says more about how
it does with keys that it doesn't know.

It also reports more of the *harmless* texts. Part of that is a matter of definition. Many of them are random strings that only aren't a key of one
service, for example because a check sum is wrong. Betterleaks comes from gitleaks, and kingfisher has rules of betterleaks, so these lists
aren't quite foreign to them.

## Planted secrets

[leaky-repo](https://github.com/Plazmaz/leaky-repo) has configuration files with made-up secrets, many of them short passwords:

| Scanner | lines with a risk (96) | files |
|---|---|---|
| sito, scanning | 36 | 24 |
| sito, masking | 40 | 25 |
| betterleaks | 40 | 23 |
| detect-secrets | 37 | 23 |
| gitleaks | 21 | 13 |
| kingfisher | 4 | 4 |
| noseyparker | 28 | 19 |
| ripsecrets | 4 | 4 |
| secretlint | 5 | 5 |
| trufflehog | 10 | 8 |

When it masks, sito finds as much as the best of the others. When it scans, betterleaks finds a little more. Nothing in sito was made with these files. Version 1.3
found 27 of the lines when it scanned.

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
| sito, scanning | 22 | 91 | 10 | 307 | 40 |
| sito, masking | 23 | 101 | 14 | 437 | 40 |
| betterleaks | 22 | 70 | 5 | 125 | 118 |
| detect-secrets | 24 | 104 | 20 | 932 | 0.3 |
| gitleaks | 16 | 49 | 6 | 52 | 19 |
| kingfisher | 12 | 38 | 1 | 13 | 162 |
| noseyparker | 18 | 53 | 1 | 65 | 201 |
| ripsecrets | 17 | 55 | 9 | 50 | 4.1 |
| secretlint | 12 | 36 | 3 | 16 | 5.3 |
| trufflehog | 17 | 50 | 5 | 27 | 20 |

Here, sito is among the loudest. It reports something in as many projects as betterleaks and in more of the packages. For
each million lines, it has more than twice as many alarms. A few packages with tests for cryptography, such as grpcio and pynacl, make up most
of them. In a repository that has many such files, leave them out with `--skip`, or look only at [what's new](scan.md#only-whats-new).
About one in nineteen of the alarms comes from the [names](#with-and-without-names).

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
