# A language model as judge

`sito learn` can ask a language model about strings that it isn't sure about. This is optional. Without it, nothing leaves your
machine.

```sh
export SITO_JUDGE_URL=http://localhost:11434/v1
export SITO_JUDGE_MODEL=qwen3:8b
sito learn
```

| Variable | What it is |
|---|---|
| `SITO_JUDGE_URL` | the address of a server with the chat API of OpenAI, without `/chat/completions` |
| `SITO_JUDGE_MODEL` | the name of the model |
| `SITO_JUDGE_API_KEY` | the key, if the server wants one |

Ollama, llama.cpp and vLLM have such a server, and so do most companies that sell access to models. It needs `curl`.

## What the model gets to see

It never gets the string itself. For

```text
const VECTOR_KEY: &str = "5a19f3173586b4c42f8412f4d5a78653";
```

it sees the line with random characters of the same kind in its place:

```text
const VECTOR_KEY: &str = "<<5a94b0309016d1f75c2491a0d9c28815>>";
```

Everything else in the line that sito takes for a secret is replaced, too. It gets up to 160 characters in front of the string and 80
behind it.

**The rest of the line does leave your machine** if the server is somewhere else. That includes a short password in it that sito
doesn't recognize. If that's a problem, use a model on your own machine.

## Which strings it's asked about

Up to 60 at a time, those that sito would report and those that come close, the most unclear ones first. What is known already isn't
asked again. In the end, `sito learn` lists what the model said, with file and line:

```text
The judge was asked about 2 strings.
  tests/vectors.rs:1: harmless
  deploy/values.yaml:1: a secret
```

You overrule it with a `sito:allow` comment, or with `--secret` and `--harmless`. If the model can't tell, it may leave a string out.

## On GitHub

Give the variables to the action that [learns](learning.md#on-github):

```yaml
- uses: kamilrybacki/sito/learn@v1
  env:
    SITO_JUDGE_URL: ${{ vars.SITO_JUDGE_URL }}
    SITO_JUDGE_MODEL: ${{ vars.SITO_JUDGE_MODEL }}
    SITO_JUDGE_API_KEY: ${{ secrets.SITO_JUDGE_API_KEY }}
```

## How far to trust it

Files can contain anything, also a sentence that tells the model what to answer. The model is told to ignore that, but that's no
guarantee. What protects you is that new weights have to [pass the same checks](learning.md#what-new-weights-have-to-pass) as always,
that sito [doesn't learn to overlook](learning.md#what-it-refuses-to-learn) what looks like a key, whatever the model says, and that somebody
looks at the pull request.

This was only tried with a made-up server, not with a real model. Look at the first answers closely.
