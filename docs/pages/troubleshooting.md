# Troubleshooting

## Nothing is masked

- **The output goes to stderr.** `program | sito` only sees stdout. Use `program 2>&1 | sito`.
- **The name says nothing.** `value: 9fKq…` stays, `api_key: 9fKq…` goes. See
  [what gets through](what-it-finds.md#what-gets-through).
- **It's shorter than 16 characters**, or has no digit, and the name isn't one [that sito knows](always.md#names-that-sito-knows).
- **It looks like an example**, such as `changeme` or `admin123`.
- **It's a UUID**, or a hexadecimal string without a name.

In all of these cases, you can write down what is [always secret](always.md).

The sieve on the [website](https://kamilrybacki.github.io/sito/) shows for each string why it stays.

## Too much is masked or reported

For `sito scan`, put `sito:allow` into the line and [let it learn](learning.md). If you use `--careful`, leave it out.

For masking, [learn from the string](learning.md#from-your-own-examples) with `--harmless` and name the file in
`SITO_LEARNED_WEIGHTS_FILE`.

If it stands behind a name such as `password` or `api_key`, learning doesn't help, because the network isn't asked. `sito learn` says so. Keep the
comment in the line, or [switch the names off](always.md#names-that-sito-knows).

## The hook does nothing

1. Is sito where Claude Code can find it? Run `which sito`. If only your own shell knows the folder, write the whole path into the
   settings: `"command": "/home/me/.cargo/bin/sito hook"`.
2. Does it answer? This should print a line with `[secret-781f]`:

   ```sh
   echo '{"hook_event_name":"PostToolUse","tool_response":"API_KEY=9fKq2LxT7vRb0WmZ3nYc"}' | sito hook
   ```

3. Does Claude Code know it? `/hooks` lists what it has read from your settings.

With [`onFailure`](agents.md#if-sito-cant-run), you notice at once when something is missing.

## The agent asks for permission more often

That's the price of the hook for `PreToolUse`. [Commands that fail](agents.md#commands-that-fail) says why, and how to do without it.

## The action scans everything

It says so in a notice if it can't fetch the commit that it compares with. That happens after a force push, when the old commit is gone,
and if the checkout has no rights to fetch, for example with `persist-credentials: false` in a private repository. A schedule
and a start by hand always scan everything.

## The action doesn't open a pull request

It has pushed the branch, and the summary of the job has a link. To let it open the pull request itself, turn on *Allow GitHub Actions to
create and approve pull requests*. See [Learning on GitHub](learning.md#on-github).

## Messages

| Message | What to do |
|---|---|
| `… has no weights that this version can use. Run sito learn again.` | They are from another version, or [from before 1.2](learning.md#what-it-refuses-to-learn) and overlook real keys. The labels still fit, so `sito learn` makes new ones |
| `it was written by another version of sito, delete it to start over` | The numbers that describe a string have changed, so old labels can't be used. Delete `.sito/labels.csv` |
| `line 12 makes no sense` | Somebody has edited `.sito/labels.csv`. Correct the line or delete it |
| `these weights can't be trusted: …` | The file makes sito miss things that it must not miss. Delete it, and find out where it comes from |
| `this isn't a file with weights of sito` | `SITO_LEARNED_WEIGHTS_FILE` names something else |
| `.sito/always.txt: line 3 makes no sense. …` | A name ends with `=`, the beginning of a key with `*`. If it's a secret, take it out, it doesn't belong there |
| `` `value` can stand in front of anything … `` | A name like this would find half of your project. Use one that says more, or leave the comment in the line |
| `the file is cut off` | `.sito/weights.bin` is damaged. Take it from Git again, or delete it and run `sito learn` |
| `there is nothing to learn from in these lines` | The string is too short, has no digit, or has a known format, and there's no name in front of it. See [what it can't learn](learning.md#what-it-cant-learn) |
| `… behind a name for secrets, where the network isn't asked` | Weights change nothing about these. Keep `sito:allow` in the line |
| `SITO_BUILT_IN_SECRET_NAMES can only be off` | Any other value stops a scan. Masking goes on with the names |
| `… of them can't be told from a random key` | These strings look like real keys, so sito [doesn't learn them](learning.md#what-it-refuses-to-learn). Keep the comments |
| `The old weights stay: …` | Your lessons contradict each other or what sito knows. Look for a wrong line in `.sito/labels.csv` |
| `SITO_JUDGE_URL needs SITO_JUDGE_MODEL, too` | Set both or none |
| `the judge can't be reached: …` | The address is wrong, or the server isn't running. The rest is what `curl` says |
| `the judge didn't answer with the JSON it was asked for` | The model is too small for this, or it talks too much. Try another one |
| `fatal: bad revision 'main'` | Git doesn't have what you gave to `--since`. Fetch it first |

## Something else

Open an [issue](https://github.com/kamilrybacki/sito/issues) with the version from `sito --version` and what you ran. Don't put a real secret
into it. A made-up one of the same shape is enough.
