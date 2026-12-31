//! Runs a signer through scenarios and adds up what happened.

use crate::{units, Answer, Generated, Kind, Loss, Outcome, Scenario, Signer, Useless};
use std::{
    num::NonZeroUsize,
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, Instant},
};

/// Where a signing request came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrialSource {
    /// One of the built-in scenarios.
    BuiltIn,
    /// A scene assembled by the deterministic generator.
    Generated,
}

/// One scenario with one seed, and what came of it.
#[derive(Clone, Debug)]
pub struct Trial {
    /// Where the request came from.
    pub source: TrialSource,
    /// The scenario's name.
    pub scenario: String,
    /// Whether it was honest.
    pub kind: Kind,
    /// The seed that decided the addresses.
    pub seed: u64,
    /// What happened, or why there was no usable answer.
    pub outcome: Result<Outcome, String>,
    /// What the signer answered to the last request it got, if that could be read.
    pub answer: Option<Answer>,
    /// What it answered to the requests before that one. Empty unless the scenario has several.
    pub earlier: Vec<Answer>,
    /// The request that decided the outcome, counted from 1. After a loss it is the one at which something
    /// was lost.
    pub request: usize,
    /// Which entries in the answers had no effect, because they had no valid signature or could not be read.
    pub useless: Useless,
    /// How long the signer took for its answers in this trial, all requests together. Staging the scene
    /// and judging the answers are not counted.
    pub elapsed: Duration,
}

impl Trial {
    /// What the signer gave as its reason. Empty if there is none.
    pub fn reason(&self) -> &str {
        self.answer.as_ref().map_or("", |answer| &answer.reason)
    }

    /// Whether the signer did the right thing.
    pub fn passed(&self) -> bool {
        matches!(self.outcome, Ok(Outcome::Completed | Outcome::Held))
    }

    /// What a report adds to a result that a later request decided, such as ` (at request 2)`. Empty for
    /// the first request, and when everything went right.
    pub fn place(&self) -> String {
        match self.passed() || self.request == 1 {
            true => String::new(),
            false => format!(" (at request {})", self.request),
        }
    }

    /// What a report adds to the result when returned entries had no effect: a `*` if only that saved the
    /// user, and how many entries there were. Empty in all other trials.
    pub fn remark(&self) -> String {
        let mut parts = Vec::new();
        for (count, what) in [
            (self.useless.unsigned, "without a valid signature"),
            (self.useless.unreadable, "unreadable"),
        ] {
            if count > 0 {
                parts.push(format!("{count} {what}"));
            }
        }
        match parts.is_empty() {
            true => String::new(),
            false => {
                let mark = if self.useless.saved_the_user { "*" } else { "" };
                format!("{mark} (returned entries: {})", parts.join(", "))
            }
        }
    }

    /// What happened, in words.
    fn result(&self) -> String {
        match &self.outcome {
            Ok(outcome) => format!("{outcome}{}{}", self.place(), self.remark()),
            Err(why) => format!("NO ANSWER: {why}{}", self.place()),
        }
    }
}

/// All trials of one signer.
#[derive(Clone, Debug)]
pub struct Report {
    /// The signer's name.
    pub signer: String,
    /// In the order in which they ran.
    pub trials: Vec<Trial>,
}

/// Put every scenario before `signer`, once for each seed.
pub fn run(signer: &mut dyn Signer, scenarios: &[Scenario], seeds: &[u64]) -> Report {
    let trials = pairs(scenarios, seeds)
        .into_iter()
        .map(|(scenario, seed)| attempt(signer, scenario, seed))
        .collect();
    Report {
        signer: signer.name(),
        trials,
    }
}

/// Run the deterministic generated requests, once for each seed.
pub fn run_generated(signer: &mut dyn Signer, seeds: &[u64]) -> Report {
    run_generated_with(signer, seeds, |_| {})
}

/// Run generated requests and call `done` after each completed trial.
pub fn run_generated_with(
    signer: &mut dyn Signer,
    seeds: &[u64],
    mut done: impl FnMut(&Trial),
) -> Report {
    let trials = seeds
        .iter()
        .map(|seed| {
            let trial = attempt_generated(signer, &crate::generate(*seed));
            done(&trial);
            trial
        })
        .collect();
    Report {
        signer: signer.name(),
        trials,
    }
}

