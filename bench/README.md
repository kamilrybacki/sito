# Comparison with other scanners

What it's about and what came out is in [docs/pages/benchmark.md](../docs/pages/benchmark.md).

| File | What it does |
|---|---|
| `fetch.py`, `sources.json` | downloads public data in fixed versions. It only unpacks, nothing is run |
| `examples.py` | takes the examples out of the tests of other scanners |
| `scanners.py` | runs the scanners and reads what they say. `python3 bench/scanners.py <folder>` tries all of them on one folder |
| `bench.py` | the comparison. Writes `results.json` |
| `tables.py` | the tables for the documentation |

It needs Python 3.12 with `pyyaml`, Git, and the other scanners in one folder, which `TOOLS` names:

```text
tools/betterleaks/betterleaks        the program from the release
tools/gitleaks/gitleaks              the same
tools/kingfisher/kingfisher          the same
tools/noseyparker/bin/noseyparker    the same
tools/trufflehog/trufflehog          the same
tools/ds/                            python3 -m venv ds && ds/bin/pip install detect-secrets==1.5.0
tools/rs/                            cargo install --root rs ripsecrets@0.1.11
tools/sl/                            npm i secretlint@13.1.0 @secretlint/secretlint-rule-preset-recommend@13.1.0
```

What the others have found is kept next to the data in `work/kept/`, so that only sito runs again after a change. It says where the
strings are and not what they are. Please don't add anything to this folder that has a string from the data in it: some of
the packages may contain real keys of somebody.
