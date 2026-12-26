#!/usr/bin/env python3
"""Compares sito with other secret scanners on public data and writes results.json.

    python3 bench/bench.py /tmp/bench/data /path/to/CredData [part ...]

The rules, which were written down before the first run:

- Every scanner has its default settings and may not ask a server whether a key works.
- What counts is the line. All of them report lines, but not all say which part of a line they mean.
- Lines that people marked as "hard to say" count neither way.
- Nothing in here is printed or stored, only how often something was found.
"""

import csv
import json
import os
import random
import re
import shutil
import subprocess
import sys
import tempfile
from collections import Counter, defaultdict
from pathlib import Path

import examples
from scanners import SCANNERS, SITO, scan

RESULTS = Path(__file__).parent / "results.json"


def every(folder):
    """Runs all scanners on a folder. What the others have found is kept next to it, only sito runs every time."""
    for name in SCANNERS:
        print(f"  {name} ...", end="", flush=True)
        kept = folder.parent / "kept" / f"{folder.name}-{name}.json"
        if kept.exists() and not name.startswith("sito"):
            found, seconds = json.loads(kept.read_text())
            found = {tuple(place) for place in found}
        else:
            found, seconds = scan(name, folder)
            kept.parent.mkdir(exist_ok=True)
            kept.write_text(json.dumps([sorted(found), seconds]))
        print(f" {len(found)} in {seconds:.0f} s", flush=True)
        yield name, found, round(seconds, 1)


def fresh(folder):
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    return folder


def teaches(project):
    """The same as in src/bin/teach.rs: whether the network has learned from this project of CredData."""
    value = 0xCBF29CE484222325
    for byte in project.encode():
        value = (value ^ byte) * 0x100000001B3 % 2**64
    return (value >> 32) % 10 >= 3


def marked(data, work):
    """Real projects in which people have marked the secrets. Only those that sito's network hasn't learned from. Returns the
    folder, the secrets with their kind, and the lines that are hard to say."""
    folder, marks = fresh(work / "creddata"), defaultdict(list)
    for meta in sorted((data / "meta").glob("*.csv")):
        if teaches(meta.stem):
            continue
        shutil.copytree(data / "data" / meta.stem, folder / meta.stem, copy_function=os.link)
        for row in csv.DictReader(meta.open()):
            file = row["FilePath"].removeprefix("data/")
            marks[file].append((int(row["LineStart"]), int(row["LineEnd"]), row["GroundTruth"], row["ValueStart"], row["ValueEnd"], row["Category"]))

    secrets = []
    for file, rows in marks.items():
        if not (folder / file).exists():
            continue
        lines = (folder / file).read_text(errors="replace").split("\n")
        for first, last, truth, start, end, category in rows:
            if truth == "T":
                value = lines[first - 1][int(start):int(end)] if start and end and first == last and first <= len(lines) else ""
                kind = "private key" if last > first or "PEM" in category else "UUID" if re.fullmatch(r"[0-9a-fA-F]{8}(-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}", value) \
                    else "random" if len(value) >= 16 and re.search(r"\d", value) and re.search(r"[A-Za-z]", value) else "short or words"
                secrets.append((file, first, last, kind))
    secrets = sorted(set(secrets))
    unclear = {(file, line) for file, rows in marks.items() for first, last, truth, *_ in rows if truth == "X" for line in range(first, last + 1)}
    return folder, secrets, unclear


def creddata(data, work):
    folder, secrets, unclear = marked(data, work)
    result = {"secrets": dict(Counter(kind for *_, kind in secrets)), "projects": len(list(folder.iterdir())), "scanners": {}}
    seen = {}
    for name, found, seconds in every(folder):
        lines = {(file, line) for file, first, last in found for line in range(first, last + 1)}
        seen[name] = {secret for secret in secrets if any((secret[0], line) in lines for line in range(secret[1], secret[2] + 1))}
        hits = Counter(kind for *_, kind in seen[name])
        real = defaultdict(set)
        for file, first, last, _ in secrets:
            real[file].update(range(first, last + 1))
        alarms = {(file, first) for file, first, last in found
                  if not any(line in real[file] or (file, line) in unclear for line in range(first, last + 1))}
        result["scanners"][name] = {"found": dict(hits), "alarms": len(alarms), "seconds": seconds}

    # What somebody gets who uses sito next to another scanner. UUIDs are left out, see the page.
    own, others = seen["sito scan"], [name for name in seen if not name.startswith("sito")]
    result["together"] = {name: sum(kind != "UUID" for *_, kind in own | seen[name]) for name in others}
    result["only sito"] = sum(kind == "random" for *_, kind in own - set().union(*(seen[name] for name in others)))
    return result


