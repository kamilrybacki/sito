# Reference

## Commands

| Command | What it does |
|---|---|
| `sito` | masks: copies stdin to stdout with names in place of secrets. See [Masking](masking.md) |
| `sito scan [path ...]` | scans: lists secrets in files, folders and commits. See [Files and commits](scan.md) |
| `sito hook` | masks for Claude Code: reads one call of a hook from stdin and answers it. See [Agents](agents.md) |
| `sito learn [path ...]` | learns from the comments `sito:allow` and `sito:secret`, and from a judge if there is one. See [Learning](learning.md) |
| `sito learn --secret` | learns that lines on stdin have a secret that was missed |
| `sito learn --harmless` | learns that lines on stdin have none |
| `sito help` | prints a summary |
| `sito --version` | prints the version |

## Options of `sito scan`

| Option | What it does |
|---|---|
| `--staged` | only added lines in the index of Git |
| `--since <commit>` | only lines that were added between a commit, branch or tag and `HEAD` |
| `--skip <path>` | leaves out a file or folder. Can be given more than once |
| `--careful` | reports from 0.25 instead of 0.5, as masking does |
| `--github` | also marks the lines in GitHub Actions |

`--staged` and `--since` don't go together. `sito learn` understands `--skip`, too.

## Environment

| Variable | What it does |
|---|---|
| `SITO_LEARNED_WEIGHTS_FILE` | a file with learned weights, for all commands but `sito learn`. If it's empty, only the weights in the program are used. If it isn't set, `sito scan` uses `.sito/weights.bin` |
| `SITO_ALWAYS_SECRET_FILE` | a file with what is [always secret](always.md). It counts together with `.sito/always.txt` |
| `SITO_BUILT_IN_SECRET_NAMES` | `off`, so that sito forgets [what passwords and keys are called](always.md#names-that-sito-knows). Your own list still counts |
| `SITO_JUDGE_URL` | a server with the chat API of OpenAI, for `sito learn` |
| `SITO_JUDGE_MODEL` | the name of its model |
| `SITO_JUDGE_API_KEY` | its key |

An empty `SITO_ALWAYS_SECRET_FILE`, `SITO_BUILT_IN_SECRET_NAMES` or `SITO_JUDGE_…` counts as not set. When it masks, sito also looks for [variables of your own](always.md#what-counts-as-the-name)
that have a name for secrets, such as `DB_PASSWORD`.

Up to version 1.4, four of them had shorter names. These still work. If both are set, the new one counts:

| New name | Old name |
|---|---|
| `SITO_LEARNED_WEIGHTS_FILE` | `SITO_WEIGHTS` |
| `SITO_ALWAYS_SECRET_FILE` | `SITO_ALWAYS` |
| `SITO_BUILT_IN_SECRET_NAMES` | `SITO_NAMES` |
| `SITO_JUDGE_API_KEY` | `SITO_JUDGE_KEY` |

## Exit codes

| Command | 0 | 1 | 2 |
|---|---|---|---|
| `sito` | done, with or without secrets | something went wrong | |
| `sito scan` | no secrets | at least one secret | it couldn't look |
| `sito hook` | fine, or an answer on stdout | something went wrong | the message was stopped, the reason is on stderr |
| `sito learn` | done, also if the old weights stay | something went wrong | |

## Comments

| In a line | What it does |
|---|---|
| `sito:allow` | keeps `sito scan` from reporting a secret that begins in this line. Masking ignores it |
| `sito:secret` | makes the value in this line a secret, for scanning and masking. In quotes it doesn't count. If both are there, this one wins |

## Hook

`sito hook` understands three events of [Claude Code](https://code.claude.com/docs/en/hooks). Everything else in the input is ignored.

| `hook_event_name` | It reads | It answers with |
|---|---|---|
| `PreToolUse` | `tool_name`, `tool_input.command` | `updatedInput`, for the tool `Bash` only |
| `PostToolUse` | `tool_response` | `updatedToolOutput` and `additionalContext`, if there was a secret |
| `UserPromptSubmit` | `prompt` | exit code 2 and a reason, if there was a secret |

## Files

| File | What's in it |
|---|---|
| `.sito/labels.csv` | what a repository has learned |
| `.sito/weights.bin` | the weights that follow from it |
| `.sito/always.txt` | what is always secret |

### `always.txt`

One entry per line, at most 1,000. Empty lines and those that begin with `#` don't count.

| Line | What it finds |
|---|---|
| `DOOR_CODE =` | the value behind this name. At least 3 letters or digits. Case, spaces, `_`, `-` and `.` make no difference, and something may stand in front, as in `PROD_DOOR_CODE` |
| `*DOOR_CODE =` | the same, also where no new word begins, as in `OUTDOORCODE` |
| `acme_live_*` | words that begin exactly like this, with at least 3 more characters |

### `labels.csv`

One line per string, with a header. The first three columns are:

| Column | Values |
|---|---|
| `secret` | `yes` or `no` |
| `source` | `person`, `comment` or `judge`. If they disagree, the one further left wins |
| `place` | file and line, or `stdin` |

The other 16 are the [numbers](how-it-works.md#3-the-network) that describe the string.

### `weights.bin`

| Bytes | What it is |
|---|---|
| 8 | `SITO-W01` |
| 4 | the length of the weights that follow, little end first |
| that many | the weights, in the format of Nemalite |

The last two can be repeated. So one file can have weights for several versions of sito, and each takes its own. If there are none for
its version, sito says so and uses the ones in the program.

## Limits

| What | How much |
|---|---|
| Length of a string that the network looks at | 16 to 512 characters |
| Text in front of it that counts | 45 bytes, in the same line |
| Password in an address | from 3 characters |
| Value behind a name for secrets | from 3 characters |
| Value of a variable with such a name | from 7 characters |
| Files in a folder | up to 5,000,000 bytes |
| Lines that masking waits for the end of a private key | 200 |
| Strings per run that a judge is asked about | 60 |
| Typical keys that learned weights have to find | 2,400, up to a tenth fewer of one shape than the weights in the program |
