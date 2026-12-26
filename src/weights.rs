//! Weights that somebody has trained for a repository, in one binary file.
//!
//! The file starts with `SITO-W01`. Then, as often as needed, come the length of a set of weights as four
//! bytes, little end first, and the weights in the format of Kintsugi. Each set knows which network it
//! is for. So one file can hold weights for several versions of sito, or for more networks later on.

use std::fs;
use std::path::Path;

use compiler::adapters::{BoundProver, LocalEvalRunner};
use compiler::domain::Task;
use compiler::ports::{EvalRunner, LawProver, Verdict};
use kintsugi::WeightArtifact;
use kintsugi::encoding::{FeatureEncode, encode};

use crate::guess::is_secret;
use crate::piece::Look;
use crate::typical::Typical;

/// The first bytes of the file. The number at the end changes when the format does.
const MAGIC: &[u8; 8] = b"SITO-W01";

/// Asks the network, with the weights that came with the program or with others.
#[derive(Debug, Default)]
pub struct Guesser {
    learned: Option<WeightArtifact>,
}

impl Guesser {
    /// Uses these weights without a check. [`load`](Self::load) is for those from a file.
    pub fn with(weights: WeightArtifact) -> Self {
        Self {
            learned: Some(weights),
        }
    }

    /// Reads weights from a file. `None` if there are none that this version can use: they are for another
    /// one, or they overlook [`Typical`] keys, which was possible before 1.2. The weights in the program do
    /// better then.
    ///
    /// Nobody can see from the outside what weights do, so they have to pass all cases and keep all laws
    /// again before they are used.
    pub fn load(file: &Path) -> Result<Option<Self>, String> {
        let bytes = fs::read(file).map_err(|error| error.to_string())?;
        let task = task();
        let mut all = unpack(&bytes)?.into_iter();
        let Some(weights) = all.find(|weights| weights.belongs_to(&task.spec)) else {
            return Ok(None);
        };
        match shortcoming(&task, &weights) {
            Some(why) => Err(format!("these weights can't be trusted: {why}")),
            None if !Typical::default().overlooked(&weights).is_empty() => Ok(None),
            None => Ok(Some(Self::with(weights))),
        }
    }

    /// How sure the network is that this is a secret, from 0 to 1.
    pub fn chance(&self, look: Look) -> f32 {
        let Some(weights) = &self.learned else {
            return is_secret(look).0;
        };
        let mut input = [0.0; Look::FEATURES.len()];
        encode(&look, &mut input);
        let (mut hidden, mut output) = (vec![0.0; weights.shape.hidden], [0.0]);
        weights.network().forward(&input, &mut hidden, &mut output);
        output[0]
    }
}

/// What the network is for, with the cases and laws that all weights have to pass.
pub fn task() -> Task {
    let declared = is_secret::unfreeze().task();
    Task::new(declared.spec, declared.eval_suite, declared.laws)
        .expect("sito's own cases are sound")
}

/// What weights get wrong that they must not get wrong, if anything.
fn shortcoming(task: &Task, weights: &WeightArtifact) -> Option<String> {
    let report = LocalEvalRunner::default().evaluate(&task.spec, weights, &task.suite);
    if !report.is_perfect() {
        let (failed, all) = (report.failures.len(), report.cases);
        return Some(format!("{failed} of {all} cases fail"));
    }
    let prover = BoundProver::default();
    let broken = task
        .laws()
        .iter()
        .find(|(law, region)| prover.prove(&task.spec, weights, law, region) != Verdict::Proven);
    broken.map(|(law, _)| format!("`{law}` doesn't hold"))
}

/// Puts weights into one file.
pub fn pack<'a>(all: impl IntoIterator<Item = &'a WeightArtifact>) -> Vec<u8> {
    let mut bytes = MAGIC.to_vec();
    for weights in all {
        let weights = weights.to_bytes();
        bytes.extend((weights.len() as u32).to_le_bytes());
        bytes.extend(weights);
    }
    bytes
}

/// Takes weights out of a file again.
pub fn unpack(bytes: &[u8]) -> Result<Vec<WeightArtifact>, String> {
    let mut rest = bytes
        .strip_prefix(MAGIC)
        .ok_or("this isn't a file with weights of sito")?;
    let mut all = Vec::new();
    while !rest.is_empty() {
        let (length, after) = rest.split_first_chunk::<4>().ok_or("the file is cut off")?;
        let length = u32::from_le_bytes(*length) as usize;
        let (weights, after) = after
            .split_at_checked(length)
            .ok_or("the file is cut off")?;
        all.push(WeightArtifact::from_bytes(weights).map_err(|error| error.to_string())?);
        rest = after;
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some_weights() -> WeightArtifact {
        WeightArtifact::zeroed(&task().spec)
    }

    #[test]
    fn a_file_can_hold_several_weights() {
        let mut other = some_weights();
        other.params[0] = 1.5;
        let all = [some_weights(), other];
        assert_eq!(unpack(&pack(&all)).unwrap(), all);
        assert_eq!(unpack(&pack([])).unwrap(), []);
    }

    #[test]
    fn damaged_files_are_refused() {
        let good = pack([&some_weights()]);
        assert!(unpack(b"something else").is_err());
        for length in MAGIC.len() + 1..good.len() {
            assert!(unpack(&good[..length]).is_err(), "{length}");
        }
    }

    #[test]
    fn weights_that_let_secrets_through_are_not_loaded() {
        // Someone could try to slip in a network that never finds anything.
        let file = std::env::temp_dir().join(format!("sito-weights-{}", std::process::id()));
        fs::write(&file, pack([&some_weights()])).unwrap();
        let error = Guesser::load(&file).unwrap_err();
        fs::remove_file(&file).unwrap();
        assert!(
            error.starts_with("these weights can't be trusted"),
            "{error}"
        );
    }
}
