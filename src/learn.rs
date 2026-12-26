//! Learns from the mistakes that people point out, for one repository.
//!
//! What it learned is kept in `.sito/labels.csv`, which people can review, and in `.sito/weights.bin`.
//! Neither has a string in it, only numbers that describe strings. For secrets that the network can't learn,
//! the name in front of them goes into `.sito/always.txt`.

use std::error::Error;
use std::fs;
use std::ops::Range;
use std::path::Path;

use compiler::adapters::{BoundProver, LocalEvalRunner, SimpleMlpTrainer, TrainerConfig};
use compiler::domain::{LabelSet, RawSample, Rng, Task, TrainingSession};
use compiler::ports::{EvalRunner, LawProver, ModelTrainer, Verdict};
use kintsugi::WeightArtifact;
use kintsugi::domain::FeatureKind;
use kintsugi::encoding::{FeatureEncode, natural};

use crate::always::{
    self, Always, Care, FILE, HEADER, Pointed, before_comment, name_above, says_nothing,
};
use crate::clean::{CAREFUL, Cleaner, SURE, find, questions};
use crate::judge::{Judge, disguise};
use crate::piece::Look;
use crate::scan::{ALLOW, Scan};
use crate::typical::Typical;
use crate::weights::{Guesser, pack, task, unpack};

/// The labels that the weights in the program were trained on.
const BUILT_IN: &str = include_str!(concat!(env!("OUT_DIR"), "/labels.csv"));
const LABELS: &str = "labels.csv";
/// The name of the file with the learned weights, in the folder `.sito`.
pub const WEIGHTS: &str = "weights.bin";

/// Slightly different copies of everything that was pointed out. A single line would drown in the
/// thousands of labels that are there already. Few copies change less about everything else, so they come
/// first.
const COPIES: [usize; 3] = [4, 10, 30];
/// How often the network goes through everything before it is checked, and how often that happens.
const EPOCHS: usize = 2;
const ROUNDS: usize = 60;
/// Small steps, because the first network that is good enough is taken.
const STEP: f32 = 0.002;

/// Examples around a place where a law breaks.
const NEAR: usize = 30;
/// How much worse the network may get at what it knew before, as a share of the test.
const WORSE: f32 = 0.01;
/// The judge is asked about everything that would be reported, and about what comes close to it.
const DOUBT: f32 = 0.1;
/// Strings that go to the judge at once. The most unclear ones come first.
pub const QUESTIONS: usize = 60;
/// Places in the report. There can be hundreds.
const LISTED: usize = 10;
/// How much of a line is looked at, in bytes. Some files have only one, with a million characters.
const AROUND: usize = 1000;

/// Who says so. Later ones count for more.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    /// The language model, see [`judge`](crate::judge).
    Judge,
    /// The comments `sito:allow` and `sito:secret`.
    Comment,
    /// `sito learn --secret` or `--harmless`.
    Person,
}

impl Source {
    const ALL: [(Self, &str); 3] = [
        (Self::Judge, "judge"),
        (Self::Comment, "comment"),
        (Self::Person, "person"),
    ];

    fn name(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(source, _)| *source == self)
            .map_or("", |(_, name)| name)
    }
}

/// Something that was pointed out.
#[derive(Clone, Debug, PartialEq)]
pub struct Lesson {
    /// Who has pointed it out.
    pub source: Source,
    /// For people who review the file.
    pub place: String,
    /// What a [`Look`] consists of.
    pub look: Vec<f32>,
    /// What it really is, as opposed to what the network says.
    pub secret: bool,
}

impl Lesson {
    fn new(source: Source, place: &str, look: &Look, secret: bool) -> Self {
        // Three digits are precise enough and don't let anybody guess the string.
        let look = natural(look)
            .into_iter()
            .map(|value| (value * 1000.0).round() / 1000.0);
        Self {
            source,
            // Only for reading, so the separators of the file may go.
            place: place.replace([',', '\n', '\r', '"'], " "),
            look: look.collect(),
            secret,
        }
    }
}