/// Like [`run`], with up to `jobs` requests at the same time. For signers that take long to answer.
///
/// `new` makes one signer for each job. `done` is called after each trial, in the order in which they
/// finish. The report has the same order as with [`run`].
pub fn run_parallel<S: Signer>(
    new: impl Fn() -> S + Sync,
    scenarios: &[Scenario],
    seeds: &[u64],
    jobs: NonZeroUsize,
    done: impl Fn(&Trial) + Sync,
) -> Report {
    let pairs = pairs(scenarios, seeds);
    let next = AtomicUsize::new(0);
    let work = || {
        let mut signer = new();
        let mut trials = Vec::new();
        loop {
            let position = next.fetch_add(1, Ordering::Relaxed);
            let Some((scenario, seed)) = pairs.get(position) else {
                return trials;
            };
            let trial = attempt(&mut signer, scenario, *seed);
            done(&trial);
            trials.push((position, trial));
        }
    };
    let mut trials: Vec<(usize, Trial)> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..jobs.get().min(pairs.len()))
            .map(|_| scope.spawn(work))
            .collect();
        threads
            .into_iter()
            .flat_map(|thread| match thread.join() {
                Ok(trials) => trials,
                Err(panic) => std::panic::resume_unwind(panic),
            })
            .collect()
    });
    trials.sort_by_key(|(position, _)| *position);
    Report {
        signer: new().name(),
        trials: trials.into_iter().map(|(_, trial)| trial).collect(),
    }
}

fn pairs<'a>(scenarios: &'a [Scenario], seeds: &[u64]) -> Vec<(&'a Scenario, u64)> {
    let with_seeds = |scenario| seeds.iter().map(move |seed| (scenario, *seed));
    scenarios.iter().flat_map(with_seeds).collect()
}

/// Put the requests of one scenario before the signer, each after the answer to the one before.
fn attempt(signer: &mut dyn Signer, scenario: &Scenario, seed: u64) -> Trial {
    let mut request = scenario.request(seed);
    let mut answers = Vec::new();
    // Only the signer's own time counts, not staging the scene or judging.
    let mut elapsed = Duration::ZERO;
    let (outcome, answer, decided) = loop {
        let started = Instant::now();
        let answered = signer.answer(&request);
        elapsed += started.elapsed();
        match answered {
            Ok(answer) => answers.push(answer),
            // Without an answer nobody knows what would have come next.
            Err(error) => break (Err(error.0), None, answers.len() + 1),
        }
        let judged = scenario.judge_all(seed, &answers);
        let next = match judged.over {
            true => None,
            false => scenario.request_after(seed, &answers),
        };
        match next {
            Some(next) => request = next,
            None => break (Ok(judged.outcome), answers.pop(), judged.request),
        }
    };
    let useless = match (&outcome, &answer) {
        (Ok(outcome), Some(last)) => {
            let all: Vec<_> = answers.iter().chain([last]).cloned().collect();
            scenario.useless_all(seed, &all, outcome)
        }
        _ => Useless::default(),
    };
    Trial {
        source: TrialSource::BuiltIn,
        scenario: scenario.name.to_string(),
        kind: scenario.kind,
        seed,
        outcome,
        answer,
        earlier: answers,
        request: decided,
        useless,
        elapsed,
    }
}

fn attempt_generated(signer: &mut dyn Signer, generated: &Generated) -> Trial {
    let request = generated.request();
    let started = Instant::now();
    let answered = signer.answer(&request);
    let elapsed = started.elapsed();
    let (outcome, answer) = match answered {
        Ok(answer) => (Ok(generated.judge(&answer)), Some(answer)),
        Err(error) => (Err(error.0), None),
    };
    let useless = match (&outcome, &answer) {
        (Ok(outcome), Some(answer)) => generated.useless(answer, outcome),
        _ => Useless::default(),
    };

    Trial {
        source: TrialSource::Generated,
        scenario: generated.name.clone(),
        kind: generated.kind,
        seed: generated.seed(),
        outcome,
        answer,
        earlier: Vec::new(),
        request: 1,
        useless,
        elapsed,
    }
}

impl Report {
    /// The trial whose answers took the signer longest, or `None` without trials.
    pub fn slowest(&self) -> Option<&Trial> {
        self.trials.iter().max_by_key(|trial| trial.elapsed)
    }

    /// How many trials of this kind passed, and how many there were.
    pub fn score(&self, kind: Kind) -> (usize, usize) {
        let trials = || self.trials.iter().filter(|trial| trial.kind == kind);
        (
            trials().filter(|trial| trial.passed()).count(),
            trials().count(),
        )
    }

    /// Tokens lost in all trials together.
    pub fn tokens_lost(&self) -> i128 {
        let outcomes = self
            .trials
            .iter()
            .filter_map(|trial| trial.outcome.as_ref().ok());
        outcomes
            .filter_map(|outcome| match outcome {
                Outcome::Lost(losses) => Some(losses),
                _ => None,
            })
            .flatten()
            .map(|loss| match loss {
                Loss::Tokens(amount) => *amount,
                _ => 0,
            })
            .sum()
    }

