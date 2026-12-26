#!/usr/bin/env python3
"""Makes the website in docs/ from docs/pages/ and docs/source/web/.

    pip install -r docs/source/requirements.txt
    python3 docs/source/build.py
"""

import html
import json
import re
from pathlib import Path

import markdown
from markdown.extensions.toc import TocExtension

SOURCE = Path(__file__).parent
DOCS = SOURCE.parent
PAGES = DOCS / "pages"
SITE = "https://kamilrybacki.github.io/sito/"
CODE = "https://github.com/kamilrybacki/sito/blob/main/"

MENU = [
    ("Start", ["quickstart"]),
    ("Mask secrets", ["masking", "agents"]),
    ("Scan for them", ["scan", "github-action"]),
    ("Correct it", ["always", "learning", "judge"]),
    ("Understand it", ["how-it-works", "what-it-finds", "benchmark", "measurements", "security"]),
    ("Look it up", ["reference", "troubleshooting", "library", "development"]),
]
ORDER = [page for _, pages in MENU for page in pages]
SUMMARY = "Takes secrets out of text before an agent, a model or a log gets to see it. Runs on your machine, with few false alarms."

# Pages that have moved, so that old links still work.
MOVED = {"pipe": "masking"}

# Words that sito uses in its own way. Everywhere on the website, a note explains them in two sentences.
TERMS = {
    "mask": "Sito takes a secret out of a text and puts a name such as <code>[secret-781f]</code> in its place, so that nobody gets to see it. "
            "That happens behind <code>| sito</code> in a terminal, and by itself in Claude Code.",
    "scan": "Sito says where secrets are in files and commits, and changes nothing. That’s <code>sito scan</code>, and what the action for GitHub does.",
    "hook": "A place where Claude Code hands over a text before it goes to the model. There, <code>sito hook</code> masks the secrets in it.",
    "git": "A program that Git starts by itself, here before every commit. It has nothing to do with the hooks of Claude Code.",
}
WORDS = re.compile(r"(?P<git>\bhooks?(?= for Git\b)|(?<=Git doesn't copy )hooks)|(?P<hook>\bhooks?\b)|(?P<mask>\bmask(?:s|ed|ing)?\b)|(?P<scan>\bscan(?:s|ning)\b|^Scan$)", re.I)

TITLES = {page: re.match(r"# (.+)", (PAGES / f"{page}.md").read_text()).group(1) for page in ORDER}


# ---- code


def shown(info, code):
    """A block of code, with its title and a button to copy it."""
    language = info.split(" ")[0]
    title = re.search(r'title="([^"]+)"', info)
    lines = []
    # Lines that rustdoc hides are for the tests.
    for line in (line for line in code.rstrip("\n").split("\n") if not (language.startswith("rust") and re.match(r"# ", line))):
        text = html.escape(line, quote=False)
        if language == "console":
            if line.startswith("$ "):
                text = f'<span class="p">$ </span><span class="cmd">{text[2:]}</span>'
            else:
                text = f'<span class="out">{names(text)}</span>'
        elif language in ("sh", "yaml", "toml", "python"):
            text = re.sub(r"(^|\s)(#(?!!).*)$", r'\1<span class="c">\2</span>', text)
        elif language.startswith("rust"):
            text = re.sub(r"(//.*)$", r'<span class="c">\1</span>', text)
            text = re.sub(r"\b(use|let|mut|assert|assert_eq)\b(?![^<]*</span>)", r'<span class="k">\1</span>', text)
        lines.append(text)
    caption = f"<figcaption>{html.escape(title.group(1))}</figcaption>" if title else ""
    inside = "\n".join(lines)
    return f'<figure class="code">{caption}<pre tabindex="0"><code>{inside}\n</code></pre><button type="button">Copy</button></figure>'


def names(text):
    return re.sub(r"\[secret-[0-9a-f]{4}\]", r'<span class="caught">\g<0></span>', text)


# ---- drawings


def measurements():
    """The table with the measurements of the network, as (name, share, alarms)."""
    page = (PAGES / "measurements.md").read_text()
    table = page[page.index("| | Secrets found |"):].split("\n\n")[0].splitlines()[2:]
    rows = [[cell.strip() for cell in line.strip("|").split("|")] for line in table]
    return [(re.sub(r"\[([^]]+)\]\([^)]*\)|`", r"\1", name), found, alarms) for name, found, alarms in rows]