def names(data, work, public):
    """What names are worth. First without and with those that sito knows by itself, then as people use .sito/always.txt: in each project,
    one line with a secret that was missed goes to `sito learn --secret`, and only the name that it writes down is used. Which line
    it is, is drawn ten times. Needs what the parts `leaky`, `projects`, `npm` and `pypi` have put into the folder `work`."""
    folder, secrets, unclear = marked(data, work)
    lines = lambda secret: {(secret[0], line) for line in range(secret[1], secret[2] + 1)}
    real = {line for secret in secrets for line in lines(secret)}

    def found(place, always="", front=None, known=True):
        with tempfile.NamedTemporaryFile("w", suffix=".txt") as file:
            file.write(always)
            file.flush()
            os.environ.update(SITO_ALWAYS_SECRET_FILE=file.name, SITO_BUILT_IN_SECRET_NAMES="" if known else "off")
            rows = {(file, first) for file, first, _ in SCANNERS["sito scan"](place)}
            del os.environ["SITO_ALWAYS_SECRET_FILE"], os.environ["SITO_BUILT_IN_SECRET_NAMES"]
        front = f"{place.name}/" if front is None else front
        return {(front + file, line) for file, line in rows}

    def count(rows):
        kinds = Counter(secret[-1] for secret in secrets if lines(secret) & rows)
        return {"found": dict(kinds), "alarms": len(rows - real - unclear)}

    before = found(folder, front="")
    result = {"without": count(found(folder, front="", known=False)), "with": count(before)}
    told, rounds = Counter(), 10
    for project in sorted(folder.iterdir()):
        missed = [secret for secret in secrets if secret[0].startswith(project.name + "/") and secret[1] == secret[2] and not lines(secret) & before]
        texts = {secret: (folder / secret[0]).read_text(errors="replace").split("\n")[secret[1] - 1] for secret in missed}
        short = sorted({text for text in texts.values() if len(text) <= 400})
        told["projects"] += bool(short)
        dice = random.Random(project.name)
        for line in [dice.choice(short) for _ in range(rounds)] if short else []:
            with tempfile.TemporaryDirectory() as empty:
                subprocess.run([SITO, "learn", "--secret"], input=line, cwd=empty, capture_output=True, text=True)
                always = Path(empty) / ".sito/always.txt"
                new = found(project, always.read_text() if always.exists() else "") - before
            others = [secret for secret in missed if texts[secret] != line]
            told.update(lines=1, itself=any(texts[secret] == line and lines(secret) & new for secret in missed), others=len(others),
                        found=sum(bool(lines(secret) & new) for secret in others), alarms=len(new - real - unclear))
    result["told"] = {what: number if what in ("projects", "lines") else round(number / rounds, 1) for what, number in told.items()}

    # The same elsewhere.
    risk = {row[0]: int(row[1]) for row in (line.split(",") for line in (public / "leaky-repo/.leaky-meta/secrets.csv").read_text().splitlines()
                                            if line and line[0] != "#")}
    for known, name in [(False, "without"), (True, "with")]:
        rows = Counter(file for file, _ in found(work / "leaky", front="", known=known))
        result[name]["leaky"] = sum(min(rows[file], count) for file, count in risk.items())
        rows = [found(work / part, front="", known=known) for part in ("projects", "npm", "pypi")]
        result[name]["code"] = sum(map(len, rows))
    return {"secrets": dict(Counter(kind for *_, kind in secrets)), **result}


def leaky(data, work):
    """leaky-repo: files with planted secrets, and how many lines of each file are a risk."""
    folder = fresh(work / "leaky")
    shutil.copytree(data / "leaky-repo", folder, dirs_exist_ok=True, ignore=shutil.ignore_patterns(".git", ".leaky-meta", "README.md", "LICENSE"))
    rows = [line.split(",") for line in (data / "leaky-repo/.leaky-meta/secrets.csv").read_text().splitlines() if line and line[0] != "#"]
    risk, more = {row[0]: int(row[1]) for row in rows}, {row[0]: int(row[2]) for row in rows}
    result = {"lines": sum(risk.values()), "files": len(risk), "scanners": {}}
    for name, found, _ in every(folder):
        lines = Counter(file for file, _ in {(file, first) for file, first, _ in found})
        result["scanners"][name] = {"found": sum(min(lines[file], count) for file, count in risk.items()),
                                    "files": sum(lines[file] > 0 for file, count in risk.items() if count),
                                    "alarms": sum(max(0, count - risk.get(file, 0) - more.get(file, 0)) for file, count in lines.items())}
    return result


