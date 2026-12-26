#!/usr/bin/env python3
"""Turns results.json into the tables of docs/pages/benchmark.md.

    python3 bench/tables.py            prints them
    python3 bench/tables.py --check    fails if the page says something else
"""

import json
import sys
from pathlib import Path

HERE = Path(__file__).parent
PAGE = HERE.parent / "docs/pages/benchmark.md"
NAMES = {"sito scan": "sito, scanning", "sito, careful": "sito, masking"}


def share(part, whole):
    return f"{part / whole:.1%}" if whole else ""


def rows(results, part):
    """The scanners of a part of the results, sito first and the others by name."""
    scanners = results[part]["scanners"]
    order = sorted(scanners, key=lambda name: (not name.startswith("sito"), name))
    if order[1:2] == ["sito, careful"] or order[0] == "sito scan":
        order[:2] = ["sito scan", "sito, careful"]
    return [(NAMES.get(name, name), scanners[name]) for name in order]


def creddata(results):
    all_secrets = results["creddata"]["secrets"]
    kinds = ["random", "private key", "short or words", "UUID"]
    heads = ["random strings", "private keys", "short ones and words", "UUIDs"]
    yield "| Scanner | " + " | ".join(f"{head} ({all_secrets[kind]:,})" for head, kind in zip(heads, kinds)) + " | false alarms |"
    for name, result in rows(results, "creddata"):
        found = " | ".join(share(result["found"].get(kind, 0), all_secrets[kind]) for kind in kinds)
        yield f"| {name} | {found} | {result['alarms']:,} |"


def together(results):
    part = results["creddata"]
    secrets = sum(number for kind, number in part["secrets"].items() if kind != "UUID")
    yield f"| Scanner | alone, of {secrets:,} secrets without UUIDs | together with `sito scan` |"
    for name, result in rows(results, "creddata"):
        if name in part["together"]:
            alone = sum(number for kind, number in result["found"].items() if kind != "UUID")
            yield f"| {name} | {share(alone, secrets)} | {share(part['together'][name], secrets)} |"


def tests(results):
    examples = results["tests"]["examples"]
    yield "| Scanner | " + " | ".join(f"of {source} ({yes})" for source, (yes, _) in examples.items()) + " | all of others | harmless texts of others |"
    for name, result in rows(results, "tests"):
        cells = [("own: " if source == name else "") + share(result[source][0], yes) for source, (yes, _) in examples.items()]
        others = [source for source in examples if source != name]
        yes = share(sum(result[source][0] for source in others), sum(examples[source][0] for source in others))
        no = share(sum(result[source][1] for source in others), sum(examples[source][1] for source in others))
        yield f"| {name} | {' | '.join(cells)} | {yes} | {no} |"


def names(results):
    """The names that sito knows, and what one line is worth that somebody points out."""
    part, risk = results["names"], results["leaky"]["lines"]
    secrets = part["secrets"]
    yield f"| | random strings ({secrets['random']:,}) | short ones and words ({secrets['short or words']:,}) | false alarms | planted secrets ({risk}) | alarms in ordinary code |"
    for row, name in [("without", "sito, scanning without names"), ("with", "with names, as it does by default")]:
        one = part[row]
        found = " | ".join(share(one["found"][kind], secrets[kind]) for kind in ("random", "short or words"))
        yield f"| {name} | {found} | {one['alarms']:,} | {one['leaky']} | {one['code']:,} |"
    told = part["told"]
    yield f"| One line in each of {told['projects']} projects | that line itself | the other {told['others']:,.0f} missed secrets | more false alarms per project |"
    yield f"| found after that | {told['itself'] / told['projects']:.0%} | {told['found'] / told['others']:.0%} | {told['alarms'] / told['projects']:.1f} |"


def leaky(results):
    part = results["leaky"]
    yield f"| Scanner | lines with a risk ({part['lines']}) | files |"
    for name, result in rows(results, "leaky"):
        yield f"| {name} | {result['found']} | {result['files']} |"


def logs(results):
    lines = results["logs"]["lines"]
    kinds = {"logs": "logs of 16 systems", "terminal": "a terminal", "telecom": "a telecom company", "shop": "a shop and flights"}
    yield "| Scanner | " + " | ".join(f"{text} ({lines[kind]:,})" for kind, text in kinds.items()) + " |"
    for name, result in rows(results, "logs"):
        yield f"| {name} | {' | '.join(str(result.get(kind, 0)) for kind in kinds)} |"


def code(results):
    parts = {"projects": "projects", "pypi": "PyPI packages", "npm": "npm packages"}
    yield "| Scanner | " + " | ".join(f"with an alarm, of {results[part]['packages']} {text}" for part, text in parts.items()) + \
        " | alarms per million lines | MB per second |"
    everything = {part: dict(rows(results, part)) for part in parts}
    size, lines = (sum(results[part][what] for part in parts) / 1e6 for what in ("bytes", "lines"))
    for name, _ in rows(results, "projects"):
        found = {part: everything[part][name] for part in parts}
        cells = " | ".join(str(found[part]["packages"]) for part in parts)
        alarms, seconds = (sum(one[what] for one in found.values()) for what in ("alarms", "seconds"))
        yield f"| {name} | {cells} | {alarms / lines:.0f} | {size / seconds:{'.0f' if size > 10 * seconds else '.1f'}} |"


def main():
    results = json.loads((HERE / "results.json").read_text())
    page = PAGE.read_text().splitlines() if "--check" in sys.argv else None
    wrong = []
    for part in (creddata, together, names, tests, leaky, logs, code):
        if part is code and "pypi" not in results:
            continue
        for row in part(results):
            if page is None:
                print(row)
            elif row not in page:
                wrong.append(row)
        if page is None:
            print()
    if wrong:
        sys.exit(f"{PAGE.name} should say:\n" + "\n".join(wrong))


main()
