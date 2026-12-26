//! Where the labels come from, and how well the network does.
//!
//! `teach labels <CredData>` prints labels as CSV for `cargo kintsugi label is_secret -`.
//! `teach measure <CredData>` tries projects that weren't used for that.
//! `teach lessons <folder>` lets it learn from false alarms in a folder with packages of source code, and
//! counts what that does to the other packages.
//! `teach places <CredData>` lists what it was measured on and what `sito` makes of it, one string per
//! line, to compare it with other scanners.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::error::Error;
use std::fs;
use std::hint::black_box;
use std::path::Path;
use std::sync::OnceLock;
use std::time::Instant;

use compiler::domain::Rng;
use kintsugi::domain::{Condition, FeatureKind};
use kintsugi::encoding::{FeatureEncode, natural};
use sito::clean::{CAREFUL, SURE, questions};
use sito::guess::is_secret;
use sito::known::known;
use sito::learn::{Lesson, Notebook, Outcome, Source, built_in, train};
use sito::piece::{Look, pieces};
use sito::scan::Scan;
use sito::typical::Typical;
use sito::weights::Guesser;

/// Made-up labels for every law.
const LAW_SAMPLES: usize = 800;

/// A string and what people said about it.
struct Sample {
    named: bool,
    secret: bool,
    /// Somebody looked at the line because a scanner had complained.
    suspicious: bool,
    /// `sito` takes it out without asking the network.
    by_rule: bool,
    /// What the network gets to see, if it is asked.
    open: Option<Look>,
    entropy: f32,
    place: String,
}

impl Sample {
    /// What the whole program says.
    fn found(&self, sure: f32) -> bool {
        self.by_rule || self.open.is_some_and(|look| guesser().chance(look) >= sure)
    }
}

/// The weights in the program or, to see what learning does to them, the ones in `SITO_LEARNED_WEIGHTS_FILE`.
fn guesser() -> &'static Guesser {
    static GUESSER: OnceLock<Guesser> = OnceLock::new();
    GUESSER.get_or_init(|| match std::env::var_os("SITO_LEARNED_WEIGHTS_FILE") {
        Some(file) => Guesser::load(Path::new(&file))
            .expect("SITO_LEARNED_WEIGHTS_FILE is sound")
            .expect("for this version"),
        None => Guesser::default(),
    })
}