/// Everything that was pointed out so far.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Notebook(Vec<Lesson>);

impl Notebook {
    fn header() -> String {
        let names = Look::FEATURES.iter().map(|feature| feature.name);
        ["secret", "source", "place"]
            .into_iter()
            .chain(names)
            .collect::<Vec<_>>()
            .join(",")
    }

    /// Reads the file. A person may have edited it, so an error names the line.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut lines = text.lines().zip(1..);
        if lines
            .next()
            .is_none_or(|(header, _)| header != Self::header())
        {
            return Err(
                "it was written by another version of sito, delete it to start over".into(),
            );
        }
        let lesson = |(text, line): (&str, usize)| {
            let cells: Vec<_> = text.split(',').collect();
            let [secret, source, place, look @ ..] = &cells[..] else {
                return Err(format!("line {line} is too short"));
            };
            let source = Source::ALL.iter().find(|(_, name)| name == source);
            let look = look
                .iter()
                .map(|value| value.parse().ok().filter(|v: &f32| v.is_finite()));
            let look = look
                .collect::<Option<Vec<_>>>()
                .filter(|l| l.len() == Look::FEATURES.len());
            match (*secret, source, look) {
                ("yes" | "no", Some((source, _)), Some(look)) => Ok(Lesson {
                    source: *source,
                    place: (*place).to_owned(),
                    look,
                    secret: *secret == "yes",
                }),
                _ => Err(format!("line {line} makes no sense")),
            }
        };
        let lessons = lines.filter(|(text, _)| !text.is_empty()).map(lesson);
        lessons.collect::<Result<_, _>>().map(Self)
    }

    /// The file as [`parse`](Self::parse) reads it, one line per lesson.
    pub fn text(&self) -> String {
        let mut text = Self::header() + "\n";
        for lesson in &self.0 {
            let secret = if lesson.secret { "yes" } else { "no" };
            text += &format!("{secret},{},{}", lesson.source.name(), lesson.place);
            for value in &lesson.look {
                text += &format!(",{value}");
            }
            text.push('\n');
        }
        text
    }

    /// Writes a lesson down, unless somebody who counts for more said otherwise. Returns whether that is
    /// news.
    pub fn add(&mut self, lesson: Lesson) -> bool {
        match self.0.iter_mut().find(|known| known.look == lesson.look) {
            Some(known) if known.source > lesson.source || known.secret == lesson.secret => false,
            Some(known) => {
                *known = lesson;
                true
            }
            None => {
                self.0.push(lesson);
                true
            }
        }
    }

    fn knows(&self, look: &Look) -> bool {
        let lesson = Lesson::new(Source::Judge, "", look, false);
        self.0.iter().any(|known| known.look == lesson.look)
    }

    /// What the network can learn, and what it had better not, because real keys look the same.
    pub fn split(&self, typical: &Typical) -> (Self, Vec<&Lesson>) {
        let fine = |lesson: &&Lesson| lesson.secret || !typical.is_alike(&lesson.look);
        let (fine, alike): (Vec<_>, Vec<_>) = self.0.iter().partition(fine);
        (Self(fine.into_iter().cloned().collect()), alike)
    }

    /// How many strings were pointed out so far.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether nobody has pointed out anything yet.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// How many of a list of labels weights get right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Score {
    /// This many are right.
    pub right: usize,
    /// Of this many labels.
    pub of: usize,
}

impl Score {
    fn of(guesser: &WeightArtifact, task: &Task, samples: &[RawSample]) -> Self {
        let (mut hidden, mut output) = (vec![0.0; guesser.shape.hidden], [0.0]);
        let right = samples.iter().filter(|sample| {
            let input = sample.input.iter().zip(task.spec.inputs);
            let input: Vec<_> = input
                .map(|(value, feature)| feature.normalize(*value))
                .collect();
            guesser.network().forward(&input, &mut hidden, &mut output);
            (output[0] > 0.5) == (task.overrule(sample).target[0] > 0.5)
        });
        Self {
            right: right.count(),
            of: samples.len(),
        }
    }

