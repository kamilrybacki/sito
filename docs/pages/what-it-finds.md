# What it finds

In [real projects](benchmark.md), masking finds 89% of random keys and tokens and 79% of short passwords. Read [what gets through](#what-gets-through) before you rely on it.

## Known formats

These are found by ordinary code, wherever they stand:

| From | What it begins with |
|---|---|
| 1Password | `ops_eyJ` |
| Adafruit | `aio_` |
| Adobe | `p8e-` |
| age | `AGE-SECRET-KEY-` |
| Alibaba Cloud | `LTAI` |
| Anthropic | `sk-ant-` |
| Apify | `apify_api_` |
| Atlassian and Bitbucket | `ATATT3`, `ATBB`, `BBDC-` |
| Authress | `authress_` |
| AWS | `AKIA`, `ASIA`, `ABSK` |
| Brevo | `xkeysib-` |
| Buildkite | `bkua_`, `bkpat_` |
| Cal.com | `cal_live_` |
| Cartesia | `sk_car_` |
| Cerebras | `csk-` |
| CircleCI | `CCIPAT_`, `CCIPRJ_` |
| Clojars | `CLOJARS_` |
| Cloudflare | `cfat_`, `cfk_`, `cfut_`, `cfoat_` |
| CockroachDB | `CCDB1_` |
| crates.io | `cio` |
| Databricks | `dapi` |
| Daytona | `dtn_` |
| Defined Networking | `dnkey-` |
| Deno | `ddp_`, `ddo_` |
| DigitalOcean | `dop_v1_`, `doo_v1_`, `dor_v1_`, `dos_v1_` |
| Discord | what stands at the end of `discord.com/api/webhooks/` or `discordapp.com/api/webhooks/` |
| Docker | `dckr_pat_`, `dckr_oat_`, `SWMKEY-1-`, `SWMTKN-1-` |
| Doppler | `dp.pt.`, `dp.st.`, `dp.ct.`, `dp.sa.`, `dp.scim.`, `dp.audit.` |
| Duffel | `duffel_live_`, `duffel_test_` |
| Dynatrace | `dt0c01.` |
| E2B | `e2b_` |
| EasyPost | `EZAK`, `EZTK` |
| Elastic | `essu_` |
| Figma | `figd_` |
| Firecrawl | `fc-` |
| Flutterwave | `FLWSECK-`, `FLWSECK_TEST-` |
| Fly.io | `fm1a_`, `fm1r_`, `fm2_`, `fo1_` |
| Frame.io | `fio-u-` |
| GitHub | `ghp_`, `gho_`, `ghu_`, `ghs_`, `ghr_`, `github_pat_` |
| GitLab | `glpat-`, `gldt-`, `glrt-`, `glrtr-`, `glcbt-`, `gljsrt-`, `glptt-`, `glft-`, `glimt-`, `glagent-`, `glwt-`, `glsoat-`, `glffct-`, `glhcat-`, `gloas-`, `GR1348941` |
| Google | `AIza`, `GOCSPX-`, `ya29.` |
| Grafana | `glsa_`, `glc_` |
| Groq | `gsk_` |
| HashiCorp Vault | `hvs.`, `hvb.`, `hvr.` |
| Heroku | `HRKU-AA` |
| Hugging Face | `hf_`, `api_org_` |
| Infracost | `ico-` |
| Intra 42 | `s-s4t2af-`, `s-s4t2ud-` |
| Ionic | `ion_` |
| JFrog | `AKCp` |
| Jina | `jina_` |
| Labelbox | `lbx_` |
| LangSmith | `lsv2_pt_`, `lsv2_sk_` |
| Lichess | `lip_` |
| Linear | `lin_api_` |
| LlamaCloud | `llx-` |
| MailerSend | `mlsn.` |
| Mailgun | `key-` and 32 hexadecimal digits |
| Mercury | `mercury_production_` |
| Mergify | `mergify_application_key_` |
| MongoDB | `mdb_sa_sk_` |
| NATS | `S` and 57 more characters in Base32. Public keys of NATS stay |
| Neon | `napi_` |
| New Relic | `NRAK-`, `NRII-` |
| Notion | `ntn_` |
| npm | `npm_` |
| NuGet | `oy2` |
| NVIDIA | `nvapi-` |
| Nylas | `nyk_` |
| OneSignal | `os_v2_app_`, `os_v2_org_` |
| OpenAI and others | `sk-`, `sk-proj-` |
| Packagist | `packagist_acs_`, `packagist_out_`, `packagist_ort_` |
| Perplexity | `pplx-` |
| Pinecone | `pcsk_` |
| Pinterest | `pina_` |
| PlanetScale | `pscale_oauth_`, `pscale_pw_`, `pscale_tkn_` |
| Polar | `polar_oat_`, `polar_pat_`, `polar_at_` |
| PostHog | `phx_` |
| Postman | `PMAK-`, `PMAT-` |
| Prefect | `pnu_`, `pnb_` |
| Pulumi | `pul-` |
| PyPI | `pypi-AgEI` |
| Ramp | `ramp_sec_` |
| Razorpay | `rzp_live_` |
| ReadMe | `rdme_` |
| Render | `rnd_` |
| Replicate | `r8_` |
| Resend | `re_` |
| Rootly | `rootly_` |
| RubyGems | `rubygems_` |
| Samsara | `samsara_api_` |
| Scalingo | `tk-us-` |
| SendGrid | `SG.` |
| Sentry | `sntrys_`, `sntryu_` |
| SettleMint | `sm_aat_`, `sm_pat_`, `sm_sat_` |
| Shippo | `shippo_live_`, `shippo_test_` |
| Shopify | `shpat_`, `shpss_`, `shpca_`, `shppa_` |
| Slack | `xoxb-`, `xoxp-`, `xoxa-`, `xoxr-`, `xoxs-`, `xapp-`, `xoxc-`, `xoxd-`, `xoxe-`, and what stands at the end of `hooks.slack.com/services/`, `hooks.slack.com/workflows/` or `hooks.slack.com/triggers/` |
| SonarQube | `squ_`, `sqp_`, `sqa_` |
| Sourcegraph | `sgp_` |
| Square | `sq0atp-`, `sq0csp-` |
| Stripe | `sk_live_`, `rk_live_`, `sk_test_`, `whsec_`, `rk_test_`, `sk_prod_`, `rk_prod_` |
| Supabase | `sb_secret_`, `sbp_` |
| Tailscale | `tskey-` |
| Tavily | `tvly-` |
| Telegram | a number, a colon and `AA`. The number stays |
| Together | `tgp_v1_` |
| Tuist | `tuist_` |
| Unkey | `unkey_` |
| UpCloud | `ucat_` |
| Val Town | `vtwn_` |
| Vercel | `vcp_`, `vci_`, `vca_`, `vcr_`, `vck_` |
| W&B | `wandb_v1_` |
| WakaTime | `waka_` |
| xAI | `xai-` |
| Xendit | `xnd_production_` |
| Zuplo | `zpka_` |
| web tokens | `eyJ` for JWT, `v2.local.`, `v2.public.`, `v4.local.`, `v4.public.` for PASETO |

What follows has to be long enough and to contain a digit, so `sk-learn-is-a-library` stays.

Most services say themselves how their keys begin. The others come from the rules of [gitleaks](https://github.com/gitleaks/gitleaks),
[betterleaks](https://github.com/betterleaks/betterleaks), [Nosey Parker](https://github.com/praetorian-inc/noseyparker) and
[Kingfisher](https://github.com/mongodb/kingfisher). Beginnings that also stand in ordinary code were left out, such as `ABIA` from AWS.

Five more things need no network:

- **Private keys**, from `-----BEGIN … PRIVATE KEY-----` to the end. Certificates and public keys stay.
- **Passwords in addresses**, such as `redis://:hunter2@cache`, from 3 characters. Placeholders like `${DB_PASSWORD}` and `***` stay.
- **Passwords in commands**, such as `curl -u app:hunter2`, from 3 characters. [Below](#commands) are the programs that sito knows.
- **What follows `Bearer` or `Basic`**, from 20 characters.
- **What stands behind a name for passwords or keys**, such as `DB_PASSWORD` or `api_key`, unless it's an example or a part of code.
  [Names that sito knows](always.md#names-that-sito-knows) has the list.

## Commands

On a command line, often only an option says that something is a password, and it means something else for each program: `-p` is a port for
`docker run` and a password for `docker login`. For these programs, sito knows where it stands:

| Program | Where the secret is |
|---|---|
| `curl` | `-u app:…`, `--user`, `-U`, `--proxy-user` |
| `http`, `https`, `xh`, `xhs`, `miniserve`, `chisel` | `--auth app:…`, and `-a` for all but the last |
| `ab`, `gotty`, `lftp` | `-A app:…` and `-P`, `-c app:…`, `-u app,…` |
| `ncftp`, `ncftpget`, `ncftpput`, `rdesktop`, `psexec`, `psexec64` | `-p …` |
| `xfreerdp`, `xfreerdp3`, `wlfreerdp` | `/p:…` |
| `smbclient`, `smbget`, `smbcacls`, `rpcclient`, `winexe` | `-U app%…` |
| `mysql`, `mysqladmin`, `mysqlbinlog`, `mysqlcheck`, `mysqldump`, `mysqlimport`, `mysqlpump`, `mysqlsh`, `mysqlshow`, `mysqlslap`, `mysql_upgrade`, `mariadb`, `mariadb-admin`, `mariadb-backup`, `mariadb-binlog`, `mariadb-check`, `mariadb-dump`, `mariadb-import`, `mariadb-show`, `mariadb-slap`, `mariadb-upgrade` | `-p…` without a space |
| `mycli`, `mongo`, `mongosh`, `mongodump`, `mongorestore`, `mongoexport`, `mongoimport`, `mongostat`, `mongotop`, `mongofiles`, `cqlsh`, `cypher-shell`, `beeline` | `-p …` |
| `redis-cli`, `redis-benchmark`, `valkey-cli`, `valkey-benchmark`, `keydb-cli` | `-a …` |
| `sqlcmd`, `bcp`, `osql`, `tsql`, `ipmitool`, `mosquitto_pub`, `mosquitto_sub`, `mosquitto_rr`, `zip`, `unzip` | `-P …` |
| `sqlplus`, `sqlldr`, `expdp`, `impdp` | `app/…@db` |
| `nodetool`, `neo4j-admin` | `-pw …`, `set-initial-password …` |
| `sshpass`, `ssh-keygen` | `-p …`, `-N …` and `-P …` |
| `ldapsearch`, `ldapadd`, `ldapmodify`, `ldapdelete`, `ldapwhoami`, `ldapcompare`, `ldapmodrdn`, `ldapexop`, `ldappasswd` | `-w …`, and `-a` and `-s` for the last |
| `snmpget`, `snmpgetnext`, `snmpwalk`, `snmpbulkget`, `snmpbulkwalk`, `snmpset`, `snmptable`, `snmptrap`, `snmpstatus` | `-c …`, `-A …`, `-X …` |
| `htpasswd`, `mosquitto_passwd` | the last argument, with `-b` |
| `rabbitmqctl`, `grafana`, `grafana-cli` | `add_user app …`, `change_password app …`, `admin reset-admin-password …` |
| `net` | `user app … /add` |
| `nmcli`, `wpa_passphrase` | `password …`, the second argument |
| `7z`, `7za`, `7zr`, `7zz`, `rar`, `unrar` | `-p…` without a space |
| `openssl` | `-pass pass:…`, `-passin`, `-passout`, `-k …`, `-hmac …` |
| `keytool`, `jarsigner` | `-storepass …`, `-keypass …` and the like |
| `security` on macOS | `unlock-keychain -p …`, `import -P …`, `set-key-partition-list -k …` |
| `docker`, `podman`, `nerdctl`, `helm`, `skopeo`, `buildah`, `crane`, `gcrane`, `oras`, `regctl`, `ko`, `apptainer`, `singularity`, `az`, `oc`, `cf`, `ibmcloud` | `login -p …` |
| `kubectl`, `oc`, `k` | `create secret … --from-literal=pin=…` |
| `vault`, `bao` | `login …`, `kv put path pin=…`, `kv patch` |
| `fly`, `flyctl`, `supabase`, `gh` | `secrets set PIN=…`, `secret set PIN --body …` |
| `aws`, `az` | `--secret-string …`, `keyvault secret set --value …` |
| `mc`, `mcli` | the last argument of `alias set` |
| `twine`, `poetry`, `uv` | `upload -p …`, `publish -p …` |
| `echo`, `printf`, `yes` | what goes through a `\|` to `sudo -S`, `chpasswd`, `--password-stdin`, `kinit` and the like |

It also works in quotes, as in `sh -c "mysql -p…"`, in lists such as `["redis-cli", "-a", "…"]`, and over several lines with a backslash at
the end. Examples and variables stay here, too:

```text title="history.txt"
curl -sSu app:tz4mnkw7 https://example.com
curl -u "$APP_USER:$APP_PASSWORD" https://example.com
docker run -p 8080:80 nginx
docker login -u app -p kw7tz4mn ghcr.io
mysql -u root -p shop
mysql -u root -pmn4tz7kw shop
```

```console
$ sito < history.txt
curl -sSu app:[secret] https://example.com
curl -u "$APP_USER:$APP_PASSWORD" https://example.com
docker run -p 8080:80 nginx
docker login -u app -p [secret] ghcr.io
mysql -u root -p shop
mysql -u root -p[secret] shop
sito: replaced 3 secrets
```

An option with a name, such as `--password …`, needs no list. The names [that sito knows](always.md#names-that-sito-knows) count for every program.

## Everything else

The [network](how-it-works.md#3-the-network) decides about other strings of 16 or more characters. What stands in front of a string matters
most. Here are 10,000 random strings of 32 characters for each case, and how many of them masking takes out:

| In front of the string | Letters and digits | Hexadecimal |
|---|---|---|
| `password:` | 100.0% | 100.0% |
| `TOKEN=` | 99.6% | 99.9% |
| `Authorization: Bearer` | 99.6% | 99.6% |
| `https://example.com/?token=` | 76.1% | 37.5% |
| `got` | 70.1% | 0.0% |
| `value:` | 0.7% | 0.0% |
| `id:` | 0.2% | 0.0% |
| `commit` | 0.5% | 0.0% |
| `sha256:` | 0.0% | 0.0% |

`password:` is one of the names that sito knows, so the network isn't even asked. Where it is, the length matters. This is behind `token=`:

| Length | Letters and digits | Hexadecimal |
|---|---|---|
| 16 | 92.9% | 94.5% |
| 20 | 96.9% | 97.9% |
| 24 | 98.3% | 99.2% |
| 32 | 99.6% | 99.8% |
| 40 | 99.9% | 99.9% |

Most of those it misses here have no digit or no letter by chance. Real keys and real lines are less regular, so for a fair
picture look at the [measurements](measurements.md) on real projects.

## What it leaves alone

Some strings look like secrets and are meant to be seen. Ordinary code recognizes them by their exact form:

| What | For example |
|---|---|
| Values that SOPS has encrypted | `ENC[AES256_GCM,data:…,iv:…,tag:…,type:str]` |
| Values in a SealedSecret of Kubernetes | `AgBy3i4O…`, from 700 characters |
| Public keys and certificates | `ssh-ed25519 AAAA…`, `ssh-rsa AAAA…`, `-----BEGIN CERTIFICATE-----` |
| Checksums | `sha256:9f86…`, `h1:…=` in a `go.sum`, `"tokenizer.json": "9f86…"` |
| Versions of Go | `v0.0.0-20240101120000-ab12cd34ef56` |
| Where a secret is | `shop/db#password`, `op://shop/db/password`, `existingSecret: shop-registry` |
| Pictures and fonts inside of a page | `data:image/png;base64,…` |
| Examples | `changeme`, `<your key>`, `https://user:password@example.com` |

The form has to be complete. `ENC[…]` without its other parts, or 64 digits behind `api.key`, are still reported.

## What gets through

- **A secret with a name that says nothing.** `value: 9fKq2LxT7vRb0WmZ3nYc` stays, as the table shows.
- **A short password without a name in front.** In `the password is hunter2`, nothing says where it begins.
- **An option of a program that sito doesn't know**, such as `backup -p hunter2`. It could be a port or a path.
- **A password that looks like an example.** `admin123`, `changeme` and `secret` stand in the documentation of half the world, so they stay. If one of
  them is real, change it, no matter what sito says.
- **A password of a single word in code**, such as `password = swordfish`. It could be the name of something else. In quotes, in `PASSWORD=swordfish`
  and in YAML it's found.
- **Strings without a digit**, or with nothing but digits, such as a PIN.
- **UUIDs**, unless they're called a key or a password, and identifiers such as `customer_3481935`.
- **Bare hexadecimal strings.** Without a name, a key can't be told from a commit.
- **Secrets inside of something else**: an image, an archive, a text in Base64.
- **A secret on two lines**, unless it's a private key.

```text title="missed.txt"
value: 9fKq2LxT7vRb0WmZ3nYc
the password is hunter2
password = swordfish
admin_password: admin123
door_code: 4711
```

```console
$ sito < missed.txt
value: 9fKq2LxT7vRb0WmZ3nYc
the password is hunter2
password = swordfish
admin_password: admin123
door_code: 4711
```

Most of this you can [point out](always.md), and then it's found:

```text title=".sito/always.txt"
door_code =
password =
```

```console
$ sito < missed.txt
value: 9fKq2LxT7vRb0WmZ3nYc
the password is hunter2
password = [secret]
admin_password: [secret]
door_code: [secret]
sito: replaced 3 secrets
```

Still, use it as a safety net and not as permission to put secrets into logs.
