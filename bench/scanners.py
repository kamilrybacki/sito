"""Runs secret scanners on a folder and returns what they find as (file, first line, last line).

Every scanner has its default settings, apart from two things: none may ask a server whether a key works, and none may skip
a file because Git ignores it.
"""

import json
import os
import re
import subprocess
import tempfile
import time
from pathlib import Path

TOOLS = Path(os.environ.get("TOOLS", "/tmp/bench/tools"))
SITO = os.environ.get("SITO", str(Path(__file__).parent.parent / "target/release/sito"))


def run(command, folder, okay=(0,), **more):
    # Nothing that sito has learned somewhere counts here.
    environment = {**os.environ, "SITO_LEARNED_WEIGHTS_FILE": "", "NO_COLOR": "1"}
    done = subprocess.run(command, cwd=folder, capture_output=True, text=True, errors="replace", env=environment, **more)
    if okay is not None and done.returncode not in okay:
        raise RuntimeError(f"{command[0]}: {done.returncode}: {done.stderr[-600:]}")
    return done.stdout


def inside(folder, name):
    return os.path.relpath(os.path.join(folder, name), folder)


def sito(folder, *options):
    found = []
    for line in run([SITO, "scan", *options, "."], folder, (0, 1)).splitlines():
        match = re.fullmatch(r"(.*):(\d+): .*… \(\d+ characters\)", line)
        found.append((match[1], int(match[2]), int(match[2])))
    return found


def careful(folder):
    return sito(folder, "--careful")


def gitleaks(folder):
    with tempfile.TemporaryDirectory() as other:
        report = os.path.join(other, "report.json")
        run([str(TOOLS / "gitleaks/gitleaks"), "dir", ".", "--no-banner", "--report-format", "json", "--report-path", report,
             "--exit-code", "0"], folder)
        rows = json.loads(Path(report).read_text() or "[]") or []
    return [(inside(folder, row["File"]), row["StartLine"], max(row["StartLine"], row["EndLine"])) for row in rows]


def betterleaks(folder):
    with tempfile.TemporaryDirectory() as other:
        report = os.path.join(other, "report.json")
        run([str(TOOLS / "betterleaks/betterleaks"), "filesystem", ".", "--silent", "--output", report], folder, (0, 1))
        rows = json.loads(Path(report).read_text())["findings"] or []
    # A whole file, such as a store for keys, has no line.
    places = [row["location"] for row in rows]
    return [(inside(folder, place["path"]), place.get("start_line", 1), place.get("end_line", 1)) for place in places]


def trufflehog(folder):
    out = run([str(TOOLS / "trufflehog/trufflehog"), "filesystem", ".", "--json", "--no-verification", "--no-update"], folder)
    found = []
    for line in out.splitlines():
        row = json.loads(line)
        if "SourceMetadata" in row:
            place = row["SourceMetadata"]["Data"]["Filesystem"]
            first = place.get("line", 1)
            found.append((inside(folder, place["file"]), first, first + max(0, row["Raw"].strip().count("\n"))))
    return found


def noseyparker(folder):
    program = str(TOOLS / "noseyparker/bin/noseyparker")
    with tempfile.TemporaryDirectory() as other:
        store = os.path.join(other, "store")
        run([program, "scan", "--datastore", store, "--git-history", "none", "."], folder)
        rows = json.loads(run([program, "report", "--datastore", store, "--format", "json", "--max-matches", "-1"], folder))
    found = []
    for row in rows:
        for match in row["matches"]:
            span = match["location"]["source_span"]
            for place in match["provenance"]:
                if place["kind"] == "file":
                    found.append((inside(folder, place["path"]), span["start"]["line"], span["end"]["line"]))
    return found


def kingfisher(folder):
    with tempfile.TemporaryDirectory() as other:
        report = os.path.join(other, "report.json")
        run([str(TOOLS / "kingfisher/kingfisher"), "scan", ".", "--no-validate", "--no-dedup", "--format", "json", "--output", report,
             "--git-history", "none", "--no-update-check"], folder, (0, 200, 205))
        text = Path(report).read_text()
    found = []
    for row in json.loads(text).get("findings", []):
        place = row["finding"]
        found.append((inside(folder, place["path"]), int(place["line"]), int(place["line"]) + row["finding"].get("snippet", "").count("\n")))
    return found


def detect_secrets(folder):
    """It stops with an error at some files and hangs at others, so each project gets a run of its own, and at most ten minutes.
    Without a result, one counts as clean."""
    found, parts = [], [path for path in sorted(Path(folder).iterdir()) if path.is_dir()]
    for part in parts if len(parts) >= 100 else [Path(folder)]:
        try:
            out = json.loads(run([str(TOOLS / "ds/bin/detect-secrets"), "scan", "--all-files", "--no-verify", "."], part, timeout=600))
        except (RuntimeError, subprocess.TimeoutExpired) as error:
            print(f" (failed at {part.name}: {str(error).splitlines()[-1][:80]})", end="", flush=True)
            continue
        found += [(inside(folder, os.path.join(part, name)), row["line_number"], row["line_number"])
                  for name, rows in out["results"].items() for row in rows]
    return found


def secretlint(folder):
    settings = TOOLS / "sl/settings.json"
    settings.write_text(json.dumps({"rules": [{"id": "@secretlint/secretlint-rule-preset-recommend"}]}))
    files = [str(path.relative_to(folder)) for path in sorted(Path(folder).rglob("*")) if path.is_file()]
    found = []
    for start in range(0, len(files), 500):
        # Special letters in names are patterns for it.
        names = [re.sub(r"([\[\]{}()*!?])", r"\\\1", name) for name in files[start:start + 500]]
        out = run([str(TOOLS / "sl/node_modules/.bin/secretlint"), "--secretlintrc", str(settings), "--format", "json", *names], folder, None)
        try:
            rows = json.loads(out)
        except json.JSONDecodeError:
            continue
        for row in rows:
            for message in row["messages"]:
                place = message["loc"]
                found.append((inside(folder, row["filePath"]), place["start"]["line"], place["end"]["line"]))
    return found


def ripsecrets(folder):
    found = []
    for line in run([str(TOOLS / "rs/bin/ripsecrets"), "."], folder, (0, 1)).splitlines():
        match = re.match(r"(.*?):(\d+):", line)
        if match:
            found.append((inside(folder, match[1]), int(match[2]), int(match[2])))
    return found


SCANNERS = {
    "sito scan": sito,
    "sito, careful": careful,
    "gitleaks": gitleaks,
    "betterleaks": betterleaks,
    "trufflehog": trufflehog,
    "noseyparker": noseyparker,
    "kingfisher": kingfisher,
    "detect-secrets": detect_secrets,
    "secretlint": secretlint,
    "ripsecrets": ripsecrets,
}


def scan(name, folder):
    """What a scanner finds, without repetitions, and how many seconds it takes."""
    start = time.time()
    found = set(SCANNERS[name](str(folder)))
    return found, time.time() - start


if __name__ == "__main__":
    import sys
    for name in SCANNERS:
        try:
            found, seconds = scan(name, os.path.abspath(sys.argv[1]))
            print(f"{name:16}{len(found):6}{seconds:7.1f} s", sorted(found)[:3])
        except Exception as error:
            print(f"{name:16} FAILED {type(error).__name__}: {str(error)[:500]}")
