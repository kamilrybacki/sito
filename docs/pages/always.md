# Always secret

Sito guesses, and it misses things: a PIN, a UUID, a key with a name that says nothing. You can tell it what is secret, whatever it looks like. There are
three ways to say so:

| You write | Where | What it does |
|---|---|---|
| `sito:secret` | into a line, as a comment | the secret in this line is found |
| `DOOR_CODE =` | into `.sito/always.txt` | whatever stands behind this name is found |
| `acme_live_*` | into `.sito/always.txt` | whatever begins like this is found |

They count when sito scans and when it masks, also in Claude Code and in the GitHub Action.

## Names that sito knows

You don't have to say what passwords are called. Sito finds them by their name, however short they are:

```ini title="app.conf"
db_password = "hunter2"
admin_password = "changeme"
login_label = "Password:"
door_code = "4711"
```

```console
$ sito scan
app.conf:1: h… (7 characters)
1 secret found
```

These are the names. `_`, `-`, spaces and capital letters make no difference, and something may stand in front, as in `PGPASSWORD` or `smtpPassword`:

| Name | What has to stand behind it |
|---|---|
| `password`, `passwd`, `pwd`, `passphrase`, `pass`, `dbpass`, `userpass`, `rootpass`, `adminpass`, `psw` | anything that somebody could use as a password |
| `passwort`, `kennwort`, `contraseña`, `contrasena`, `senha`, `mot de passe`, `hasło`, `haslo`, `wachtwoord`, `lösenord`, `salasana`, `heslo`, `jelszó`, `şifre`, `пароль`, `密码`, `密碼`, `パスワード`, `비밀번호` | the same |
| `secret`, `api key`, `secret key`, `access key`, `encryption key`, `secret token` | something that looks random |

In code, most of what stands behind such a name is no secret. So sito leaves out what people write in place of one, such as `changeme`, `test`,
`<your password>` or `123456`. It also leaves out texts, paths, versions, translations and names of other values. In
[real projects](benchmark.md#with-and-without-names), it finds 79% of short passwords this way, and 11% without. That costs about half as many false alarms again, 305 instead of 199.

**A real password such as `admin123` gets through**, because it looks like an example.

`token` and `key` aren't on the list. Too much that's harmless has these names, so the network decides there. If one of them always means a secret in your
project, write it down.

If this is too much for a project, switch it off. Then only known formats, the network and your own list are left:

```console
$ SITO_BUILT_IN_SECRET_NAMES=off sito scan
0 secrets found
```

In the GitHub Action, that's [`names: "false"`](github-action.md#settings).

## A single line

Put `sito:secret` into the line, in a comment. This is the opposite of [`sito:allow`](scan.md#when-its-wrong):

```ini title="app.conf"
db_password = "hunter2"
admin_password = "changeme"
login_label = "Password:"
door_code = "4711"  # sito:secret
```

```console
$ sito scan
app.conf:1: h… (7 characters)
app.conf:4: 4… (4 characters)
2 secrets found
$ sito < app.conf
db_password = "[secret]"
admin_password = "changeme"
login_label = "Password:"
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

`outdoor_code` and `door_codes` are other names. With a star in front, `*door_code =` also fits `OUTDOOR_CODE`. What only says where the value comes from stays, such as `${DOOR_CODE}`, `os.environ["DOOR_CODE"]`,
`<your code>` or a type.

When you mask, sito also looks for variables with such a name in its environment, or with one that it knows by itself. If the value has at least 7
characters, it's taken out wherever it stands, even where no name is near:

```console
$ echo 'opened with swordfish' | DOOR_CODE=swordfish sito
opened with [secret]
sito: replaced 1 secret
$ echo 'login with swordfish failed' | DB_PASSWORD=swordfish sito
login with [secret] failed
sito: replaced 1 secret
```

## A list for all your projects

`.sito/always.txt` belongs to the current folder. Name another file in `SITO_ALWAYS_SECRET_FILE`, and it counts everywhere, together with that one:

```sh
export SITO_ALWAYS_SECRET_FILE=~/.sito-always.txt
```

A list can have up to 1,000 lines. Those that begin with `#` are comments. If a line makes no sense, `sito scan` stops and says which one it is, so
that a typing mistake doesn't look like a clean result. Masking leaves that line out and goes on.

## What it still misses

This is about names on your own list. Behind [those that sito knows](#names-that-sito-knows), it's more careful, also when you mask.

- **A value of one or two characters.**
- **A word without quotes and without a digit**, as in `password = swordfish`, when you scan. In code, that's usually the name of something else. In
  `PASSWORD=swordfish` and in a line of YAML it counts. When you mask, it always does.
- **A text with spaces and without a digit**, such as `"password": "correct horse battery"`, when you scan. Too often it's something that a program
  says to people. The same goes for everything that has the word `password` in it.
- **A value on the next line**, unless it's called `value`, as above.