def scanners():
    """The same for all scanners, from the comparison."""
    results = json.loads((DOCS.parent / "bench" / "results.json").read_text())["creddata"]
    names = {"sito scan": "sito, scanning", "sito, careful": "sito, masking"}
    rows = [(names.get(name, name), result["found"].get("random", 0) / results["secrets"]["random"], result["alarms"])
            for name, result in results["scanners"].items()]
    return [(name, f"{found:.1%}", f"{alarms:,}") for name, found, alarms in sorted(rows, key=lambda row: -row[1])]


def bars(rows, name, heads):
    """Two bars for each row: what was found, and how many false alarms that took."""
    most = max(int(alarms.replace(",", "")) for _, _, alarms in rows)
    top, step, wide, right = 40, 50, 146, 236
    out = [
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 440 {top + step * len(rows)}" id="{name}" role="img" '
        f'aria-label="{heads[0]} and {heads[1].lower()} of each method. The same numbers are in the table.">',
        f'<style>#{name}{{--i:#000;--s:#5d6265;--l:#e6e8e9;--w:#8b9195;--g:#c2922a;'
        'font:400 15px Hanken,system-ui,-apple-system,"Segoe UI",sans-serif}'
        f"@media(prefers-color-scheme:dark){{#{name}{{--i:#fff;--s:#a4a9ac;--l:#26292b;--w:#71777b;--g:#d9ab45}}}}"
        f"#{name} text{{fill:var(--i)}}#{name} .h{{fill:var(--s)}}#{name} .b{{font-weight:650}}</style>",
        f'<text class="h" x="0" y="15">{heads[0]}</text><text class="h" x="{right}" y="15">{heads[1]}</text>',
    ]
    for index, (label, found, alarms) in enumerate(rows):
        y = top + step * index
        ours = label.startswith("sito, ")
        strong = ' class="b"' if ours else ""
        share, number = float(found.rstrip("%")) / 100, int(alarms.replace(",", ""))
        out.append(
            f'<text{strong} x="0" y="{y + 12}">{html.escape(label)}</text>'
            f'<path fill="var(--l)" d="M0 {y + 22}h{wide}v8H0z"/>'
            f'<path fill="var({"--g" if ours else "--w"})" d="M0 {y + 22}h{wide * share:.1f}v8H0z"/>'
            f'<text{strong} x="{wide + 12}" y="{y + 31}">{found}</text>'
            f'<path fill="var({"--i" if ours else "--w"})" d="M{right} {y + 22}h{max(1.5, wide * number / most):.1f}v8H{right}z"/>'
            f'<text{strong} x="{right + max(1.5, wide * number / most) + 12:.1f}" y="{y + 31}">{alarms}</text>'
        )
    return "\n".join(out + ["</svg>"]) + "\n"


# ---- notes for words


def explained(body):
    """Marks every one of the TERMS in the text of a page and adds the notes that it needs."""
    used, silent, link, drawn = [], 0, 0, 0

    def mark(match):
        term = match.lastgroup
        if term not in used:
            used.append(term)
        # A link can be reached already, and is underlined.
        reach = "" if link else ' class="term" tabindex="0"'
        kind = "tspan" if drawn else "span"
        return f'<{kind}{reach} data-term="{term}" aria-describedby="note-{term}">{match.group(0)}</{kind}>'

    parts = re.split(r"(<!--.*?-->|<[^>]+>)", body, flags=re.S)
    for number, part in enumerate(parts):
        tag = re.match(r"<(/?)(\w+)", part)
        if tag and tag.group(2) in ("code", "pre", "style", "script", "textarea", "button", "nav"):
            silent += -1 if tag.group(1) else 1
        elif tag and tag.group(2) == "svg":
            drawn += -1 if tag.group(1) else 1
        elif tag and tag.group(2) == "a":
            link += -1 if tag.group(1) else 1
        elif not part.startswith("<") and not silent:
            parts[number] = WORDS.sub(mark, part)
    notes = "".join(f'<p id="note-{term}">{TERMS[term]}</p>' for term in used)
    return "".join(parts) + (f'<div id="notes" hidden>{notes}</div>' if notes else "")


# ---- pages


def anchor(title, _separator):
    """As GitHub does it, so that links work in both places."""
    return re.sub(r"[^\w\- ]", "", title.lower()).replace(" ", "-")


def moved(link):
    """Where a link of a page leads on the website."""
    if re.match(r"[a-z]+:", link) or link.startswith("#"):
        return link
    if link.startswith("../../"):
        return CODE + link.removeprefix("../../")
    return re.sub(r"^([\w-]+)\.md", r"\1.html", link)


