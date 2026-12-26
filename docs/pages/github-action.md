# GitHub Action

The action [scans](scan.md) what's new in every push and pull request. Put this into `.github/workflows/sito.yml`:

```yaml title="sito.yml"
name: secrets
on: [push, pull_request]
permissions:
  contents: read
jobs:
  sito:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: kamilrybacki/sito@v1
```

It marks each line with a secret and fails the job. There's no account and no token, and nothing leaves the runner. It runs on Linux
and macOS, both on x86-64 and ARM, and on Windows on x86-64.

## A secret that was pushed is no longer one

Replace it where it comes from: make a new key and delete the old one. Deleting the line isn't enough. The key stays in the history,
and in every copy that somebody has made.

To catch it earlier, use the [hook for Git](scan.md#before-every-commit), too.

## Settings

| Setting | Default | What it does |
|---|---|---|
| `path` | everything | files or folders to scan, one per line |
| `skip` | nothing | files or folders to leave out, one per line |
| `changes-only` | `true` | looks only at lines that a push or a pull request adds. `false` looks at all files |
| `careful` | `false` | finds more, with [more false alarms](measurements.md) |
| `names` | `true` | finds what stands behind a name such as `db_password`, [however short it is](always.md#names-that-sito-knows). `false` leaves that to the network and the known formats |
| `fail` | `true` | `false` only marks the lines and lets the job go on |

The output `secrets` says how many there are. This leaves out two paths and prints a message of your own instead of failing:

```yaml
- id: sito
  uses: kamilrybacki/sito@v1
  with:
    fail: "false"
    skip: |
      tests/data
      docs/examples.md
- if: steps.sito.outputs.secrets != '0'
  run: echo "Please look at the ${{ steps.sito.outputs.secrets }} lines that sito has marked."
```

## What counts as new

By default, old findings don't get in the way. Only added lines are looked at:

| Event | Compared with |
|---|---|
| pull request | the branch it goes to |
| push to a branch | what was there before the push |
| new branch or tag | the main branch |
| anything else, such as a schedule | nothing, so all files are scanned |

You don't need `fetch-depth: 0`. The action fetches the one commit that it compares with. If it can't, it scans everything and says
so.

To look at everything once a week, too:

```yaml
name: all secrets
on:
  schedule: [{ cron: "0 6 * * 1" }]
  workflow_dispatch:
permissions:
  contents: read
jobs:
  sito:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: kamilrybacki/sito@v1
```

This looks at the files as they are now. It doesn't go through the history.

## False alarms

Add the comment `sito:allow` to the line, or leave the file out with `skip`. The action can also
[learn from these comments](learning.md#on-github) and open a pull request with what it has learned.

In a pull request, it uses what the other branch has learned, not what the pull request brings. So nobody can teach it to overlook
their own change.

## Missed secrets

What is [always secret](always.md) in `.sito/always.txt` also counts here. The list of the other branch
counts in every pull request, even if the pull request changes the file.

## Which version you get

`v1` always points to the newest version 1. For a fixed one, use a tag such as `v1.4.0`, or the commit that belongs to it. The
[releases](https://github.com/kamilrybacki/sito/releases) show it next to the tag:

```yaml
- uses: kamilrybacki/sito@<commit> # v1.4.0
```

The action downloads the program that belongs to its version and compares it with the checksum in the release. Where there is no
finished program, it compiles one, which takes about half a minute and needs Cargo.

In a container it needs `bash`, `git` and `curl`.