def tests(data, work):
    """The examples in the tests of other scanners."""
    collected, folder = examples.collect(data), fresh(work / "tests")
    for source, (yes, no) in collected.items():
        for kind, cases in [("yes", yes), ("no", no)]:
            (folder / source / kind).mkdir(parents=True)
            for number, (_, text) in enumerate(cases):
                (folder / source / kind / f"{number:04}.txt").write_text(text + "\n")
    result = {"examples": {source: [len(yes), len(no)] for source, (yes, no) in collected.items()}, "scanners": {}}
    for name, found, _ in every(folder):
        files = Counter(tuple(file.split("/")[:2]) for file in {file for file, *_ in found})
        result["scanners"][name] = {source: [files[source, "yes"], files[source, "no"]] for source in collected}
    return result


def logs(data, work):
    """Logs of 16 real systems, and what tools have answered to agents: in a shop and for flights, which is full of numbers for
    orders and cards, in a telecom company, and in a terminal. Nobody has marked anything, so this only counts."""
    folder = fresh(work / "logs")
    for file in sorted((data / "loghub").glob("*/*_2k.log")):
        shutil.copy(file, folder / file.name)
    for file in sorted((data / "tau-bench/historical_trajectories").glob("*.json")):
        answers = [message["content"] for run in json.loads(file.read_text()) for message in run["traj"] if message["role"] == "tool"]
        (folder / f"shop-{file.stem}.log").write_text("\n".join(answer.replace("\n", " ") for answer in answers) + "\n")
    for file in sorted((data / "tau2-telecom").glob("*.json")):
        messages = [message for run in json.loads(file.read_text())["simulations"] for message in run["messages"]]
        answers = [answer["content"] for message in messages for answer in [message, *(message.get("tool_messages") or [])]
                   if answer.get("role") == "tool" and answer.get("content")]
        (folder / f"telecom-{file.stem}.log").write_text("\n".join(answer.replace("\n", " ") for answer in answers) + "\n")
    steps = [step for file in sorted((data / "SWE-agent/trajectories").rglob("*.traj")) for step in json.loads(file.read_text()).get("trajectory", [])]
    (folder / "terminal-swe-agent.log").write_text("\n".join(step.get("observation") or "" for step in steps) + "\n")

    def kind(name):
        return name.split("-")[0] if name.startswith(("shop-", "telecom-", "terminal-")) else "logs"
    lines = Counter()
    for file in folder.iterdir():
        lines[kind(file.name)] += file.read_bytes().count(b"\n")
    result = {"lines": dict(lines), "scanners": {}}
    for name, found, _ in every(folder):
        result["scanners"][name] = dict(Counter(kind(file) for file, _ in {(file, first) for file, first, _ in found}))
    return result


def code(data, work, part):
    """Ordinary code: well-known projects, or the most downloaded packages. Most of what is reported there is no real secret."""
    size, lines, scanners = 0, 0, {}
    for file in (data / part).rglob("*"):
        if ".git" not in file.parts and file.is_file() and not file.is_symlink():
            content = file.read_bytes()
            if b"\0" not in content:
                size, lines = size + len(content), lines + content.count(b"\n")
    folder = fresh(work / part)
    shutil.copytree(data / part, folder, dirs_exist_ok=True, symlinks=True, copy_function=os.link, ignore=shutil.ignore_patterns(".git"))
    for name, found, seconds in every(folder):
        places = {(file, first) for file, first, _ in found}
        scanners[name] = {"alarms": len(places), "packages": len({file.split("/")[0] for file, _ in places}), "seconds": seconds}
    return {"bytes": size, "lines": lines, "packages": len(list(folder.iterdir())), "scanners": scanners}


def main():
    data, creds, *parts = sys.argv[1:]
    data, work = Path(data), Path(data).parent / "work"
    everything = {"creddata": lambda: creddata(Path(creds), work), "names": lambda: names(Path(creds), work, data), "leaky": lambda: leaky(data, work), "tests": lambda: tests(data, work),
                  "logs": lambda: logs(data, work), **{part: lambda part=part: code(data, work, part) for part in ("projects", "npm", "pypi")}}
    results = json.loads(RESULTS.read_text()) if RESULTS.exists() else {}
    for part in parts or everything:
        print(part, flush=True)
        results[part] = everything[part]()
        RESULTS.write_text(json.dumps(results, indent=1) + "\n")


main()
