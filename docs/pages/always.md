# Always secret

Sito guesses, and it misses things: a PIN, a short password, a UUID. You can tell it what is secret, whatever it looks like. There are three ways
to say so:

| You write | Where | What it does |
|---|---|---|
| `sito:secret` | into a line, as a comment | the secret in this line is found |
| `DOOR_CODE =` | into `.sito/always.txt` | whatever stands behind this name is found |
| `acme_live_*` | into `.sito/always.txt` | whatever begins like this is found |

They count when sito scans and when it masks, also in Claude Code and in the GitHub Action.

## Start with your passwords

By itself, sito finds few passwords that are short or made of words:

```ini title="app.conf"
db_password = "hunter2"
door_code = "4711"
```

```console
$ sito scan
0 secrets found
```

That changes when you tell it what passwords are called. These four names fit most projects:

```text title=".sito/always.txt"
password =
passwd =
pwd =
passphrase =
```

```console
$ sito scan
app.conf:1: h… (7 characters)
1 secret found
```

In real projects, sito then finds [70% of the short passwords and words](benchmark.md#with-four-names) instead of 11%. It also raises more false
alarms, 587 instead of 332.

## A single line

Put `sito:secret` into the line, in a comment. This is the opposite of [`sito:allow`](scan.md#when-its-wrong):

```ini title="app.conf"
db_password = "hunter2"
door_code = "4711"  # sito:secret
```

```console
$ sito scan
app.conf:1: h… (7 characters)
app.conf:2: 4… (4 characters)
2 secrets found
$ sito < app.conf
db_password = "[secret]"
door_code = "[secret]"  # sito:secret
sito: replaced 2 secrets
```

If there's no name in the line, everything in front of the comment is the secret.

## Let sito write the list

A comment only helps where it stands. `sito learn` looks at all of them and finds out what it needs, so that it finds the same thing again without a
comment. It teaches the [network](learning.md) if the string is one that a network can recognize. For everything else, it writes the name
down:

```console
$ sito learn
What stands behind these names is a secret from now on:
  door_code
Stored in .sito/always.txt.
```

Now the comment can go, and the secret should go, too. This also works without a comment, for something that you have seen in a log:

```console
$ echo 'wifi key: 12345678' | sito learn --secret
What stands behind these names is a secret from now on:
  wifi key
Stored in .sito/always.txt.
```

**Read the list before you commit it.** It must only have names in it. Sito refuses what looks random and what stands in a value, but it can't know
what you call things. It also refuses names such as `value` or `id`, which stand in front of anything. If a new name finds more in the same project,
`sito learn` says where.

## What counts as the name

`door_code =` fits, however the name is written and whatever stands between it and the value:

```text title="names.txt"
DOOR_CODE=4711
{"prodDoorCode": "4711", "open": true}
open --door-code 4711 --now
const DOOR_CODE: &str = "4711";
<doorCode>4711</doorCode>
https://example.com/open?door_code=4711&now=1
- name: DOOR_CODE
  value: "4711"
```

```console
$ sito < names.txt
DOOR_CODE=[secret]
{"prodDoorCode": "[secret]", "open": true}
open --door-code [secret] --now
const DOOR_CODE: &str = "[secret]";
<doorCode>[secret]</doorCode>
https://example.com/open?door_code=[secret]&now=1
- name: DOOR_CODE
  value: "[secret]"
sito: replaced 1 secret
```

`outdoor_code` and `door_codes` are other names. What only says where the value comes from stays, such as `${DOOR_CODE}`, `os.environ["DOOR_CODE"]`,
`<your code>` or a type.

When you mask, sito also looks for variables with such a name in its environment. If `DOOR_CODE` is one of them and its value has at least 7
characters, it's taken out wherever it stands, even where no name is near:

```console
$ echo 'opened with swordfish' | DOOR_CODE=swordfish sito
opened with [secret]
sito: replaced 1 secret
```

## A list for all your projects

`.sito/always.txt` belongs to the current folder. Name another file in `SITO_ALWAYS`, and it counts everywhere, together with that one:

```sh
export SITO_ALWAYS=~/.sito-always.txt
```

A list can have up to 1,000 lines. Those that begin with `#` are comments. If a line makes no sense, `sito scan` stops and says which one it is, so
that a typing mistake doesn't look like a clean result. Masking leaves that line out and goes on.

## What it still misses

- **A value of one or two characters.**
- **A word without quotes and without a digit**, as in `password = swordfish`, when you scan. In code, that's usually the name of something else. In
  `PASSWORD=swordfish` and in a line of YAML it counts. When you mask, it always does.
- **A text with spaces and without a digit**, such as `"password": "correct horse battery"`, when you scan. Too often it's something that a program
  says to people. The same goes for everything that has the word `password` in it.
- **A value on the next line**, unless it's called `value`, as above.
