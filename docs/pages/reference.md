# Reference

## Commands

| Command | What it does |
|---|---|
| `sito` | masks: copies stdin to stdout with names in place of secrets. See [Masking](masking.md) |
| `sito scan [path ...]` | scans: lists secrets in files, folders and commits. See [Files and commits](scan.md) |
| `sito hook` | masks for Claude Code: reads one call of a hook from stdin and answers it. See [Agents](agents.md) |
| `sito learn [path ...]` | learns from `sito:allow` comments, and from a judge if there is one. See [Learning](learning.md) |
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
| `SITO_WEIGHTS` | a file with learned weights, for all commands but `sito learn`. If it's empty, only the weights in the program are used. If it isn't set, `sito scan` uses `.sito/weights.bin` |
| `SITO_JUDGE_URL` | a server with the chat API of OpenAI, for `sito learn` |
| `SITO_JUDGE_MODEL` | the name of its model |
| `SITO_JUDGE_KEY` | its key |

An empty `SITO_JUDGE_…` counts as not set.

## Exit codes

| Command | 0 | 1 | 2 |
|---|---|---|---|
| `sito` | done, with or without secrets | something went wrong | |
| `sito scan` | no secrets | at least one secret | it couldn't look |
| `sito hook` | fine, or an answer on stdout | something went wrong | the message was stopped, the reason is on stderr |
| `sito learn` | done, also if the old weights stay | something went wrong | |

## Comment

`sito:allow` anywhere in a line keeps `sito scan` from reporting a secret that begins in this line. Masking ignores it.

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
| that many | the weights, in the format of Kintsugi |

The last two can be repeated. So one file can have weights for several versions of sito, and each takes its own. If there are none for
its version, sito says so and uses the ones in the program.

## Limits

| What | How much |
|---|---|
| Length of a string that the network looks at | 16 to 512 characters |
| Text in front of it that counts | 45 bytes, in the same line |
| Password in an address | from 3 characters |
| Files in a folder | up to 5,000,000 bytes |
| Lines that masking waits for the end of a private key | 200 |
| Strings per run that a judge is asked about | 60 |
| Typical keys that learned weights have to find | 2,400, up to a tenth fewer of one shape than the weights in the program |
