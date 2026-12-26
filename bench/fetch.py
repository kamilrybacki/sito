#!/usr/bin/env python3
"""Downloads the public data for bench.py. What exactly is in sources.json, so that everybody gets the same.

    python3 bench/fetch.py /tmp/bench/data          downloads it
    python3 bench/fetch.py /tmp/bench/data --new    chooses the newest versions first and writes sources.json

It only downloads and unpacks. Nothing is installed or run.
"""

import io
import json
import re
import subprocess
import sys
import tarfile
import urllib.request
from pathlib import Path

LIST = Path(__file__).parent / "sources.json"
# Data sets and the tests of other scanners.
MARKED = ["Plazmaz/leaky-repo", "praetorian-inc/noseyparker", "mongodb/kingfisher", "trufflesecurity/trufflehog", "gitleaks/gitleaks",
          "logpai/loghub", "sierra-research/tau-bench", "SWE-agent/SWE-agent"]
# Answers of tools in the telecom part of tau2-bench. The whole repository has a gigabyte.
TELECOM = "sierra-research/tau2-bench"
# Well-known projects in many languages, chosen before anything was measured on them.
PROJECTS = """gin-gonic/gin caddyserver/caddy prometheus/prometheus google/gson square/okhttp spring-projects/spring-petclinic
JamesNK/Newtonsoft.Json laravel/framework composer/composer rails/rails sinatra/sinatra redis/redis curl/curl nlohmann/json
fmtlib/fmt Alamofire/Alamofire phoenixframework/phoenix jgm/pandoc django/django expressjs/express vitejs/vite ohmyzsh/ohmyzsh
ansible/ansible terraform-aws-modules/terraform-aws-vpc Kong/kong""".split()
PACKAGES = 200
LARGEST = 20_000_000


def get(url):
    with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "sito-bench"}), timeout=120) as reply:
        return reply.read()


def newest():
    def head(repository):
        out = subprocess.run(["git", "ls-remote", f"https://github.com/{repository}", "HEAD"], capture_output=True, text=True, check=True)
        return out.stdout.split()[0]

    sources = {"repositories": {name: head(name) for name in MARKED + PROJECTS}, "pypi": {}, "npm": {}, "files": {}}
    for model in ("claude-3-7-sonnet-20250219", "o4-mini-2025-04-16"):
        sources["files"][f"tau2-telecom/{model}.json"] = f"https://raw.githubusercontent.com/{TELECOM}/{head(TELECOM)}/data/tau2/results/final/{model}_telecom_default_gpt-4.1-2025-04-14_4trials.json"
    top = json.loads(get("https://raw.githubusercontent.com/hugovk/top-pypi-packages/main/top-pypi-packages.min.json"))
    for name in (row["project"] for row in top["rows"]):
        files = json.loads(get(f"https://pypi.org/pypi/{name}/json"))["urls"]
        source = [file for file in files if file["packagetype"] == "sdist" and file["filename"].endswith(".tar.gz") and file["size"] < LARGEST]
        if source:
            sources["pypi"][name] = source[0]["url"]
        if len(sources["pypi"]) == PACKAGES:
            break
    lists = tarfile.open(fileobj=io.BytesIO(get("https://registry.npmjs.org/npm-high-impact/-/npm-high-impact-1.14.0.tgz")))
    names = re.findall(r"^\s*'([^']+)'", lists.extractfile("package/lib/top-download.js").read().decode(), re.M)
    for name in names[:PACKAGES]:
        latest = json.loads(get(f"https://registry.npmjs.org/{name.replace('/', '%2f')}/latest"))
        sources["npm"][name] = latest["dist"]["tarball"]
    LIST.write_text(json.dumps(sources, indent=1) + "\n")


def main():
    data = Path(sys.argv[1])
    data.mkdir(parents=True, exist_ok=True)
    if "--new" in sys.argv:
        newest()
    sources = json.loads(LIST.read_text())
    for name, commit in sources["repositories"].items():
        folder = data / (name.split("/")[1] if name in MARKED else f"projects/{name.replace('/', '-')}")
        if not (folder / ".git").exists():
            folder.mkdir(parents=True, exist_ok=True)
            for command in (["init", "-q"], ["fetch", "-q", "--depth", "1", f"https://github.com/{name}", commit], ["checkout", "-q", "FETCH_HEAD"]):
                subprocess.run(["git", *command], cwd=folder, check=True)
    for kind in ("pypi", "npm"):
        for name, url in sources[kind].items():
            folder = data / kind / name.replace("/", "-")
            if not folder.exists():
                archive = tarfile.open(fileobj=io.BytesIO(get(url)))
                files = [file for file in archive.getmembers() if file.isfile()]
                archive.extractall(folder, files, filter="data")
    for name, url in sources["files"].items():
        if not (data / name).exists():
            (data / name).parent.mkdir(parents=True, exist_ok=True)
            (data / name).write_bytes(get(url))
    print("done")


main()