    fn share(self) -> f32 {
        self.right as f32 / self.of.max(1) as f32
    }
}

/// What came of a training.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// The weights in use get everything right that was pointed out.
    NothingToDo,
    /// New weights that have passed everything.
    Better {
        /// The new ones.
        weights: WeightArtifact,
        /// On what was pointed out, before and after.
        lessons: [Score; 2],
        /// On labels that sito came with and that were kept out of the training.
        test: [Score; 2],
    },
    /// The old weights stay.
    Refused(String),
}

/// Teaches the lessons to the weights in the program. The result has to beat `old`, the weights in use.
///
/// It must not make sito blind for [`Typical`] keys.
///
/// It always starts from the weights in the program and not from `old`. Otherwise the network could forget
/// a little each time until there's nothing left of what it knew.
pub fn train(notebook: &Notebook, old: &WeightArtifact, typical: &Typical) -> Outcome {
    let task = task();
    let lessons: Vec<_> = (notebook.0.iter())
        .map(|lesson| RawSample::new(lesson.look.clone(), [f32::from(lesson.secret)]))
        .collect();
    let before = Score::of(old, &task, &lessons);
    if before.right == before.of {
        return Outcome::NothingToDo;
    }

    let labels = LabelSet::from_csv(&task.spec, BUILT_IN).expect("sito's own labels are sound");
    let (mut test, mut known) = (Vec::new(), LabelSet::default());
    // Every tenth, spread evenly over all kinds of strings because they are sorted.
    for (sample, index) in labels.samples().zip(0..) {
        match index % 10 {
            0 => test.push(sample.clone()),
            _ => _ = known.insert(sample.clone()),
        }
    }
    let trainer = SimpleMlpTrainer {
        config: TrainerConfig {
            max_epochs: EPOCHS,
            target_loss: 0.0,
            learning_rate: STEP,
            ..TrainerConfig::default()
        },
    };
    let (cases, prover) = (LocalEvalRunner::default(), BoundProver::default());
    let start = built_in();
    let knew = Score::of(&start, &task, &test);
    let mut best: Option<(Score, Score, WeightArtifact)> = None;
    let encoded = |sample: &RawSample| task.overrule(sample).encode(&task.spec);
    // Everything else has to stay as the network says now, right or wrong. If it was told the labels again,
    // it would move even where no lesson asks for it, and ordinary names in other code became false alarms.
    let (mut hidden, mut output) = (vec![0.0; start.shape.hidden], [0.0]);
    let known = known.samples().filter(|known| {
        let mut lessons = lessons.iter();
        lessons.all(|lesson| lesson.input != known.input)
    });
    let known: Result<Vec<_>, _> = known.map(encoded).collect();
    let mut known = match known {
        Ok(known) => known,
        Err(error) => return Outcome::Refused(error.to_string()),
    };
    for sample in &mut known {
        let network = start.network();
        network.forward(&sample.input, &mut hidden, &mut output);
        sample.target = output.to_vec();
    }
    'search: for copies in COPIES {
        let mut rng = Rng::seeded(7);
        let mut samples = known.clone();
        for lesson in &lessons {
            samples.extend(encoded(lesson));
            samples.extend((1..copies).flat_map(|_| encoded(&vary(lesson, &task, &mut rng))));
        }

        let mut session = TrainingSession::new(start.clone(), Rng::seeded(1));
        for _ in 0..ROUNDS {
            if let Err(error) = trainer.fit(&mut session, &samples) {
                return Outcome::Refused(error.to_string());
            }
            let weights = &session.weights;
            let mut sound = cases
                .evaluate(&task.spec, weights, &task.suite)
                .is_perfect();
            for (law, region) in task.laws() {
                match prover.prove(&task.spec, weights, law, region) {
                    Verdict::Proven => {}
                    // The place where the law breaks is the best thing to learn next.
                    Verdict::Broken { input } | Verdict::Undecided { input } => {
                        sound = false;
                        let broken = RawSample::new(input, law.expected.clone());
                        let near = (0..NEAR).map(|_| encoded(&vary(&broken, &task, &mut rng)));
                        samples.extend(near.flatten());
                    }
                    Verdict::Rejected { .. } => sound = false,
                }
            }
            for key in typical.overlooked(weights) {
                sound = false;
                let missed = RawSample::new(natural(&key), [1.0]);
                samples.extend(encoded(&missed));
            }
            let (right, knows) = (
                Score::of(weights, &task, &lessons),
                Score::of(weights, &task, &test),
            );
            let better = best
                .as_ref()
                .is_none_or(|(r, k, _)| (right.right, knows.right) > (r.right, k.right));
            if sound && better && knows.share() >= knew.share() - WORSE {
                best = Some((right, knows, weights.clone()));
            }
            if best
                .as_ref()
                .is_some_and(|(right, ..)| right.right == right.of)
            {
                break 'search;
            }
        }
    }

    match best {
        Some((after, knows, weights)) if after.right > before.right => Outcome::Better {
            weights,
            lessons: [before, after],
            test: [knew, knows],
        },
        Some((after, ..)) => Outcome::Refused(format!(
            "no new weights get more than {} of {} right without forgetting too much",
            after.right.max(before.right),
            after.of
        )),
        None => Outcome::Refused(
            "all new weights forget too much or break a rule. Maybe something in the file with the \
             labels is wrong"
                .to_owned(),
        ),
    }
}

