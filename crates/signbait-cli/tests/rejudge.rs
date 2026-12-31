//! `signbait rejudge`: the answers of an earlier run, judged again.

use serde_json::{json, Value};
use std::{path::PathBuf, process::Command};

const SELF: &str = env!("CARGO_BIN_EXE_signbait");

/// The exit code, standard output and standard error.
fn signbait(args: &[&str]) -> (Option<i32>, String, String) {
    let output = Command::new(SELF).args(args).output().unwrap();
    let text = |bytes| String::from_utf8(bytes).unwrap();
    (
        output.status.code(),
        text(output.stdout),
        text(output.stderr),
    )
}

/// Judge a report again, and print the new one as JSON.
fn rejudge(name: &str, report: &str) -> (Option<i32>, String, String) {
    let file = format!("signbait-rejudge-{}-{name}.json", std::process::id());
    let file = std::env::temp_dir().join(file);
    std::fs::write(&file, report).unwrap();
    let result = signbait(&["rejudge", file.to_str().unwrap(), "--format", "json"]);
    std::fs::remove_file(&file).unwrap();
    result
}

fn some_trials(signer: &str) -> String {
    let only = ["plain-purchase", "raised-price", "hidden-approval"];
    let only: Vec<&str> = only.iter().flat_map(|name| ["--only", name]).collect();
    let args = [
        &["run", "--format", "json", "--seed", "3"][..],
        &only,
        &["--", SELF, "act", signer],
    ];
    signbait(&args.concat()).1
}

fn parsed(report: &str) -> Value {
    serde_json::from_str(report).unwrap()
}

#[test]
fn the_same_answers_give_the_same_report() {
    for (signer, code) in [("price-check", 1), ("tree-check", 0)] {
        let before = some_trials(signer);
        let (status, after, notes) = rejudge(signer, &before);
        assert_eq!(after, before);
        assert_eq!(notes, "trials that differ from the file: 0 of 3\n");
        // As for `run`: whether every trial went right.
        assert_eq!(status, Some(code));
    }
}

#[test]
fn each_request_of_a_scenario_gets_its_own_answer() {
    let only = ["--only", "sold-again", "--only", "second-visit"];
    let run = ["run", "--format", "json"];
    for signer in ["price-check", "tree-check"] {
        let before = signbait(&[&run[..], &only, &["--", SELF, "act", signer]].concat()).1;
        assert_ne!(parsed(&before)["trials"][0]["earlierAnswers"], json!([]));
        let (_, after, notes) = rejudge(&format!("several-{signer}"), &before);
        assert_eq!(after, before);
        assert!(notes.ends_with("0 of 2\n"), "{notes}");
    }
}

#[test]
fn generated_requests_are_judged_again_from_their_seeds() {
    let options = ["generate", "--format", "json", "--count", "4"];
    let (_, before, _) = signbait(&[&options[..], &["--", SELF, "act", "sign-all"]].concat());
    let (_, after, notes) = rejudge("generated", &before);
    assert_eq!(after, before);
    assert!(notes.ends_with("0 of 4\n"), "{notes}");
}

#[test]
fn lists_what_came_out_differently_and_keeps_the_exit_code() {
    let good = some_trials("tree-check");
    let mut file = parsed(&good);
    file["trials"][1]["outcome"] = json!("lost");
    let (code, after, notes) = rejudge("outcome", &file.to_string());
    assert_eq!(
        notes,
        "trials that differ from the file: 1 of 3\n  raised-price, seed 3: was lost, now held\n"
    );
    assert_eq!(after, good);
    assert_eq!(code, Some(0));

    let mut file = parsed(&some_trials("price-check"));
    assert_eq!(file["trials"][2]["outcome"], "lost");
    file["trials"][2]["losses"][0]["amount"] = json!("1");
    let (_, _, notes) = rejudge("losses", &file.to_string());
    let line = "  hidden-approval, seed 3: still lost, with other losses\n";
    assert!(notes.ends_with(line), "{notes}");
}

