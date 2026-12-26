# Agents

An agent that runs `cat .env` or reads a log sends the result to a model. Sito can [mask](masking.md) the secrets in it first, without anybody
having to think of it. In Claude Code, that's done with hooks.

## Claude Code

[Install sito](quickstart.md#install) and put this into `~/.claude/settings.json`:

```json title="settings.json"
{
  "hooks": {
    "PreToolUse": [{
      "matcher": "*",
      "hooks": [
        { "type": "command", "command": "sito hook", "onFailure": "block" }
      ]
    }],
    "PostToolUse": [{
      "matcher": "*",
      "hooks": [{ "type": "command", "command": "sito hook" }]
    }],
    "UserPromptSubmit": [{
      "hooks": [
        { "type": "command", "command": "sito hook", "onFailure": "block" }
      ]
    }]
  },
  "permissions": {
    "deny": ["Read(**/.env)", "Read(**/.env.*)"]
  }
}
```

If the file has other settings already, add these to them. `onFailure` needs Claude Code 2.1.295 or newer.

| Part | What it does |
|---|---|
| `PostToolUse` | replaces secrets in what tools return: files, search results, web pages, answers of MCP servers |
| `PreToolUse` | does the same for the output of commands that fail, and stops tools if sito can't run |
| `UserPromptSubmit` | stops a message of yours that has a secret in it, and says so |
| `deny` | keeps files out that you mention with `@`, because [they don't go through hooks](#files-that-you-mention) |

A call takes about 2 milliseconds.

### Try it

Don't rely on it before you have seen it work. Put a made-up key into a file and start Claude Code next to it:

```sh
mkdir try-sito && cd try-sito
echo 'API_KEY=9fKq2LxT7vRb0WmZ3nYc' > settings.txt
claude
```

Ask it: *Run `cat settings.txt; false` and tell me exactly what it prints.* It should tell you about `[secret-781f]`, although the
command has failed. Then send the message `Is API_KEY=9fKq2LxT7vRb0WmZ3nYc valid?`. It should be stopped.

### What the model sees

This is what Claude Code sends to sito after `cat .env`, shortened, and what it gets back:

```json title="call.json"
{ "hook_event_name": "PostToolUse", "tool_name": "Bash", "tool_response": { "stdout": "API_KEY=9fKq2LxT7vRb0WmZ3nYc" } }
```

```console
$ sito hook < call.json
{"hookSpecificOutput":{"hookEventName":"PostToolUse","updatedToolOutput":{ "stdout": "API_KEY=[secret-781f]" },"additionalContext":"sito replaced 1 secret with placeholders like [secret-1a2b]. Don't try to read them another way."}}
```

The agent can still work with the key. A program that it starts reads `.env` as before. Only the text that goes to the model is
different.

### Commands that fail

Claude Code lets a hook replace the output of tools that succeed, but not of those that fail. A test that prints a password and then
fails would get through. That's why the hook for `PreToolUse` changes the command before it runs, so that its output goes through
sito whatever happens. The exit code and the current folder stay as they would be, in Bash and in Zsh.

This has a price. Claude Code compares its permission rules with the changed command. A rule like `Bash(npm test)` no longer fits, so
it asks more often, and with `claude -p` it refuses. A rule for all of `Bash` still works. If your rules matter more to you
than this gap, change the matcher from `*` to everything but Bash:

```json
"PreToolUse": [{
  "matcher": "Read|Edit|Write|Grep|Glob|WebFetch|mcp__.*",
  "hooks": [
    { "type": "command", "command": "sito hook", "onFailure": "block" }
  ]
}]
```

### If sito can't run

Without `onFailure`, Claude Code goes on when a hook fails, for example because the program isn't installed. Then nothing is filtered,
and you may not notice. With `"onFailure": "block"`, your message and all tools are stopped instead, and the error says why.

It has no use for `PostToolUse`. At that point the tool has already run, and its result goes to the model anyway.

### Files that you mention

When you write `@.env` in a message, Claude Code reads the file by itself and adds it to the message. No hook gets to see it. The
rules under `deny` keep such files out. Add a line for each kind of file that holds secrets where you work, for example
`"Read(**/*.pem)"` or `"Read(~/.aws/credentials)"`.

### For a whole team

The same settings work in `.claude/settings.json` in a repository. Everybody then needs sito, because with `onFailure` nothing works
without it. Say so in your README.

### Secrets that sito doesn't know

Passwords and keys are found [by their name](always.md#names-that-sito-knows), and the values of variables such as `DB_PASSWORD` wherever they stand. A PIN or a door
code looks like any other number. Write down what yours are called, in `.sito/always.txt` of the project. For all projects at once, write
them into another file and name it in `SITO_ALWAYS_SECRET_FILE` where you start Claude Code.

## Other agents

If an agent has hooks that can change the output of a tool, but in another format, write a small script around
`sito`. If it has none, there are two ways that always work:

- Let it run commands through a script of yours that ends with `2>&1 | sito`.
- Put `| sito` where text leaves your machine, for example between a log and the program that asks the model.

If you write the agent yourself in Rust, [call sito directly](library.md).

## It's no lock

An agent can still use a secret without printing it, and it can encode one so that sito doesn't recognize it. Sito protects you
from accidents. It doesn't stop an agent that wants to get around it. For that, don't give it the secret in the first place.
