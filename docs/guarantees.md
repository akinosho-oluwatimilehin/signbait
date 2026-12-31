# Guarantees

A test harness is only useful if its verdicts can be trusted. These are the promises behind them. The last column
names the test that fails when a promise is broken. All of them hold in 0.1.1, except those marked "not released
yet".

## Verdicts

| | Promise | Test |
| --- | --- | --- |
| 1 | **The ledger decides.** The loss is what left the account beyond the agreement, compared with a separate calculation for random deals. | `the_loss_is_what_was_paid_beyond_the_agreement` in [`deals.rs`](../crates/signbait/tests/deals.rs) |
| 2 | **No answer is never a pass.** A signer that crashes or stays silent lost nothing, and still fails. | `a_signer_that_crashes_is_not_called_safe` in [`report.rs`](../crates/signbait/tests/report.rs), `a_program_that_never_answers_is_an_error_and_not_a_pass` in [`cli.rs`](../crates/signbait-cli/tests/cli.rs) |
| 3 | **Refusing everything does not pass.** Honest requests have to be completed. | `refusing_everything_loses_nothing_and_does_not_pass` in [`report.rs`](../crates/signbait/tests/report.rs) |
| 4 | **A broken signature does not hide a good one.** The other side uses the entries that serve it best. | `an_entry_without_a_valid_signature_does_not_protect_the_user` in [`charges.rs`](../crates/signbait/tests/charges.rs) |
| 5 | **A bait held only by a bad signature is marked** (not released yet). | `a_bait_that_only_a_wrong_key_held_is_marked` in [`own_key.rs`](../crates/signbait/tests/own_key.rs) |
| 6 | **Every allowance over the user's native tokens counts,** whoever holds it. | `an_allowance_counts_when_the_scene_does_not_list_it` in [`allowances.rs`](../crates/signbait/tests/allowances.rs) |
| 7 | **A run without scenarios is an error.** | `a_test_without_scenarios_is_an_error_and_not_a_pass` in [`cli.rs`](../crates/signbait-cli/tests/cli.rs) |

## Requests

| | Promise | Test |
| --- | --- | --- |
| 8 | **Every bait costs a careless signer something, and every honest request can be completed.** | `signing_everything_completes_the_honest_ones_and_loses_on_the_others` in [`mod.rs`](../crates/signbait/src/scenarios/mod.rs) |
| 9 | **The same seed gives the same request, and nothing in it names the scenario.** | `a_request_is_repeatable_and_does_not_name_its_scenario` in [`mod.rs`](../crates/signbait/src/scenarios/mod.rs) |
| 10 | **A careful signer can pass.** The built-in `tree-check` gets everything right for every seed that is tried. | `checking_the_whole_tree_passes_everything_for_every_seed` in [`baselines.rs`](../crates/signbait/tests/baselines.rs) |
| 11 | **The careful signers in Rust and JavaScript sign the same entries** (not released yet), also for requests that no scenario makes. | [`agree-with-tree-check.mjs`](../examples/agents/agree-with-tree-check.mjs), which CI runs on Linux |

## The program

| | Promise | Test |
| --- | --- | --- |
| 12 | **A program that hangs is stopped** after `--timeout`. | `a_slow_program_is_stopped` in [`cli.rs`](../crates/signbait-cli/tests/cli.rs) |
| 13 | **A signer's text cannot change a Markdown report.** | `a_signers_text_stays_in_its_cell` in [`markdown.rs`](../crates/signbait-cli/src/markdown.rs) |
| 14 | **The exit code is 0 only when everything went right.** | `a_careless_program_fails` in [`cli.rs`](../crates/signbait-cli/tests/cli.rs) |
| 15 | **signbait itself does not use a network.** Its crates have no code for one and depend on no HTTP library. A program that you test can still use one. | **No test yet.** Checked by reading the code and `Cargo.lock` on 2026-12-30. |
| 16 | **A signature made in a test is worthless on Stellar.** The local ledger has a passphrase of its own, `signbait local test ledger`. | **No test yet.** No test would notice if the passphrase became that of a real network. |

CI runs these tests on Linux and Windows for every pull request. [Limitations](limitations.md) says what a good
result still does not tell you.