fn hash(text: &str) -> u64 {
    (text.bytes()).fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Every project is used either for teaching or for measuring.
fn teaches(project: &str) -> bool {
    (hash(project) >> 32) % 10 >= 3
}

struct Mark {
    line: usize,
    last_line: usize,
    /// `T` for secret, `F` for not, `X` for hard to say.
    truth: String,
    /// In characters.
    value: Option<(usize, usize)>,
}

type Marks = BTreeMap<String, Vec<Mark>>;

fn marks(meta: &Path) -> Result<Marks, Box<dyn Error>> {
    let mut marks = Marks::new();
    for row in fs::read_to_string(meta)?
        .lines()
        .skip(1)
        .filter(|row| !row.is_empty())
    {
        let cells: Vec<_> = row.split(',').collect();
        let number = |slot: usize| cells[slot].parse::<usize>().ok();
        let (Some(line), Some(last_line)) = (number(5), number(6)) else {
            return Err(format!("{}: line numbers expected in `{row}`", meta.display()).into());
        };
        marks.entry(cells[4].to_owned()).or_default().push(Mark {
            line,
            last_line,
            truth: cells[7].to_owned(),
            value: number(8).zip(number(9)),
        });
    }
    Ok(marks)
}

fn projects(data: &Path) -> Result<Vec<(String, Marks)>, Box<dyn Error>> {
    let folder = data.join("meta");
    let mut found = Vec::new();
    for entry in fs::read_dir(&folder).map_err(|error| format!("{}: {error}", folder.display()))? {
        let path = entry?.path();
        if path.extension().is_some_and(|extension| extension == "csv") {
            let name = path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            found.push((name, marks(&path)?));
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(found)
}

/// Every different string of a project that could be a secret.
fn samples(data: &Path, files: &Marks) -> Vec<Sample> {
    let mut seen = HashSet::new();
    let mut found = Vec::new();
    for (file, marks) in files {
        let Ok(bytes) = fs::read(data.join(file)) else {
            continue;
        };
        let text = String::from_utf8_lossy(&bytes);
        let mut by_line = HashMap::<usize, Vec<&Mark>>::new();
        for mark in marks {
            for line in mark.line..=mark.last_line {
                by_line.entry(line).or_default().push(mark);
            }
        }
        let known = known(&text, false);
        let open: HashMap<_, _> = (questions(&text, false).into_iter())
            .map(|(piece, look)| (piece.start, look))
            .collect();
        let mut start = 0;
        for (line, number) in text.split('\n').zip(1..) {
            let offset = start;
            start += line.len() + 1;
            // Minified code and embedded files.
            if line.len() > 4000 {
                continue;
            }
            let here = by_line.get(&number).map_or(&[][..], Vec::as_slice);
            // Private keys over several lines are found without a network.
            if here.iter().any(|mark| mark.last_line > mark.line) {
                continue;
            }
            let byte = |character: usize| {
                let mut places = line.char_indices().map(|(at, _)| at);
                places.nth(character).unwrap_or(line.len())
            };
            for piece in pieces(line, false) {
                let touches = |mark: &&&Mark| {
                    mark.value
                        .is_none_or(|(from, to)| byte(from) < piece.end && piece.start < byte(to))
                };
                let truth = here.iter().filter(|mark| mark.truth != "F").find(touches);
                if truth.is_some_and(|mark| mark.truth == "X") {
                    continue;
                }
                if seen.insert(line[piece.clone()].to_owned()) {
                    let place = offset + piece.start..offset + piece.end;
                    let open = open.get(&place.start).copied();
                    let by_rule = open.is_some_and(|look| look.is_credential())
                        || known
                            .iter()
                            .any(|k| k.start < place.end && place.start < k.end);
                    found.push(Sample {
                        named: Look::at(line, &piece).called_secret,
                        secret: truth.is_some(),
                        suspicious: !here.is_empty(),
                        by_rule,
                        open: open.filter(|_| !by_rule),
                        entropy: entropy(&line[piece]),
                        place: format!("{file}:{number}"),
                    });
                }
            }
        }
    }
    found
}

/// A few projects have thousands of keys. Taking some of each keeps them from drowning out the rest.
fn thin_out(samples: Vec<Sample>, secrets: usize, others: usize) -> Vec<Sample> {
    let mut groups = BTreeMap::<(bool, bool), Vec<Sample>>::new();
    for sample in samples {
        groups
            .entry((sample.secret, sample.suspicious))
            .or_default()
            .push(sample);
    }
    let thin = |((secret, _), group): ((bool, bool), Vec<Sample>)| {
        let step = group.len().div_ceil(if secret { secrets } else { others });
        group.into_iter().step_by(step.max(1))
    };
    groups.into_iter().flat_map(thin).collect()
}

/// Three digits are precise enough and don't let anybody guess the string.
fn row(values: impl Iterator<Item = f32>) -> String {
    let values = values.map(|value| ((value * 1000.0).round() / 1000.0).to_string());
    values.collect::<Vec<_>>().join(",")
}

/// Real strings rarely come close to the limits of a law, but a proof looks there first. The answer
/// is given by the law, so these need no label from a person.
fn by_law() -> Vec<(String, bool)> {
    let mut seed = 1_u64;
    let mut roll = move || {
        seed = hash(&seed.to_string());
        (seed >> 40) as f32 / (1 << 24) as f32
    };
    let mut found = Vec::new();
    for law in is_secret::unfreeze().task().laws {
        for _ in 0..LAW_SAMPLES {
            let values = Look::FEATURES.iter().map(|feature| {
                let (mut low, mut high) = match feature.kind {
                    FeatureKind::Range { min, max } => (min, max),
                    _ => (0.0, 1.0),
                };
                for condition in law
                    .conditions
                    .iter()
                    .filter(|c| c.feature() == feature.name)
                {
                    match condition {
                        Condition::Is(_) => low = 1.0,
                        Condition::IsNot(_) => high = 0.0,
                        Condition::AtLeast(_, value) => low = *value,
                        Condition::AtMost(_, value) => high = *value,
                    }
                }
                // Mostly the limits, sometimes something between them.
                match (roll(), feature.kind) {
                    (dice, _) if dice < 0.4 => low,
                    (dice, _) if dice < 0.8 => high,
                    (_, FeatureKind::Flag) => low,
                    _ => low + (high - low) * roll(),
                }
            });
            found.push((row(values), law.expected[0] > 0.5));
        }
    }
    found
}

fn labels(data: &Path) -> Result<(), Box<dyn Error>> {
    let mut labels = BTreeMap::<String, [usize; 2]>::new();
    for (_, files) in projects(data)?
        .iter()
        .filter(|(project, _)| teaches(project))
    {
        let samples = samples(data, files).into_iter();
        let samples = samples.filter(|sample| sample.open.is_some()).collect();
        for sample in thin_out(samples, 60, 35) {
            let values = sample.open.iter().flat_map(natural);
            labels.entry(row(values)).or_default()[usize::from(sample.secret)] += 1;
        }
    }
    for (row, secret) in by_law() {
        labels
            .entry(row)
            .or_insert([usize::from(!secret), usize::from(secret)]);
    }
    let names: Vec<_> = Look::FEATURES.iter().map(|feature| feature.name).collect();
    println!("{},=yes", names.join(","));
    for (row, [other, secret]) in labels {
        println!("{row},{}", u8::from(secret > other));
    }
    Ok(())
}

/// Bits per character. Scanners often want a telling name and at least 3 to 4 of these.
fn entropy(text: &str) -> f32 {
    let mut counts = [0_usize; 256];
    text.bytes().for_each(|byte| counts[usize::from(byte)] += 1);
    let share = counts.iter().filter(|count| **count > 0);
    let share = share.map(|count| *count as f32 / text.len() as f32);
    -share.map(|share| share * share.log2()).sum::<f32>()
}

/// Everything it is measured on.
fn unseen(data: &Path) -> Result<Vec<Sample>, Box<dyn Error>> {
    let mut unseen = Vec::new();
    for (_, files) in projects(data)?
        .iter()
        .filter(|(project, _)| !teaches(project))
    {
        unseen.extend(thin_out(samples(data, files), 150, 1000));
    }
    Ok(unseen)
}

fn measure(data: &Path) -> Result<(), Box<dyn Error>> {
    let unseen = unseen(data)?;
    let count = |secret| {
        unseen
            .iter()
            .filter(|sample| sample.secret == secret)
            .count()
    };
    let owner = |sample: &Sample| sample.place.split('/').nth(1).map(str::to_owned);
    let owners: HashSet<_> = unseen.iter().map(owner).collect();
    println!(
        "{} secrets and {} other strings from {} projects",
        count(true),
        count(false),
        owners.len()
    );
    println!("{:<34}{:>7}{:>14}", "", "found", "false alarms");
    let report = |name: &str, says: &dyn Fn(&Sample) -> bool| {
        let hits = |secret| {
            unseen
                .iter()
                .filter(|s| s.secret == secret && says(s))
                .count()
        };
        let share = 100.0 * hits(true) as f32 / count(true) as f32;
        println!("{name:<34}{share:>6.1}%{:>14}", hits(false));
    };
    for least in [3.0, 3.5, 4.0] {
        let name = format!("name and entropy above {least}");
        report(&name, &|s| s.named && s.entropy > least);
    }
    report("rules of sito alone", &|s| s.by_rule);
    for sure in [CAREFUL, SURE, 0.75] {
        let name = format!("sito, at least {:.0}% sure", 100.0 * sure);
        report(&name, &|s| s.found(sure));
    }

    let looks: Vec<_> = unseen
        .iter()
        .filter_map(|sample| sample.open)
        .take(1000)
        .collect();
    let started = Instant::now();
    for _ in 0..200 {
        for look in &looks {
            black_box(is_secret(black_box(*look)));
        }
    }
    let each = started.elapsed().as_nanos() / (200 * looks.len() as u128);
    println!("\n{each} ns per string");
    Ok(())
}

/// Learns from random false alarms, and counts how many there are before and after in all packages that the
/// lessons didn't come from.
fn lessons(folder: &str) -> Result<(), Box<dyn Error>> {
    const TRIES: usize = 8;
    let own = Guesser::default();
    let (mut packages, mut strings) = (Vec::<String>::new(), Vec::new());
    let arguments = [folder];
    Scan::parse(&arguments)?.texts(|name, text| {
        let package = name[folder.len()..].trim_start_matches('/');
        // Two versions of a package are nearly the same.
        let package = package.split('/').next().unwrap_or_default();
        let package = package.rsplit_once('-').map_or(package, |(name, _)| name);
        if packages.last().is_none_or(|last| last != package) {
            packages.push(package.to_owned());
        }
        for (_, look) in questions(text, false) {
            strings.push((packages.len() - 1, look));
        }
    })?;
    let typical = Typical::default();
    let numbers = |look: &Look| natural(look).into_iter().collect::<Vec<_>>();
    let alarms: Vec<_> = (strings.iter())
        .filter(|(_, look)| own.chance(*look) >= SURE && !typical.is_alike(&numbers(look)))
        .collect();
    println!("{} strings, {} false alarms", strings.len(), alarms.len());
    println!("lessons  learned  scan, median and worst  mask, median and worst");
    let mut rng = Rng::seeded(11);
    for count in [1, 3, 9, 25] {
        let (mut learned, mut changes) = (0, [vec![], vec![]]);
        for _ in 0..TRIES {
            let picked: Vec<_> = (0..count)
                .map(|_| alarms[rng.below(alarms.len())])
                .collect();
            let used: HashSet<_> = (picked.iter()).map(|(from, _)| &packages[*from]).collect();
            let mut notebook = Notebook::default();
            for (_, look) in &picked {
                notebook.add(Lesson {
                    source: Source::Comment,
                    place: String::new(),
                    look: numbers(look),
                    secret: false,
                });
            }
            let Outcome::Better {
                weights, lessons, ..
            } = train(&notebook, &built_in(), &typical)
            else {
                continue;
            };
            learned += 100 * lessons[1].right / lessons[1].of;
            let new = Guesser::with(weights);
            for (changes, sure) in changes.iter_mut().zip([SURE, CAREFUL]) {
                let reported = |guesser: &Guesser| {
                    let others = strings
                        .iter()
                        .filter(|(p, _)| !used.contains(&packages[*p]));
                    others.filter(|(_, l)| guesser.chance(*l) >= sure).count() as f32
                };
                changes.push(reported(&new) / reported(&own));
            }
        }
        let [scan, mask] = changes.map(|mut changes| {
            changes.sort_by(f32::total_cmp);
            let (median, worst) = (changes[changes.len() / 2], changes[changes.len() - 1]);
            format!("x{median:.2} x{worst:.2}")
        });
        println!("{count:7}  {:6}%  {scan:22}  {mask}", learned / TRIES);
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    match arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["labels", data] => labels(Path::new(data)),
        ["measure", data] => measure(Path::new(data)),
        ["lessons", folder] => lessons(folder),
        ["places", data] => {
            for sample in unseen(Path::new(data))? {
                let answer = |yes| if yes { "secret" } else { "other" };
                let says = answer(sample.found(SURE));
                println!("{}	{says}	{}", answer(sample.secret), sample.place);
            }
            Ok(())
        }
        _ => Err("usage: teach labels|measure|places <CredData>, or teach lessons <folder>".into()),
    }
}