def converted(page):
    """The HTML of a page and its headings."""
    text = re.sub(r"<!--.*?-->\n*", "", (PAGES / f"{page}.md").read_text(), flags=re.S)
    kept = []

    def keep(match):
        indent = match.group(1)
        code = re.sub(f"^{indent}", "", match.group(3), flags=re.M)
        kept.append(shown(match.group(2), code))
        return f"{indent}KEPT{len(kept) - 1}KEPT"

    text = re.sub(r"^( *)```([^\n]*)\n(.*?)^ *```$", keep, text, flags=re.S | re.M)
    toc = TocExtension(slugify=anchor, toc_depth="2-3")
    converter = markdown.Markdown(extensions=["tables", "sane_lists", toc], output_format="html")
    # Lists are indented by three spaces here, and this library wants four.
    body = converter.convert(re.sub(r"^   (?=KEPT|\S)", "    ", text, flags=re.M))
    body = re.sub(r"(<p>)?KEPT(\d+)KEPT(</p>)?", lambda match: kept[int(match.group(2))], body)
    body = re.sub(r'href="([^"]+)"', lambda match: f'href="{moved(match.group(1))}"', body)
    body = re.sub(r'<p><img alt="[^"]*" src="\.\./images/([\w.-]+)"\s*/?></p>', drawing, body)
    body = re.sub(r"<table>.*?</table>", table, body, flags=re.S)
    body = re.sub(r'<(h[23]) id="([^"]+)">(.*?)</\1>', r'<\1 id="\2">\3<a class="to" href="#\2" aria-label="Link to this part">#</a></\1>', body)
    return body, converter.toc_tokens


def drawing(match):
    svg = (DOCS / "images" / match.group(1)).read_text()
    return f'<figure class="drawing">{svg}</figure>'


def table(match):
    """On a phone, each row stands on its own and says what its cells are. Numbers stay a table."""
    text = match.group(0)
    heads = [re.sub("<.*?>", "", head) for head in re.findall(r"<th.*?>(.*?)</th>", text)]
    cells = re.findall(r"<td.*?>(.*?)</td>", text)
    numbers = [cell for cell in cells if re.fullmatch(r"[\d.,]+%?", cell)]
    if len(numbers) * 2 > len(cells):
        return f'<div class="table">{text.replace("<table>", chr(60) + "table class=" + chr(34) + "numbers" + chr(34) + ">")}</div>'

    def row(match):
        labels = iter(heads)
        return re.sub(r"<td", lambda _: label(next(labels)), match.group(0))

    first = heads[0]

    def label(head):
        plain = head == first or len(heads) == 2 or not head
        return "<td" if plain else f'<td data-l="{html.escape(head)}"'

    return '<div class="table">' + re.sub(r"<tr>\s*<td.*?</tr>", row, text, flags=re.S).replace("<table>", '<table class="stack">') + "</div>"


def side(current):
    parts = ['<div class="find"><label class="vh" for="find">Search the documentation</label>'
             '<input id="find" type="search" placeholder="Search" autocomplete="off" spellcheck="false">'
             '<ul class="hits" id="hits" hidden></ul></div>']
    for group, pages in MENU:
        parts.append(f"<h2>{group}</h2>")
        for page in pages:
            here = ' aria-current="page"' if page == current else ""
            parts.append(f'<a href="{page}.html"{here}>{TITLES[page]}</a>')
    return f'<nav class="side" id="side" aria-label="Documentation">{"".join(parts)}</nav>'


def plain(text):
    text = re.sub(r"<!--.*?-->|```[^\n]*|<[^>]+>|^\|[-| ]+\|$", "", text, flags=re.S | re.M)
    text = re.sub(r"!?\[([^]]+)\]\([^)]*\)", r"\1", text)
    return re.sub(r"\s+", " ", re.sub(r"[`*|]", " ", text)).strip()


def first_sentences(page):
    text = plain((PAGES / f"{page}.md").read_text().split("\n\n")[1])
    return text.rstrip(":")


def index():
    """Every part of every page, for the search."""
    entries = []
    for page in ORDER:
        inside, parts = False, [[TITLES[page], ""]]
        for line in (PAGES / f"{page}.md").read_text().splitlines()[1:]:
            inside ^= line.lstrip().startswith("```")
            heading = None if inside else re.match(r"#{2,3} (.+)", line)
            if heading:
                parts.append([plain(heading.group(1)), ""])
            else:
                parts[-1][1] += line + "\n"
        for number, (heading, text) in enumerate(parts):
            link = f"{page}.html" + (f"#{anchor(heading, '')}" if number else "")
            entries.append({"page": TITLES[page], "heading": heading, "link": link, "text": plain(text)})
    return entries


