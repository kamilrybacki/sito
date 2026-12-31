//! Is a random string a secret?

use nemalite::domain::Activation;
use nemalite::law::{Law, at_least, at_most, is, is_not};
use nemalite::{EvalCase, Feature, FeatureDecode, FeatureEncode, nematic_fn};

use crate::piece::{Look, pieces};

impl FeatureEncode for Look {
    const FEATURES: &'static [Feature] = &[
        Feature::range("length", 16.0, 100.0),
        Feature::range("digits", 0.0, 1.0),
        Feature::range("capitals", 0.0, 1.0),
        Feature::flag("hex"),
        Feature::range("dashes", 0.0, 0.3),
        Feature::range("slashes", 0.0, 0.3),
        Feature::range("wordy", 0.0, 1.0),
        Feature::range("turns", 0.0, 1.0),
        Feature::range("variety", 0.0, 1.0),
        Feature::range("longest_word", 0.0, 20.0),
        Feature::range("steps", 0.0, 0.5),
        Feature::range("written", 0.0, 1.0),
        Feature::flag("called_secret"),
        Feature::flag("called_public"),
        Feature::flag("quoted"),
        Feature::flag("assigned"),
    ];

    fn write(&self, out: &mut [f32]) {
        out.copy_from_slice(&[
            self.length,
            self.digits,
            self.capitals,
            self.hex.into(),
            self.dashes,
            self.slashes,
            self.wordy,
            self.turns,
            self.variety,
            self.longest_word,
            self.steps,
            self.written,
            self.called_secret.into(),
            self.called_public.into(),
            self.quoted.into(),
            self.assigned.into(),
        ]);
    }
}

/// How sure the network is that the answer is yes, from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chance(pub f32);

impl FeatureEncode for Chance {
    const FEATURES: &'static [Feature] = &[Feature::flag("yes")];

    fn write(&self, out: &mut [f32]) {
        out[0] = self.0;
    }
}

impl FeatureDecode for Chance {
    const ACTIVATION: Activation = Activation::Sigmoid;

    fn read(out: &[f32]) -> Self {
        Self(out[0])
    }
}

#[nematic_fn(
    behavior = "Whether a string in source code, a log or a config file is a secret, such as a key, \
                a token or a generated password. Checksums, commit hashes, identifiers, names and \
                addresses are not.",
    eval_suite = [secrets, look_alikes],
    always = [names_are_no_secrets, a_random_key_is_a_secret],
    hidden = 16
)]
pub fn is_secret(look: Look) -> Chance;

/// Otherwise it could black out ordinary code.
fn names_are_no_secrets() -> Law<Chance> {
    Law::when(at_least("wordy", 0.8))
        .and(at_most("digits", 0.1))
        .and(at_least("longest_word", 6.0))
        .and(at_most("turns", 0.3))
        .and(at_most("steps", 0.2))
        .and(at_least("written", 0.6))
        .and(at_most("slashes", 0.0))
        .and(at_most("length", 64.0))
        .and(is_not("hex"))
        .and(is_not("called_secret"))
        .returns(Chance(0.0))
}

/// The case this program is for: a name that says key or token, followed by noise.
fn a_random_key_is_a_secret() -> Law<Chance> {
    Law::when(is("called_secret"))
        .and(is_not("called_public"))
        .and(is("assigned"))
        .and(is_not("hex"))
        .and(at_least("length", 24.0))
        .and(at_most("length", 64.0))
        .and(at_least("digits", 0.1))
        .and(at_most("digits", 0.4))
        .and(at_least("capitals", 0.1))
        .and(at_most("capitals", 0.6))
        .and(at_most("wordy", 0.2))
        .and(at_least("turns", 0.5))
        .and(at_most("turns", 0.8))
        .and(at_most("longest_word", 5.0))
        .and(at_least("variety", 0.6))
        .and(at_most("steps", 0.15))
        .and(at_most("written", 0.3))
        .and(at_most("dashes", 0.0))
        .and(at_most("slashes", 0.0))
        .returns(Chance(1.0))
}

fn cases(lines: &[&str], secret: bool) -> Vec<EvalCase<Look, Chance>> {
    let case = |line: &&str| {
        let found = pieces(line, false);
        let piece = found.first().expect("every line has a piece to look at");
        EvalCase::new(Look::at(line, piece), Chance(secret.into()))
    };
    lines.iter().map(case).collect()
}

/// All of these are made up.
fn secrets() -> Vec<EvalCase<Look, Chance>> {
    cases(
        &[
            "API_KEY=9fKq2LxT7vRb0WmZ3nYc",
            "  \"clientSecret\": \"q8Zt-4nVxR2_kLw7JpYd0sHb3MfGc5Ea\",",
            "Authorization: Bearer 7c1e5b0d9a3f4826be71d05c94f3a8e2",
            "db_password = \"x7Kq9mPz2Wv4Tn8R\"",
            "AZURE_STORAGE_KEY: 'kP3+vR8xW1mZq7Ty/N5bJc0LhGf2sDe9UaXi4oBrKtE6wMnQ=='",
        ],
        true,
    )
}

fn look_alikes() -> Vec<EvalCase<Look, Chance>> {
    cases(
        &[
            "from 3f786850e387550fdab836ed7e6dc881de23001b to main",
            "use crate::adapters::openai_chat_completions_v1_client;",
            "  /usr/lib/x86_64-linux-gnu/libstdc++6-13-dev",
            "started worker-node-europe-west-12 in 35 ms",
            "let test_that_keys_expire_after_30_days = true;",
        ],
        false,
    )
}
