"""Takes the examples out of the tests of other scanners: what they say is a secret, and what they say is none.

Only what is written out in their source counts, not what they put together while the tests run.
"""

import json
import re
from pathlib import Path

import yaml


class Loader(yaml.SafeLoader):
    pass


# `=` alone is something special in YAML.
Loader.add_constructor("tag:yaml.org,2002:value", lambda loader, node: node.value)

LITERAL = r'`[^`]*`|"(?:[^"\\\n]|\\.)*"'


def plain(literal):
    """The text of a string in Go."""
    if literal.startswith("`"):
        return literal[1:-1]
    try:
        return json.loads(literal)
    except json.JSONDecodeError:
        return None


def block(text, start):
    """From an opening brace to the one that closes it, strings aside."""
    depth = 0
    for match in re.compile(LITERAL + r"|//[^\n]*|[{}]", re.S).finditer(text, start):
        depth += {"{": 1, "}": -1}.get(match[0], 0)
        if depth == 0:
            return text[start + 1:match.start()]
    return ""


def whole(inside):
    """Strings that stand alone in a list. With a `+` or in a call, they are only a part."""
    found = []
    text = re.sub(LITERAL + r"|//[^\n]*", lambda match: match[0] if match[0][0] in '`"' else "", inside)
    for match in re.finditer(LITERAL, text):
        before, after = text[:match.start()].rstrip(), text[match.end():].lstrip()
        if (not before or before[-1] in ",{:") and (not after or after[0] == ","):
            found.append(plain(match[0]))
    return [text for text in found if text]


def gitleaks(folder):
    yes, no = [], []
    for file in sorted((folder / "cmd/generate/config/rules").glob("*.go")):
        text = file.read_text()
        for name, found in [("tps", yes), ("fps", no)]:
            for match in re.finditer(rf"\b{name}\s*:?=\s*\[\]string(?=\{{)", text):
                found += [(file.stem, example) for example in whole(block(text, match.end()))]
    return yes, no


def rules(files):
    yes, no = [], []
    for file in sorted(files):
        content = yaml.load(file.read_text(), Loader)
        for rule in (content.get("rules") or []) if isinstance(content, dict) else []:
            yes += [(rule["id"], str(example)) for example in rule.get("examples") or []]
            no += [(rule["id"], str(example)) for example in rule.get("negative_examples") or []]
    return yes, no


def noseyparker(folder):
    return rules((folder / "crates/noseyparker/data/default/builtin/rules").glob("*.yml"))


def kingfisher(folder):
    crate = folder / "crates/kingfisher-rules"
    return rules([crate / "src/fixtures/kingfisher.yml"] if (crate / "src/fixtures/kingfisher.yml").exists()
                 else [file for file in crate.rglob("*.yml") if file.stem in ("kingfisher", "kingfisher-rules")])


def trufflehog(folder):
    """Its tests have a whole text for many kinds of keys, in backticks. Bare keys in other tests have no text around them."""
    yes, no = [], []
    for file in sorted((folder / "pkg/detectors").rglob("*_test.go")):
        for name, literal in re.findall(rf"\b(validPattern|invalidPattern)\s*:?=\s*({LITERAL})", file.read_text(), re.S):
            text = plain(literal)
            if text and "\n" in text.strip():
                (yes if name == "validPattern" else no).append((file.parent.name, text))
    return yes, no


SOURCES = {"gitleaks": gitleaks, "noseyparker": noseyparker, "kingfisher": kingfisher, "trufflehog": trufflehog}


def collect(data):
    """For each source, the examples of secrets and of harmless texts as (kind, text), without repetitions."""
    collected = {}
    for name, source in SOURCES.items():
        yes, no = source(Path(data) / name)
        said = {text for _, text in yes}
        collected[name] = (list(dict.fromkeys(yes)), [case for case in dict.fromkeys(no) if case[1] not in said])
    return collected


if __name__ == "__main__":
    import sys
    for name, (yes, no) in collect(sys.argv[1]).items():
        print(f"{name:12} {len(yes):5} secrets of {len({kind for kind, _ in yes}):4} kinds, {len(no):5} harmless")
