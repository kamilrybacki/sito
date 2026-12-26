#!/usr/bin/env python3
"""Measures what sito makes of random strings, for the tables in docs/pages.

    python3 docs/source/measure.py target/release/sito           prints the tables
    python3 docs/source/measure.py target/release/sito --check   fails if the pages say something else
"""

import os
import random
import string
import subprocess
import sys
import tempfile
from pathlib import Path

HEX = "0123456789abcdef"
MIXED = string.ascii_letters + string.digits
PAGES = Path(__file__).parent.parent / "pages"


def run(folder, *arguments, text=None, learned=False):
    """What sito prints. Without `learned`, it only uses the weights in the program."""
    environment = {name: value for name, value in os.environ.items() if not name.startswith("SITO_")}
    if not learned:
        environment["SITO_LEARNED_WEIGHTS_FILE"] = ""
    command = [SITO, *arguments]
    return subprocess.run(command, input=text, capture_output=True, text=True, cwd=folder, env=environment).stdout


def shapes():
    """How many random strings masking takes out, by what stands in front and by length."""
    generator = random.Random(1)

    def share(before, letters, length, count=10_000):
        lines = [before + "".join(generator.choices(letters, k=length)) for _ in range(count)]
        with tempfile.TemporaryDirectory() as folder:
            printed = run(folder, text="\n".join(lines))
        return f"{sum('[secret-' in line for line in printed.splitlines()) / count:.1%}"

    yield "| In front of the string | Letters and digits | Hexadecimal |"
    for before in ["password: ", "TOKEN=", "Authorization: Bearer ", "https://example.com/?token=", "got ", "value: ",
                   "id: ", "commit ", "sha256: "]:
        yield f"| `{before.strip()}` | {share(before, MIXED, 32)} | {share(before, HEX, 32)} |"
    yield "| Length | Letters and digits | Hexadecimal |"
    # Not a name that sito knows by itself. Behind those, the length makes no difference.
    for length in [16, 20, 24, 32, 40]:
        yield f"| {length} | {share('token=', MIXED, length)} | {share('token=', HEX, length)} |"


def lessons():
    """What `sito scan` still reports after it has learned that names of types are harmless."""
    parts = [["Rsa", "Ecdsa", "Aes", "Hmac", "Ed", "Chacha", "Argon", "Pkcs"], ["2", "8", "12", "256", "384", "2048", "25519"],
             ["Key", "Private", "Public", "Shared", "Session"], ["Parser", "Wrapper", "Decoder", "Reader", "Bytes", "Der", "Handle"], ["", "V2", "V3"]]

    def name(generator):
        return f"let key = {''.join(generator.choice(part) for part in parts)};"

    def key(before, letters, after=""):
        return lambda generator: before + "".join(generator.choices(letters, k=32)) + after

    # These aren't names that sito knows by itself, because what is found by its name doesn't depend on any weights.
    others = [name, key('token: "', HEX, '"'), key("auth_key=", HEX), key('token: "', MIXED, '"')]
    yield '| Lessons | names of types | `token: "4f…"` | `auth_key=4f…` | `token: "x7Kq…"` |'
    for count in [0, 1, 3, 10, 30]:
        reported, tries = [0] * len(others), 10
        for seed in range(tries):
            generator = random.Random(seed)
            with tempfile.TemporaryDirectory() as folder:
                known = [name(generator) + " // sito:allow\n" for _ in range(count)]
                Path(folder, "known.rs").write_text("".join(known))
                run(folder, "learn", "known.rs")
                for index, other in enumerate(others):
                    Path(folder, "new.txt").write_text("\n".join(other(generator) for _ in range(1000)))
                    reported[index] += len(run(folder, "scan", "new.txt", learned=True).splitlines())
        shares = " | ".join(f"{number / tries / 1000:.0%}" for number in reported)
        yield f"| {count} | {shares} |"


def main():
    wrong = []
    for page, rows in [("what-it-finds.md", shapes()), ("learning.md", lessons())]:
        text = (PAGES / page).read_text().splitlines()
        for row in rows:
            if "--check" not in sys.argv:
                print(row)
            elif row not in text:
                wrong.append(f"{page} should say: {row}")
    if wrong:
        sys.exit("\n".join(wrong))


SITO = str(Path(sys.argv[1]).resolve())
main()