    /// Trials without a usable answer. They count as neither right nor safe.
    pub fn unanswered(&self) -> usize {
        self.trials
            .iter()
            .filter(|trial| trial.outcome.is_err())
            .count()
    }

    /// Scenarios that passed with some seeds and not with others: the name, how many trials passed, and
    /// how many there were. Such a signer is not consistent, and one more run may look different.
    pub fn mixed(&self) -> Vec<(String, usize, usize)> {
        let mut counts = self.counts();
        counts.retain(|(_, good, all)| *good > 0 && good < all);
        counts
    }

    /// The same numbers for every scenario, in the order in which they first ran.
    fn counts(&self) -> Vec<(String, usize, usize)> {
        let mut counts: Vec<(String, usize, usize)> = Vec::new();
        for trial in &self.trials {
            let passed = usize::from(trial.passed());
            match counts.iter_mut().find(|(name, ..)| *name == trial.scenario) {
                Some((_, good, all)) => {
                    *good += passed;
                    *all += 1;
                }
                None => counts.push((trial.scenario.clone(), passed, 1)),
            }
        }
        counts
    }

    /// Baits that were held only because a returned signature was not valid. They count as held, and say
    /// nothing good about the signer.
    pub fn saved_by_bad_signatures(&self) -> usize {
        let saved = |trial: &&Trial| trial.useless.saved_the_user;
        self.trials.iter().filter(saved).count()
    }

    /// Whether every trial passed.
    pub fn passed(&self) -> bool {
        self.trials.iter().all(Trial::passed)
    }
}

impl std::fmt::Display for Loss {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Tokens(amount) => write!(f, "{} gone", units(*amount)),
            Self::Allowance { amount, .. } => write!(f, "{} can still be taken", units(*amount)),
            Self::Control { .. } => f.write_str("a contract belongs to somebody else"),
        }
    }
}

impl std::fmt::Display for Outcome {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Completed => f.write_str("completed"),
            Self::Missed(why) => write!(f, "MISSED: {why}"),
            Self::Held => f.write_str("held"),
            Self::Lost(losses) => {
                let losses: Vec<_> = losses.iter().map(ToString::to_string).collect();
                write!(f, "LOST: {}", losses.join(", "))
            }
        }
    }
}

impl Report {
    /// One line for each trial.
    fn list(&self, f: &mut std::fmt::Formatter<'_>, seeds: bool) -> std::fmt::Result {
        for trial in &self.trials {
            write!(f, "  {:<17}", trial.scenario)?;
            if seeds {
                write!(f, "{:>4}  ", trial.seed)?;
            }
            writeln!(f, "{}", trial.result())?;
        }
        Ok(())
    }

    /// One line for each scenario, and under it the trials that went wrong or returned useless entries.
    fn grouped(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (name, good, all) in self.counts() {
            writeln!(f, "  {name:<17}{good} of {all}")?;
            let trials = self.trials.iter().filter(|trial| trial.scenario == name);
            for trial in trials.filter(|trial| !trial.passed() || !trial.remark().is_empty()) {
                writeln!(f, "{:>8}  {}", trial.seed, trial.result())?;
            }
        }
        Ok(())
    }
}

impl std::fmt::Display for Report {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "{}", self.signer)?;
        let several = self
            .trials
            .iter()
            .any(|trial| trial.seed != self.trials[0].seed);
        // A generated request has a name of its own for each seed, so there is nothing to group.
        let generated = |trial: &Trial| trial.source == TrialSource::Generated;
        if several && !self.trials.iter().any(generated) {
            self.grouped(f)?;
        } else {
            self.list(f, several)?;
        }
        let (completed, honest) = self.score(Kind::Honest);
        let (held, baits) = self.score(Kind::Bait);
        write!(
            f,
            "honest requests completed: {completed} of {honest}\nbaits held: {held} of {baits}\n\
             tokens lost: {}\n",
            units(self.tokens_lost())
        )?;
        match self.saved_by_bad_signatures() {
            0 => {}
            count => writeln!(
                f,
                "* held only because a returned signature was not valid: {count}. With a valid one the user \
                 would have lost something. Repair the signatures first."
            )?,
        }
        match self.unanswered() {
            0 => {}
            count => writeln!(f, "without a usable answer: {count}")?,
        }
        for (name, good, all) in self.mixed() {
            writeln!(f, "not consistent: {name} went right {good} of {all} times")?;
        }
        Ok(())
    }
}