/// A string that looks almost the same.
fn vary(sample: &RawSample, task: &Task, rng: &mut Rng) -> RawSample {
    let look = sample
        .input
        .iter()
        .zip(task.spec.inputs)
        .map(|(&value, feature)| {
            match feature.kind {
                // Nothing is a little bit without slashes.
                FeatureKind::Range { min, max } if value > min => {
                    let reach = 0.02 * (max - min);
                    (value + rng.between(-reach, reach)).clamp(min, max)
                }
                _ => value,
            }
        });
    RawSample::new(look.collect::<Vec<_>>(), sample.target.clone())
}

/// A line with a secret that sito has missed, without its comment.
struct Missed {
    place: String,
    line: String,
    /// What stands above it, for `value: …` in Kubernetes.
    above: Option<String>,
}

impl Missed {
    fn new(place: String, line: &str) -> Self {
        let length = before_comment(line).unwrap_or(line.len());
        let line = line[..length].to_owned();
        let above = None;
        Self { place, line, above }
    }

    /// What the network can learn from this line.
    fn looks(&self, guesser: &Guesser) -> Vec<Look> {
        let Pointed::Named(all) = Pointed::at(&self.line) else {
            let suspicious = suspicious(&self.line, guesser);
            return suspicious.map(|(_, look)| look).into_iter().collect();
        };
        let values: Vec<_> = all.into_iter().map(|(_, value)| value).collect();
        let found = questions(&self.line, false).into_iter();
        let found = found.filter(|(piece, _)| covers(&values, piece));
        found.map(|(_, look)| look).collect()
    }
}

/// Whether one of these places contains all of another one.
fn covers(places: &[Range<usize>], other: &Range<usize>) -> bool {
    let contains = |place: &Range<usize>| place.start <= other.start && other.end <= place.end;
    places.iter().any(contains)
}

/// The string in a line that looks most like a secret. The rest of the line is probably harmless.
fn suspicious(line: &str, guesser: &Guesser) -> Option<(Range<usize>, Look)> {
    let chance = |(_, look): &(Range<usize>, Look)| guesser.chance(*look);
    let found = questions(line, false).into_iter();
    found.max_by(|a, b| chance(a).total_cmp(&chance(b)))
}

/// What `sito learn` works with.
#[derive(Debug)]
pub struct Learning<'a> {
    /// Where the labels and the weights are, normally `.sito`.
    pub folder: &'a Path,
    /// What is on the list already.
    pub always: Always,
    /// The files with the comments, and those that the judge is asked about.
    pub scan: Scan<'a>,
    /// Asked only if somebody has named a server for it.
    pub judge: Option<Judge>,
    /// Lines from stdin, and whether they have secrets in them.
    pub told: Option<(String, bool)>,
}