def write(name, text):
    (DOCS / name).write_text(text)


def framed(title, description, body, kind):
    page = (SOURCE / "web" / "page.html").read_text()
    for name, value in [("TITLE", html.escape(title)), ("DESCRIPTION", html.escape(description)), ("KIND", kind), ("BODY", body)]:
        page = page.replace("{{" + name + "}}", value)
    return page


def main():
    write("images/measurements.svg", bars(measurements(), "bars", ("Secrets found", "False alarms")))
    write("images/scanners.svg", bars(scanners(), "scanners", ("Random secrets found", "False alarms")))

    for number, page in enumerate(ORDER):
        body, headings = converted(page)
        links = "".join(
            f'<a href="#{heading["id"]}">{heading["name"]}</a>'
            + "".join(f'<a class="in" href="#{part["id"]}">{part["name"]}</a>' for part in heading["children"])
            for heading in headings
        )
        here = f'<nav class="here" aria-label="On this page"><b>On this page</b>{links}</nav>' if len(headings) > 1 else ""
        turn = []
        for step, text in [(-1, "Before"), (1, "Next")]:
            other = number + step
            if 0 <= other < len(ORDER):
                turn.append(f'<a href="{ORDER[other]}.html">{text}: {TITLES[ORDER[other]]}</a>')
            else:
                turn.append("<span></span>")
        body = (
            f'<div class="wrap docs">{side(page)}<div class="body"><main><article>{explained(body)}</article>'
            f'<nav class="turn" aria-label="Other pages">{"".join(turn)}</nav>'
            f'<p class="edit"><a href="{CODE}docs/pages/{page}.md">This page on GitHub</a></p></main>{here}</div></div>'
        )
        write(f"{page}.html", framed(f"{TITLES[page]}: sito", first_sentences(page), body, "page"))

    home = (SOURCE / "web" / "home.html").read_text()
    action = (PAGES / "github-action.md").read_text()
    for name, value in {
        "SAMPLE": html.escape((SOURCE / "sample.log").read_text()),
        "CLEANED": names(html.escape((SOURCE / "sample.cleaned.log").read_text(), quote=False)),
        "SCANNERS": (DOCS / "images" / "scanners.svg").read_text(),
        "PIPE": shown("sh", "kubectl logs my-pod 2>&1 | sito"),
        "SCAN": shown("sh", "sito scan             # everything in this folder\nsito scan --staged    # before a commit"),
        "HOOK": shown("json", '"PostToolUse": [{\n  "matcher": "*",\n  "hooks": [{ "type": "command", "command": "sito hook" }]\n}]'),
        "ACTION": shown("yaml", "\n".join(line[6:] for line in re.search(r"( +- uses: actions/checkout.*?)```", action, re.S).group(1).splitlines())),
    }.items():
        home = home.replace("{{" + name + "}}", value)
    write("index.html", framed("sito, a sieve for secrets", SUMMARY, f'<div class="wrap">{side("")}</div>{explained(home)}', "home"))
    for old, new in MOVED.items():
        write(f"{old}.html", f'<!DOCTYPE html>\n<html lang="en">\n<meta charset="utf-8">\n<title>{TITLES[new]}: sito</title>\n'
              f'<link rel="canonical" href="{SITE}{new}.html">\n<meta http-equiv="refresh" content="0; url={new}.html">\n'
              f'<p>This page is now <a href="{new}.html">{TITLES[new]}</a>.</p>\n</html>\n')
    lost = ('<main class="wrap" style="padding-block:60px 120px"><h1>There’s nothing here</h1><p style="margin-top:20px">The page may have moved. '
            '<a href="/sito/quickstart.html">The documentation</a> has a search.</p></main>')
    write("404.html", framed("Not found: sito", SUMMARY, lost, "home").replace('="assets/', '="/sito/assets/').replace('href="index.html"', 'href="/sito/"'))

    write("search.json", json.dumps(index(), ensure_ascii=False, separators=(",", ":")))
    listed = "\n\n".join(
        f"## {group}\n\n" + "\n".join(f"- [{TITLES[page]}]({SITE}pages/{page}.md): {first_sentences(page)}" for page in pages)
        for group, pages in MENU
    )
    write("llms.txt", f"# sito\n\n> {SUMMARY}\n\n{listed}\n")
    write("llms-full.txt", "\n\n".join(re.sub(r"<!--.*?-->\n*", "", (PAGES / f"{page}.md").read_text(), flags=re.S).strip() for page in ORDER) + "\n")
    write(".nojekyll", "")


main()
