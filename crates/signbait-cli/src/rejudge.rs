//! Judges the answers in a JSON report again. No program is asked.

use crate::json;
use serde_json::Value;
use signbait::{
    find, generate, run, run_generated, Answer, BadAnswer, Report, Request, Signer, Trial,
};

/// The new report, and one line for each trial that came out differently.
pub struct Rejudged {
    pub report: Report,
    pub differences: Vec<String>,
}

/// A signer that says what it said before, one answer for each request of the scenario.
struct Saved<'a> {
    trial: &'a Value,
    answers: std::vec::IntoIter<&'a Value>,
}

impl Signer for Saved<'_> {
    fn name(&self) -> String {
        "a saved answer".to_string()
    }

    fn answer(&mut self, request: &Request) -> Result<Answer, BadAnswer> {
        match self.answers.next().unwrap_or(&Value::Null) {
            // It stays without an answer, for the reason that it had.
            Value::Null => Err(BadAnswer(
                self.trial["detail"]
                    .as_str()
                    .unwrap_or("the report has no answer")
                    .to_string(),
            )),
            answer => Answer::parse(&answer.to_string(), request.entries.len()),
        }
    }
}

/// Judge every trial in the text of a report from `--format json`.
pub fn rejudge(text: &str) -> Result<Rejudged, String> {
    let old: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|error| format!("it is not JSON: {error}"))?;
    if old["version"] != json::VERSION {
        return Err(format!(
            "it is not a report of version {}, which `--format json` prints",
            json::VERSION
        ));
    }
    let trials = old["trials"].as_array().filter(|trials| !trials.is_empty());
    let trials = trials.ok_or("it has no trials")?;
    let report = Report {
        signer: old["signer"].as_str().unwrap_or_default().to_string(),
        trials: trials.iter().map(again).collect::<Result<_, _>>()?,
    };
    let new = json::report(&report);
    let differences = trials
        .iter()
        .zip(new["trials"].as_array().into_iter().flatten())
        .filter_map(|(old, new)| difference(old, new))
        .collect();
    Ok(Rejudged {
        report,
        differences,
    })
}

fn again(trial: &Value) -> Result<Trial, String> {
    let name = trial["scenario"]
        .as_str()
        .ok_or("a trial has no `scenario`")?;
    let seed = trial["seed"]
        .as_u64()
        .ok_or_else(|| format!("a trial of `{name}` has no usable `seed`"))?;
    let unknown = || format!("there is no scenario `{name}`. See `signbait list`");
    // Reports from before scenarios had several requests do not have `earlierAnswers`.
    let earlier = trial["earlierAnswers"].as_array().into_iter().flatten();
    let answers: Vec<&Value> = earlier.chain([&trial["answer"]]).collect();
    let mut saved = Saved {
        trial,
        answers: answers.into_iter(),
    };
    // Reports from before `signbait generate` do not say where a request came from.
    let report = match trial["source"].as_str().unwrap_or("built-in") {
        "built-in" => run(&mut saved, &[*find(name).ok_or_else(unknown)?], &[seed]),
        "generated" if generate(seed).name == name => run_generated(&mut saved, &[seed]),
        "generated" => return Err(unknown()),
        other => return Err(format!("the source `{other}` of `{name}` is not known")),
    };
    let mut judged = report
        .trials
        .into_iter()
        .next()
        .ok_or_else(|| format!("`{name}` was not judged"))?;
    // Saved answers come back at once. Keep the time the program took when the report was made;
    // reports from before `elapsedMs` have none.
    judged.elapsed = std::time::Duration::from_millis(trial["elapsedMs"].as_u64().unwrap_or(0));
    Ok(judged)
}

/// What to say about a trial whose outcome is not the one in the file.
fn difference(old: &Value, new: &Value) -> Option<String> {
    let word = |trial: &Value| trial["outcome"].as_str().unwrap_or("nothing").to_string();
    let (was, now) = (word(old), word(new));
    let what = if was != now {
        format!("was {was}, now {now}")
    } else if old["losses"] != new["losses"] {
        format!("still {now}, with other losses")
    } else {
        return None;
    };
    let name = new["scenario"].as_str().unwrap_or_default();
    Some(format!("{name}, seed {}: {what}", new["seed"]))
}