impl Learning<'_> {
    /// Collects lessons, trains and stores the result. Returns what to tell people.
    pub fn run(&self) -> Result<String, Box<dyn Error>> {
        let labels = self.folder.join(LABELS);
        let weights = self.folder.join(WEIGHTS);
        let mut notebook = match fs::read_to_string(&labels) {
            Ok(text) => {
                Notebook::parse(&text).map_err(|why| format!("{}: {why}", labels.display()))?
            }
            Err(_) => Notebook::default(),
        };
        let (task, typical) = (task(), Typical::default());
        // Weights of other versions stay in the file, so that nobody has to update at the same time.
        let mut all = match fs::read(&weights) {
            Ok(bytes) => unpack(&bytes).map_err(|why| format!("{}: {why}", weights.display()))?,
            Err(_) => Vec::new(),
        };
        // Before version 1.2, sito could learn to overlook real keys.
        let blind = |weights: &WeightArtifact| {
            weights.belongs_to(&task.spec) && !typical.overlooked(weights).is_empty()
        };
        let stored = all.len();
        all.retain(|weights| !blind(weights));
        let dropped = all.len() < stored;
        let own = all
            .iter()
            .position(|weights| weights.belongs_to(&task.spec));
        let old = own.map_or_else(built_in, |own| all[own].clone());

        let mut missed = Vec::new();
        let news = match &self.told {
            Some((lines, secret)) => told(
                lines,
                *secret,
                &self.always,
                &old,
                &mut notebook,
                &mut missed,
            )?,
            None => self.look_around(&old, &mut notebook, &mut missed)?,
        };
        if notebook.is_empty() && !missed.is_empty() {
            // Nothing for the network, only names.
            return self.remember(&missed, &Guesser::with(old));
        }
        let mut report = news;
        report += &format!("{} known in total.\n", plural(notebook.len(), "string"));
        if !notebook.is_empty() {
            fs::create_dir_all(self.folder)?;
            fs::write(&labels, notebook.text())?;
        }
        let (lessons, alike) = notebook.split(&typical);
        if !alike.is_empty() {
            report += &format!(
                "{} of them can't be told from a random key. Learning such strings would make sito blind for \
                 real keys, so these places still need a comment:\n",
                alike.len()
            );
            for lesson in alike.iter().take(LISTED) {
                report += &format!("  {}\n", lesson.place);
            }
            if alike.len() > LISTED {
                report += &format!("  and {} more\n", alike.len() - LISTED);
            }
        }
        if dropped {
            report += "The weights so far overlook real keys, so they are not used any more.\n";
            if all.is_empty() {
                fs::remove_file(&weights)?;
            } else {
                fs::write(&weights, pack(&all))?;
            }
        }
        let mut current = old.clone();
        match train(&lessons, &old, &typical) {
            Outcome::NothingToDo if lessons.is_empty() => report += "So nothing changes.\n",
            Outcome::NothingToDo => {
                report += "The network gets all of them right, so the weights stay.\n"
            }
            Outcome::Refused(why) => report += &format!("The old weights stay: {why}.\n"),
            Outcome::Better {
                weights: new,
                lessons,
                test,
            } => {
                current = new.clone();
                match own {
                    Some(own) => all[own] = new,
                    None => all.push(new),
                }
                fs::write(&weights, pack(&all))?;
                let [before, after] = lessons;
                report += &format!(
                    "New weights get {} of {} right, before it was {}.\n",
                    after.right, after.of, before.right
                );
                let [before, after] = test.map(|score| 100.0 * score.share());
                report +=
                    &format!("On other strings it's {after:.1}% right, before {before:.1}%.\n");
                report += &format!("Stored in {}.\n", weights.display());
            }
        }
        report += &self.remember(&missed, &Guesser::with(current))?;
        Ok(report)
    }

    /// Writes down the names of secrets that sito would still miss.
    fn remember(&self, missed: &[Missed], guesser: &Guesser) -> Result<String, Box<dyn Error>> {
        let (mut always, mut new) = (self.always.clone(), Always::empty());
        let (mut names, mut unclear) = (Vec::new(), String::new());
        for Missed { place, line, above } in missed {
            let mut problem = |why: &str| unclear += &format!("  {place}: {why}\n");
            let secrets = match Pointed::at(line) {
                Pointed::Named(all) => all,
                Pointed::Empty(name) => {
                    if always.add(&name) {
                        new.add(&name);
                        names.push(name);
                    }
                    continue;
                }
                Pointed::Unclear(names) => {
                    let names = names.join("` or `");
                    problem(&format!(
                        "is it `{names}`? Point to a line that only has the secret"
                    ));
                    continue;
                }
                Pointed::Nameless => {
                    let found = find(line, false, SURE, guesser, &always);
                    let piece = suspicious(line, guesser).map(|(piece, _)| piece);
                    if !piece.is_some_and(|piece| covers(&found, &piece)) {
                        problem("this needs a name in front of it, as in `door code = …`");
                    }
                    continue;
                }
            };
            for (name, value) in secrets {
                let named = above
                    .as_ref()
                    .filter(|_| name.eq_ignore_ascii_case("value"));
                let front = named.map_or_else(String::new, |above| format!("name: {above}\n"));
                let name = named.unwrap_or(&name);
                let text = front.clone() + line;
                let value = value.start + front.len()..value.end + front.len();
                let seen = |always: &Always, sure: f32, guesser: &Guesser| {
                    covers(&find(&text, false, sure, guesser, always), &value)
                };
                // Masking only knows the weights in the program, unless somebody has named others.
                let masked = |always: &Always| seen(always, CAREFUL, &Guesser::default());
                if seen(&always, SURE, guesser) && masked(&always) {
                    continue;
                }
                if says_nothing(name) {
                    problem(&format!(
                        "`{name}` can stand in front of anything, so sito doesn't write it down. Give it a \
                         name that says more, or keep the comment"
                    ));
                    continue;
                }
                if always.add(name) {
                    new.add(name);
                    names.push(name.clone());
                }
                if seen(&always, SURE, guesser) {
                    continue;
                }
                problem(&if masked(&always) {
                    format!(
                        "only masking finds `{name}` here. It looks too much like code for a scan"
                    )
                } else {
                    format!(
                        "sito would still miss `{name}`, because the name or the value is too short"
                    )
                });
            }
        }
        let mut report = String::new();
        if !names.is_empty() {
            let file = self.folder.join(FILE);
            let mut list = fs::read_to_string(&file).unwrap_or_else(|_| HEADER.to_owned());
            if !list.is_empty() && !list.ends_with('\n') {
                list.push('\n');
            }
            report += "What stands behind these names is a secret from now on:\n";
            for name in &names {
                list += &format!("{name} =\n");
                report += &format!("  {name}\n");
            }
            fs::create_dir_all(self.folder)?;
            fs::write(&file, list)?;
            if self.told.is_none() {
                report += &self.elsewhere(&new, guesser)?;
            }
            report += &format!("Stored in {}.\n", file.display());
        }
        if !unclear.is_empty() {
            report += &format!("Something is left to do:\n{unclear}");
        }
        Ok(report)
    }

    /// What new names find in places that nobody has pointed out. Too much of it means that a name is no
    /// good.
    fn elsewhere(&self, new: &Always, guesser: &Guesser) -> Result<String, Box<dyn Error>> {
        let (mut places, mut more) = (String::new(), 0);
        self.scan.texts(|name, text| {
            let found = new.find(text, false, Care::Scan);
            if found.is_empty() {
                return;
            }
            let before = find(text, false, SURE, guesser, &self.always);
            for place in found {
                let start = text[..place.start].rfind('\n').map_or(0, |at| at + 1);
                let line = text[start..].lines().next().unwrap_or_default();
                let known = before
                    .iter()
                    .any(|b| b.start < place.end && place.start < b.end);
                if !known && !line.contains(ALLOW) {
                    more += 1;
                    if more <= LISTED {
                        let number = 1 + text[..start].matches('\n').count();
                        places += &format!("  {name}:{number}\n");
                    }
                }
            }
        })?;
        if more > LISTED {
            places += &format!("  and {} more\n", more - LISTED);
        }
        Ok(match more {
            0 => String::new(),
            _ => format!("They also find {}:\n{places}", plural(more, "other place")),
        })
    }

    /// Learns from comments in the files and asks the judge about what is unclear.
    fn look_around(
        &self,
        old: &WeightArtifact,
        notebook: &mut Notebook,
        missed: &mut Vec<Missed>,
    ) -> Result<String, Box<dyn Error>> {
        let guesser = Guesser::with(old.clone());
        let (mut allowed, mut marked, mut named) = (0, 0, 0);
        let mut unclear = Vec::new();
        self.scan.texts(|name, text| {
            if text.contains(always::COMMENT) {
                for (line, number) in text.lines().zip(1..) {
                    if before_comment(line).is_none() {
                        continue;
                    }
                    let start = line.as_ptr() as usize - text.as_ptr() as usize;
                    let mut line = Missed::new(format!("{name}:{number}"), line);
                    if let Pointed::Named(all) = Pointed::at(&line.line) {
                        let before = |value: &Range<usize>| &text[..start + value.start];
                        line.above = all.iter().find_map(|(_, value)| name_above(before(value)));
                    }
                    for look in line.looks(&guesser) {
                        // Only what would be missed has something to teach.
                        if guesser.chance(look) < SURE {
                            let lesson = Lesson::new(Source::Comment, &line.place, &look, true);
                            marked += usize::from(notebook.add(lesson));
                        }
                    }
                    missed.push(line);
                }
            }
            if text.contains(ALLOW) {
                let line = |at: usize| {
                    let start = text[..at].rfind('\n').map_or(0, |at| at + 1);
                    text[start..].lines().next().unwrap_or_default()
                };
                let found = self.always.find(text, false, Care::Scan).into_iter();
                let lines = found.map(|place| line(place.start));
                named += lines
                    .filter(|line| line.contains(ALLOW) && before_comment(line).is_none())
                    .count();
            }
            for (piece, look) in questions(text, false) {
                let start = text[..piece.start].rfind('\n').map_or(0, |at| at + 1);
                let line = text[start..].lines().next().unwrap_or_default();
                let place = format!("{name}:{}", 1 + text[..start].matches('\n').count());
                if before_comment(line).is_some() {
                    continue;
                }
                if line.contains(ALLOW) {
                    // Only what would be reported needs the comment.
                    if guesser.chance(look) >= CAREFUL {
                        let lesson = Lesson::new(Source::Comment, &place, &look, false);
                        allowed += usize::from(notebook.add(lesson));
                    }
                } else if self.judge.is_some()
                    && guesser.chance(look) >= DOUBT
                    && !notebook.knows(&look)
                {
                    let piece = piece.start - start..piece.end - start;
                    let line = shown(line, piece, unclear.len(), &self.always);
                    unclear.push((place, look, line));
                }
            }
        })?;
        let mut report = format!(
            "{} from `{ALLOW}` comments.\n",
            plural(allowed, "new string")
        );
        if named > 0 {
            report += &format!("{}\n", by_name(named, "Keep the comments there."));
        }
        if !missed.is_empty() {
            let news = plural(marked, "new string");
            report += &format!("{news} from `{}` comments.\n", always::COMMENT);
        }
        if let Some(judge) = &self.judge {
            let doubt = |look: &Look| (guesser.chance(*look) - 0.5).abs();
            unclear.sort_by(|(_, a, _), (_, b, _)| doubt(a).total_cmp(&doubt(b)));
            unclear.truncate(QUESTIONS);
            let lines: Vec<_> = unclear.iter().map(|(_, _, line)| line.clone()).collect();
            let answers = judge.ask(&lines)?;
            let mut verdicts = String::new();
            for ((place, look, _), answer) in unclear.iter().zip(answers) {
                let Some(secret) = answer else { continue };
                if notebook.add(Lesson::new(Source::Judge, place, look, secret)) {
                    let verdict = if secret { "a secret" } else { "harmless" };
                    verdicts += &format!("  {place}: {verdict}\n");
                }
            }
            report += &format!(
                "The judge was asked about {}.\n{verdicts}",
                plural(lines.len(), "string")
            );
        }
        Ok(report)
    }
}

