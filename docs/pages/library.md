# Rust library

Everything the program does is also a library. Add it to your `Cargo.toml`:

```toml
[dependencies]
sito = { git = "https://github.com/kamilrybacki/sito" }
```

It isn't on crates.io. For a fixed version, add `tag = "v1.4.0"`.

## Take secrets out

```rust
use sito::clean::Cleaner;

let mut cleaner = Cleaner::default();
let log = cleaner.clean("API_KEY=9fKq2LxT7vRb0WmZ3nYc", false);

assert_eq!(log, "API_KEY=[secret-781f]");
assert_eq!(cleaner.different(), 1);
```

Keep one `Cleaner` for a whole conversation or log. It remembers the secrets that it has seen, and finds them again where nothing
says what they are:

```rust
# use sito::clean::Cleaner;
let mut cleaner = Cleaner::default();
cleaner.clean("api_key=3f786850e387550fdab836ed7e6dc881", false);

let later = cleaner.clean("retrying with 3f786850e387550fdab836ed7e6dc881", false);
assert_eq!(later, "retrying with [secret-d7e2]");
```

If the text is inside of JSON, pass `true` as the second argument. Then `\n` counts as the end of a string and not as two of its
characters:

```rust
# use sito::clean::Cleaner;
let json = r#"{"stdout": "ok\nAPI_KEY=9fKq2LxT7vRb0WmZ3nYc\n"}"#;
let clean = Cleaner::default().clean(json, true);
assert_eq!(clean, r#"{"stdout": "ok\nAPI_KEY=[secret-781f]\n"}"#);
```

## Only find them

`find` returns where the secrets are. You decide how sure the network has to be: `CAREFUL` is for masking, and `SURE` is for
scanning.

```rust
use sito::always::Always;
use sito::clean::{SURE, find};
use sito::weights::Guesser;

let text = "id = 42\ntoken = \"9fKq2LxT7vRb0WmZ3nYc\"\n";
let found = find(text, false, SURE, &Guesser::default(), &Always::default());

assert_eq!(&text[found[0].clone()], "9fKq2LxT7vRb0WmZ3nYc");
```

## With names of your own

`Always` is the list of what is [always secret](always.md). `Always::default()` has the names that sito knows by itself, `Always::empty()` has none. `parse`
only has those in the text, and also returns which lines made no sense:

```rust
use sito::always::Always;
use sito::clean::{CAREFUL, Cleaner};
use sito::weights::Guesser;

let (list, wrong) = Always::parse("DOOR_CODE =\nacme_live_*\n");
assert!(wrong.is_empty());
let mut always = Always::default();
always.extend(list);

let mut cleaner = Cleaner::new(CAREFUL, Guesser::default(), always);
assert_eq!(cleaner.clean("door code: 4711", false), "door code: [secret]");
assert_eq!(cleaner.clean("DB_PASSWORD=kitten-7", false), "DB_PASSWORD=[secret]");
```

## With learned weights

`Guesser::load` reads what a repository [has learned](learning.md) and checks it. It returns `None` if the file only has weights for
another version of sito.

```rust,no_run
use std::path::Path;
use sito::always::Always;
use sito::clean::{CAREFUL, Cleaner};
use sito::weights::Guesser;

let learned = Guesser::load(Path::new(".sito/weights.bin"))?;
let (list, _) = Always::load(Path::new(".sito/always.txt"))?;
let mut always = Always::default();
always.extend(list);
let mut cleaner = Cleaner::new(CAREFUL, learned.unwrap_or_default(), always);
# Ok::<(), String>(())
```

## Look inside

This is what `sito` thinks about a single string, and why:

```rust
use sito::piece::{Look, pieces};
use sito::weights::Guesser;

let line = "clientSecret: q8Zt-4nVxR2_kLw7JpYd0sHb3MfGc5Ea";
let piece = &pieces(line, false)[0];
let look = Look::at(line, piece);

assert!(look.called_secret && look.assigned);
assert!(Guesser::default().chance(look) > 0.9);
```

`cargo doc --open` describes the rest. The library has no promise about its interface between versions yet, so pin one.
