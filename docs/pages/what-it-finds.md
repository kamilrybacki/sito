# What it finds

In [real projects](benchmark.md), masking finds 88% of random keys and tokens, but only 11% of short passwords, unless you
[tell it what they're called](always.md). Read [what gets through](#what-gets-through) before you rely on it.

## Known formats

These are found by ordinary code, wherever they stand:

| From | What it begins with |
|---|---|
| Anthropic | `sk-ant-` |
| AWS | `AKIA`, `ASIA` |
| Brevo | `xkeysib-` |
| crates.io | `cio` |
| Databricks | `dapi` |
| DigitalOcean | `dop_v1_`, `doo_v1_` |
| Docker Hub | `dckr_pat_` |
| Figma | `figd_` |
| GitHub | `ghp_`, `gho_`, `ghu_`, `ghs_`, `ghr_`, `github_pat_` |
| GitLab | `glpat-`, `gldt-`, `glrt-` |
| Google | `AIza`, `GOCSPX-` |
| Grafana | `glsa_` |
| Groq | `gsk_` |
| HashiCorp Vault | `hvs.`, `hvb.` |
| Hugging Face | `hf_` |
| Linear | `lin_api_` |
| Mailgun | `key-` and 32 hexadecimal digits |
| NATS | `S` and 57 more characters in Base32. Public keys of NATS stay |
| Notion | `ntn_` |
| npm | `npm_` |
| OpenAI and others | `sk-`, `sk-proj-` |
| Pulumi | `pul-` |
| PyPI | `pypi-AgEI` |
| Replicate | `r8_` |
| RubyGems | `rubygems_` |
| SendGrid | `SG.` |
| Sentry | `sntrys_` |
| Shopify | `shpat_`, `shpss_` |
| Slack | `xoxb-`, `xoxp-`, `xoxa-`, `xoxr-`, `xoxs-`, `xapp-` |
| Stripe | `sk_live_`, `rk_live_`, `sk_test_`, `whsec_` |
| Tailscale | `tskey-` |
| age | `AGE-SECRET-KEY-` |
| web tokens | `eyJ` for JWT, `v2.local.`, `v2.public.`, `v4.local.`, `v4.public.` for PASETO |

What follows has to be long enough and to contain a digit, so `sk-learn-is-a-library` stays.

Three more things need no network:

- **Private keys**, from `-----BEGIN … PRIVATE KEY-----` to the end. Certificates and public keys stay.
- **Passwords in addresses**, such as `redis://:hunter2@cache`, from 3 characters. Placeholders like `${DB_PASSWORD}` and `***` stay.
- **What follows `Bearer` or `Basic`**, from 20 characters.

## Everything else

The [network](how-it-works.md#3-the-network) decides about other strings of 16 or more characters. What stands in front of a string matters
most. Here are 10,000 random strings of 32 characters for each case, and how many of them masking takes out:

| In front of the string | Letters and digits | Hexadecimal |
|---|---|---|
| `password:` | 99.6% | 99.8% |
| `TOKEN=` | 99.6% | 99.9% |
| `Authorization: Bearer` | 99.6% | 99.6% |
| `https://example.com/?token=` | 76.1% | 37.5% |
| `got` | 70.1% | 0.0% |
| `value:` | 0.7% | 0.0% |
| `id:` | 0.2% | 0.0% |
| `commit` | 0.5% | 0.0% |
| `sha256:` | 0.0% | 0.0% |

And this is how much the length matters, behind `api_key=`:

| Length | Letters and digits | Hexadecimal |
|---|---|---|
| 16 | 92.9% | 94.5% |
| 20 | 96.9% | 97.9% |
| 24 | 98.3% | 99.2% |
| 32 | 99.6% | 99.8% |
| 40 | 99.9% | 99.9% |

Most of those it misses here have no digit or no letter by chance. Real keys and real lines are less regular, so for a fair
picture look at the [measurements](measurements.md) on real projects.

## What gets through

- **A secret with a name that says nothing.** `value: 9fKq2LxT7vRb0WmZ3nYc` stays, as the table shows.
- **Passwords outside of addresses that are short or made of words.** `hunter2` looks like any other word, and
  `correct-horse-battery-staple` like any other name.
- **Strings without a digit**, or with nothing but digits, such as a PIN.
- **UUIDs**, even though some services use them as keys, and identifiers such as `customer_3481935`.
- **Bare hexadecimal strings.** Without a name, a key can't be told from a commit.
- **Secrets inside of something else**: an image, an archive, a text in Base64.
- **A secret on two lines**, unless it's a private key.

```text title="missed.txt"
value: 9fKq2LxT7vRb0WmZ3nYc
password = hunter2
password: correct-horse-battery-staple
api_key: 6f9619ff-8b86-d011-b42d-00c04fc964ff
```

```console
$ sito < missed.txt
value: 9fKq2LxT7vRb0WmZ3nYc
password = hunter2
password: correct-horse-battery-staple
api_key: 6f9619ff-8b86-d011-b42d-00c04fc964ff
```

All of this you can [point out](always.md), and then it's found. Four names in a file are enough for most passwords:

```text title=".sito/always.txt"
password =
passwd =
pwd =
passphrase =
```

```console
$ sito < missed.txt
value: 9fKq2LxT7vRb0WmZ3nYc
password = [secret]
password: [secret-6c12]
api_key: 6f9619ff-8b86-d011-b42d-00c04fc964ff
sito: replaced 2 secrets
```

Still, use it as a safety net and not as permission to put secrets into logs.