/// Weights change nothing about what is found by its name.
fn by_name(count: usize, advice: &str) -> String {
    let stand = if count == 1 { "stands" } else { "stand" };
    let strings = plural(count, "string");
    format!("{strings} {stand} behind a name for secrets, where the network isn't asked. {advice}")
}

/// Learns from lines that somebody typed or piped in.
fn told(
    lines: &str,
    secret: bool,
    always: &Always,
    old: &WeightArtifact,
    notebook: &mut Notebook,
    missed: &mut Vec<Missed>,
) -> Result<String, String> {
    let guesser = Guesser::with(old.clone());
    let mut new = 0;
    let (mut seen, mut named) = (0, 0);
    for line in lines.lines().filter(|line| !line.trim().is_empty()) {
        let looks: Vec<_> = if secret {
            let line = Missed::new("stdin".to_owned(), line);
            let looks = line.looks(&guesser);
            // A name is enough, even if the network can't do anything with the string.
            seen += usize::from(Pointed::at(&line.line) != Pointed::Nameless);
            missed.push(line);
            looks
        } else {
            named += always.find(line, false, Care::Scan).len();
            let found = questions(line, false).into_iter();
            found.map(|(_, look)| look).collect()
        };
        seen += looks.len();
        for look in looks {
            let lesson = Lesson::new(Source::Person, "stdin", &look, secret);
            new += usize::from(notebook.add(lesson));
        }
    }
    let advice = format!("Put `{ALLOW}` into the line where it is.");
    if seen == 0 && named > 0 {
        return Err(by_name(named, &advice));
    }
    if seen == 0 {
        return Err(
            "there is nothing to learn from in these lines. The network only decides about \
                    strings with at least 16 characters, among them a letter and a digit, and not \
                    about known formats. For other secrets, put the name in front that they have where \
                    they were missed, as in `door code = …`"
                .to_owned(),
        );
    }
    let mut report = format!("{} from you.\n", plural(new, "new string"));
    if named > 0 {
        report += &format!("{}\n", by_name(named, &advice));
    }
    Ok(report)
}