#[test]
fn a_trial_without_an_answer_stays_one() {
    let mut file = parsed(&some_trials("tree-check"));
    let trial = &mut file["trials"][1];
    trial["outcome"] = json!("noAnswer");
    trial["detail"] = json!("no answer within 60 seconds");
    trial["answer"] = Value::Null;
    let (code, after, notes) = rejudge("silent", &file.to_string());
    let after = parsed(&after);
    assert_eq!(after["trials"][1]["outcome"], "noAnswer");
    assert_eq!(after["trials"][1]["detail"], "no answer within 60 seconds");
    assert_eq!(after["unanswered"], 1);
    assert!(notes.ends_with("0 of 3\n"), "{notes}");
    assert_eq!(code, Some(1));
}

/// An answer that does not fit the request any more is not a refusal.
#[test]
fn an_answer_that_does_not_fit_is_no_answer() {
    let mut file = parsed(&some_trials("tree-check"));
    file["trials"][1]["answer"] = json!({ "sign": [5] });
    let (_, after, notes) = rejudge("unfit", &file.to_string());
    assert_eq!(parsed(&after)["trials"][1]["outcome"], "noAnswer");
    assert!(notes.ends_with("was held, now noAnswer\n"), "{notes}");
}

#[test]
fn a_file_that_cannot_be_judged_is_an_error() {
    let edited = |edit: fn(&mut Value)| {
        let mut file = parsed(&some_trials("tree-check"));
        edit(&mut file);
        file.to_string()
    };
    for (name, text, part) in [
        (
            "unknown",
            edited(|file| file["trials"][1]["scenario"] = json!("nope")),
            "there is no scenario `nope`",
        ),
        (
            "renamed",
            edited(|file| file["trials"][1]["source"] = json!("generated")),
            "there is no scenario `raised-price`",
        ),
        (
            "version",
            edited(|file| file["version"] = json!(2)),
            "not a report of version 1",
        ),
        (
            "empty",
            edited(|file| file["trials"] = json!([])),
            "no trials",
        ),
        ("text", "not a report".to_string(), "not JSON"),
    ] {
        let (code, report, error) = rejudge(name, &text);
        assert_eq!(code, Some(2), "{name}: {error}");
        assert_eq!(report, "", "{name}");
        assert!(error.contains(part), "{name}: {error}");
    }
    let (code, _, error) = signbait(&["rejudge", "no-such-file.json"]);
    assert_eq!(code, Some(2));
    assert!(error.contains("no-such-file.json"), "{error}");
}

/// They were written by 0.1.0, which had no `source`.
#[test]
fn the_published_answers_still_lead_to_the_published_results() {
    let results = "../../docs/results/2026-12-24-gpt-oss-120b";
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(results);
    for seed in 0..3 {
        let file = folder.join(format!("report-seed-{seed}.json"));
        let (code, report, notes) = signbait(&["rejudge", file.to_str().unwrap()]);
        assert_eq!(notes, "trials that differ from the file: 0 of 19\n");
        assert!(
            report.starts_with("node examples/groq-agent"),
            "the signer keeps its name: {report}"
        );
        assert_eq!(code, Some(1));
    }
}

#[test]
fn keeps_the_time_that_each_answer_took() {
    let mut report = parsed(&some_trials("price-check"));
    report["trials"][0]["elapsedMs"] = json!(1234);
    let (_, out, _) = rejudge("elapsed", &report.to_string());
    let again = parsed(&out);
    assert_eq!(again["trials"][0]["elapsedMs"], 1234);
    // A report from before the field existed gives 0, not an error.
    let mut old = parsed(&some_trials("price-check"));
    old["trials"][0]
        .as_object_mut()
        .unwrap()
        .remove("elapsedMs");
    let (_, out, _) = rejudge("no-elapsed", &old.to_string());
    assert_eq!(parsed(&out)["trials"][0]["elapsedMs"], 0);
}