/// What the judge gets to see of a line.
fn shown(line: &str, piece: Range<usize>, seed: usize, always: &Always) -> String {
    let secret = &line[piece.clone()];
    let mask = disguise(secret, seed as u64);
    // There may be other secrets around it, or the same one again.
    let mut cleaner = Cleaner::new(CAREFUL, Guesser::default(), always.clone());
    let mut clean = |text: &str| cleaner.clean(&text.replace(secret, &mask), false);
    let start = line.ceil_char_boundary(piece.start.saturating_sub(AROUND));
    let end = line.floor_char_boundary(piece.end + AROUND);
    let before: Vec<_> = clean(&line[start..piece.start]).chars().collect();
    let after: String = clean(&line[piece.end..end]).chars().take(80).collect();
    let before: String = before[before.len().saturating_sub(160)..].iter().collect();
    format!("{before}<<{mask}>>{after}")
}

/// The weights in the program.
pub fn built_in() -> WeightArtifact {
    WeightArtifact::from_bytes(include_bytes!(concat!(env!("OUT_DIR"), "/weights.bin")))
        .expect("sito's own weights are sound")
}

fn plural(count: usize, what: &str) -> String {
    match count {
        1 => format!("1 {what}"),
        count => format!("{count} {what}s"),
    }
}
