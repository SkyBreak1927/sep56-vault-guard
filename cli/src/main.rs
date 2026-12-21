mod rpc;
mod checks;
mod command_log;
mod interface;
mod labels;
mod markdown;
mod net;
mod preflight;
mod status;
mod summary;

use clap::Parser;
use serde::Serialize;

use checks::{CheckResult, CheckStatus};
use status::{run_tracked, StatusReporter};

const REFERENCE_VAULT_CONTRACT_ID: &str = "CAMDXP2QABDOUMU6F6WPQ5HVKVXCD4MOWPLBZF4KHIBXAD7NT3AGYTNF";
const SOURCE_ACCOUNT: &str = "alice";
const VICTIM_ACCOUNT: &str = "bob";
// The conformance sequence and the 4 adversarial checks all run concurrently
// (see main()). A `stellar` CLI transaction reads its source account's
// sequence number and submits with sequence+1, so two concurrent
// transactions from the SAME account race for that number — every
// concurrently running check is given its own account(s) purely to avoid
// that. `alice` belongs to the conformance sequence alone, which is why the
// donation attacker needs an account of its own.
const DONATION_ATTACKER_ACCOUNT: &str = "grace";

/// Exit code for a missing prerequisite. Kept distinct from 1, which keeps
/// meaning "the checks ran and at least one of them failed", so a caller can
/// tell "could not run" apart from "ran and found something".
const EXIT_PREFLIGHT_FAILED: i32 = 2;
/// Exit code when at least one check failed. A failure always wins over any
/// other status.
const EXIT_CHECKS_FAILED: i32 = 1;
/// Exit code when no check failed but at least one was inconclusive, so the
/// vault was not fully checked.
const EXIT_INCONCLUSIVE: i32 = 3;
const OVERFLOW_DEPLOYER_ACCOUNT: &str = "carol";
const ROUNDING_DEPLOYER_ACCOUNT: &str = "dave";
const ACCESS_OWNER_ACCOUNT: &str = "erin";
const ACCESS_OPERATOR_ACCOUNT: &str = "frank";

/// SEP-56 tokenized vault conformance checker.
#[derive(Parser)]
#[command(version)]
struct Cli {
    /// Contract address of the vault to check. Defaults to our own
    /// reference vault deployment.
    #[arg(long, default_value = REFERENCE_VAULT_CONTRACT_ID)]
    vault: String,

    /// Output format: human-readable text, a JSON array for programmatic
    /// consumption (e.g. by the web UI), or a Markdown report.
    #[arg(long, value_enum, default_value = "text")]
    output: OutputFormat,

    /// Optional path to write a live-updating JSON status file to, as each
    /// check starts and finishes — for a caller (e.g. a backend polling on
    /// behalf of a web client) that wants real-time, per-check progress
    /// instead of waiting for the full run to finish. When omitted, no
    /// status file is written and behavior is otherwise unchanged.
    #[arg(long)]
    status_file: Option<std::path::PathBuf>,

    /// Network of the vault. `mainnet` is read-only: nothing is signed or
    /// sent, and this version stops after preflight.
    #[arg(long, value_enum, default_value = "testnet")]
    network: NetworkChoice,

    /// Mainnet only: the RPC endpoint. Falls back to AEGIS_MAINNET_RPC_URL.
    #[arg(long)]
    rpc_url: Option<String>,

    /// Mainnet only: accepted only if it is the Mainnet passphrase.
    #[arg(long)]
    network_passphrase: Option<String>,

    /// Mainnet only: the public key (G…) simulations are made from. It must
    /// not belong to a local identity.
    #[arg(long)]
    source_address: Option<String>,

    /// Optional file to append every `stellar` command of the run to, one JSON
    /// line each.
    #[arg(long)]
    command_log: Option<std::path::PathBuf>,

    /// Optional file to write the vault summary to, as one JSON object. Written
    /// only when the summary was read (on Testnet after preflight, before the
    /// checks; on Mainnet when preflight passed).
    #[arg(long)]
    summary_file: Option<std::path::PathBuf>,
}

/// Writes `--summary-file` when one was given. A write error is a warning: the
/// summary never changes a result or an exit code.
fn write_summary_file(path: Option<&std::path::Path>, summary: &summary::VaultSummary) {
    if let Some(path) = path
        && let Err(e) = summary::write_file(path, summary)
    {
        eprintln!("[WARN] the summary file {} could not be written: {e}", path.display());
    }
}

#[derive(Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
enum NetworkChoice {
    Testnet,
    Mainnet,
}

#[derive(Clone, clap::ValueEnum)]
enum OutputFormat {
    Text,
    Json,
    Markdown,
}

/// One check's result, shaped for JSON export (`--output json`).
#[derive(Serialize)]
struct JsonCheckResult<'a> {
    name: &'a str,
    category: &'static str,
    status: &'static str,
    detail: &'a str,
    /// Only written when there is a value, so a result without one serializes
    /// exactly as before this field existed.
    #[serde(skip_serializing_if = "Option::is_none")]
    reason_code: Option<&'static str>,
    /// The `stellar` error text the tool captured for this result, when there
    /// is any. `detail` is unchanged and may still quote it. Only written when
    /// there is a value.
    #[serde(skip_serializing_if = "Option::is_none")]
    raw_error: Option<&'a str>,
    /// Structured reason, on every row that is not a PASS (see `labels`).
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<labels::Reason>,
    /// On every row: the run mode (`testnet`).
    mode: &'static str,
    /// On every row: the SEP-56 text the checks were written against.
    spec: &'static str,
    /// On every row: `target` or `temporary_copy`.
    runs_on: &'static str,
}

/// How many results ended in each status.
#[derive(Debug, PartialEq, Eq)]
struct Tally {
    total: usize,
    passed: usize,
    failed: usize,
    inconclusive: usize,
    not_applicable: usize,
}

fn tally(results: &[CheckResult]) -> Tally {
    let count = |status: CheckStatus| results.iter().filter(|r| r.status == status).count();
    Tally {
        total: results.len(),
        passed: count(CheckStatus::Pass),
        failed: count(CheckStatus::Fail),
        inconclusive: count(CheckStatus::Inconclusive),
        not_applicable: count(CheckStatus::NotApplicable),
    }
}

/// The summary line. The original part, `Summary: N checks, X passed, Y
/// failed`, never changes; `, K inconclusive` and `, L not applicable` follow
/// it only when they are above zero, so a run with only passes and failures
/// prints exactly what it always has.
fn summary_line(tally: &Tally) -> String {
    let mut line = format!(
        "Summary: {} checks, {} passed, {} failed",
        tally.total, tally.passed, tally.failed
    );
    if tally.inconclusive > 0 {
        line.push_str(&format!(", {} inconclusive", tally.inconclusive));
    }
    if tally.not_applicable > 0 {
        line.push_str(&format!(", {} not applicable", tally.not_applicable));
    }
    line
}

/// The process exit code for a finished run: 1 if any check failed, otherwise 3
/// if any was inconclusive, otherwise 0. "Not applicable" does not count
/// either way, so a run in which no check applied also exits 0; a caller that
/// reads only the exit code cannot tell that from a clean pass and has to read
/// the summary line or the JSON.
fn exit_code(tally: &Tally) -> i32 {
    if tally.failed > 0 {
        EXIT_CHECKS_FAILED
    } else if tally.inconclusive > 0 {
        EXIT_INCONCLUSIVE
    } else {
        0
    }
}

fn json_results(results: &[CheckResult]) -> Vec<JsonCheckResult<'_>> {
    results
        .iter()
        .map(|r| JsonCheckResult {
            name: &r.name,
            category: category_for(&r.name),
            status: r.status.as_report_str(),
            detail: &r.detail,
            reason_code: r.reason_code,
            raw_error: r.raw_error.as_deref(),
            reason: labels::reason_for(r),
            mode: labels::MODE,
            spec: labels::SPEC_REFERENCE,
            runs_on: labels::runs_on(&r.name),
        })
        .collect()
}

/// Classifies a check by name into the two categories documented in
/// VAULT_CHECKS.md: the 7 Positive Conformance checks validate the core
/// SEP-56 interface directly on the target vault, while the 4
/// Security/Adversarial checks deploy their own throwaway vault clones.
fn category_for(check_name: &str) -> &'static str {
    match check_name {
        "total_assets" | "deposit" | "mint" | "withdraw" | "redeem" | "convert_to_shares"
        | "convert_to_assets" => "Positive Conformance",
        "donation_attack" | "overflow_protection" | "rounding_direction"
        | "access_control_probing" => "Security/Adversarial",
        _ => "Unknown",
    }
}

/// The current time as Unix milliseconds, for the Markdown report's timestamps.
fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0)
}

/// Prints a preflight error in the chosen format and ends with exit code 2.
fn stop_at_preflight(failure: &preflight::PreflightError, output: &OutputFormat, vault: &str) -> ! {
    stop_with_summary(failure, output, vault, None)
}

/// [`stop_at_preflight`] with a summary to show first (Mainnet, after a
/// preflight that passed). The JSON payload stays the error object alone.
fn stop_with_summary(
    failure: &preflight::PreflightError,
    output: &OutputFormat,
    vault: &str,
    summary: Option<&summary::VaultSummary>,
) -> ! {
    match output {
        OutputFormat::Text => {
            if let Some(summary) = summary {
                print!("{}", summary::text_block(summary));
            }
            eprintln!("{}: {}", failure.headline(), failure.problem);
            eprintln!();
            eprintln!("{}", failure.fix);
            eprintln!();
            eprintln!("No checks were run.");
        }
        OutputFormat::Json => {
            let output = serde_json::to_string_pretty(failure)
                .expect("the preflight error is serializable");
            println!("{output}");
        }
        OutputFormat::Markdown => {
            // On stdout, like the JSON payload, so a redirect keeps the report.
            print!("{}", markdown::preflight_report(vault, env!("CARGO_PKG_VERSION"), failure, summary));
        }
    }
    std::process::exit(EXIT_PREFLIGHT_FAILED);
}

/// A flag combination clap cannot express; ends like any other usage error.
fn usage_error(message: &str) -> ! {
    use clap::CommandFactory;
    Cli::command().error(clap::error::ErrorKind::ArgumentConflict, message).exit()
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    let vault = cli.vault.as_str();
    let mainnet = cli.network == NetworkChoice::Mainnet;

    if !mainnet && (cli.rpc_url.is_some() || cli.network_passphrase.is_some() || cli.source_address.is_some()) {
        usage_error("--rpc-url, --network-passphrase and --source-address are for --network mainnet only");
    }
    // The default vault is a Testnet deployment.
    if mainnet && vault == REFERENCE_VAULT_CONTRACT_ID {
        usage_error("--network mainnet needs --vault with a Mainnet contract address");
    }

    if let Some(path) = &cli.command_log
        && let Err(e) = command_log::open(path)
    {
        let mode = if mainnet { labels::MODE_MAINNET_READ_ONLY } else { labels::MODE };
        let failure = preflight::PreflightError::command_log_unwritable(
            &path.display().to_string(),
            &e.to_string(),
            mode,
        );
        stop_at_preflight(&failure, &cli.output, vault);
    }

    if mainnet {
        let settings = preflight::MainnetSettings {
            rpc_url: preflight::resolve_rpc_url(
                cli.rpc_url.clone(),
                std::env::var("AEGIS_MAINNET_RPC_URL").ok(),
            ),
            passphrase: cli.network_passphrase.clone(),
            source_address: cli.source_address.clone(),
        };
        let outcome = preflight::run_mainnet(vault, &settings).await;
        for warning in &outcome.warnings {
            eprintln!("[WARN] {warning}");
        }
        if let Some(summary) = &outcome.summary {
            write_summary_file(cli.summary_file.as_deref(), summary);
        }
        stop_with_summary(&outcome.error, &cli.output, vault, outcome.summary.as_ref());
    }

    // Prerequisites first. A missing `stellar`, a missing identity or an
    // address that is not a contract is a problem with the environment, not a
    // finding about the vault, so it is reported on its own terms and no check
    // runs. Every account the checks below use is listed here.
    let accounts = [
        SOURCE_ACCOUNT,
        VICTIM_ACCOUNT,
        DONATION_ATTACKER_ACCOUNT,
        OVERFLOW_DEPLOYER_ACCOUNT,
        ROUNDING_DEPLOYER_ACCOUNT,
        ACCESS_OWNER_ACCOUNT,
        ACCESS_OPERATOR_ACCOUNT,
    ];
    let token_args = match preflight::run(vault, &accounts).await {
        // Warnings go to stderr in both formats, so stdout stays exactly the
        // payload a consumer parses.
        Ok(preflight) => {
            for warning in &preflight.warnings {
                eprintln!("[WARN] {warning}");
            }
            preflight.token_args
        }
        Err(failure) => stop_at_preflight(&failure, &cli.output, vault),
    };

    // The summary is read before any check, so it shows the vault as it was
    // before the conformance checks change it. Simulated reads only.
    let read_context = summary::ReadContext {
        network_name: "testnet",
        network_flags: net::testnet_flags(),
        source: SOURCE_ACCOUNT.to_string(),
    };
    let vault_summary = summary::read_summary(vault, &read_context).await;
    write_summary_file(cli.summary_file.as_deref(), &vault_summary);

    let started_ms = now_ms();
    let status_reporter = StatusReporter::new(cli.status_file.clone(), vault).await;

    // The 7 Positive Conformance checks all read and mutate the SAME live
    // target vault and assert exact total_assets deltas (or, for the two
    // convert_* checks, that total_assets is unchanged) — running them
    // concurrently with each other would let one check's deposit or
    // withdrawal land inside another's before/after window and produce a
    // false FAIL. So they stay strictly sequential, in this order, on this
    // one account.
    let conformance = async {
        let total_assets = run_tracked(
            &status_reporter,
            "total_assets",
            checks::check_total_assets(vault, SOURCE_ACCOUNT),
        )
        .await;
        let deposit =
            run_tracked(&status_reporter, "deposit", checks::check_deposit(vault, SOURCE_ACCOUNT))
                .await;
        let mint =
            run_tracked(&status_reporter, "mint", checks::check_mint(vault, SOURCE_ACCOUNT)).await;
        let withdraw = run_tracked(
            &status_reporter,
            "withdraw",
            checks::check_withdraw(vault, SOURCE_ACCOUNT),
        )
        .await;
        let redeem =
            run_tracked(&status_reporter, "redeem", checks::check_redeem(vault, SOURCE_ACCOUNT))
                .await;
        let convert_to_shares = run_tracked(
            &status_reporter,
            "convert_to_shares",
            checks::check_convert_to_shares(vault, SOURCE_ACCOUNT),
        )
        .await;
        let convert_to_assets = run_tracked(
            &status_reporter,
            "convert_to_assets",
            checks::check_convert_to_assets(vault, SOURCE_ACCOUNT),
        )
        .await;
        [total_assets, deposit, mint, withdraw, redeem, convert_to_shares, convert_to_assets]
    };

    // The 4 Security/Adversarial checks are the opposite: each deploys and
    // operates entirely on its own throwaway vault clone and only *reads* the
    // target vault (wasm hash, asset, decimals), so none of them touch the
    // target vault's state or each other's. They therefore run concurrently
    // with each other AND with the conformance sequence above — the overlap
    // is where the time goes, since every check is a chain of network round
    // trips. See the account constants above for how the sequence-number race
    // this would otherwise cause is avoided. Each is wrapped in `run_tracked`,
    // so its status file entry updates the instant *that* check finishes.
    let security = async {
        tokio::join!(
            run_tracked(
                &status_reporter,
                "donation_attack",
                checks::check_donation_attack(vault, DONATION_ATTACKER_ACCOUNT, VICTIM_ACCOUNT),
            ),
            run_tracked(
                &status_reporter,
                "overflow_protection",
                checks::check_overflow_protection(vault, OVERFLOW_DEPLOYER_ACCOUNT),
            ),
            run_tracked(
                &status_reporter,
                "rounding_direction",
                checks::check_rounding_direction(vault, ROUNDING_DEPLOYER_ACCOUNT),
            ),
            run_tracked(
                &status_reporter,
                "access_control_probing",
                checks::check_access_control_probing(
                    vault,
                    ACCESS_OWNER_ACCOUNT,
                    ACCESS_OPERATOR_ACCOUNT,
                    &token_args,
                ),
            ),
        )
    };

    let (
        conformance_results,
        (
            donation_attack_result,
            overflow_protection_result,
            rounding_direction_result,
            access_control_probing_result,
        ),
    ) = tokio::join!(conformance, security);

    let results: Vec<CheckResult> = conformance_results
        .into_iter()
        .chain([
            donation_attack_result,
            overflow_protection_result,
            rounding_direction_result,
            access_control_probing_result,
        ])
        .collect();

    let completed_ms = now_ms();
    let tally = tally(&results);

    match cli.output {
        OutputFormat::Text => {
            print!("{}", summary::text_block(&vault_summary));
            for result in &results {
                println!(
                    "[{}] {} - {}",
                    result.status.as_report_str(),
                    result.name,
                    result.detail
                );
            }
            println!("{}", summary_line(&tally));
        }
        OutputFormat::Json => {
            let output = serde_json::to_string_pretty(&json_results(&results))
                .expect("results are serializable");
            println!("{output}");
        }
        OutputFormat::Markdown => {
            let info = markdown::RunInfo {
                vault,
                cli_version: env!("CARGO_PKG_VERSION"),
                started_ms,
                completed_ms,
                summary: Some(&vault_summary),
            };
            print!("{}", markdown::run_report(&info, &results));
        }
    }

    let code = exit_code(&tally);
    if code != 0 {
        std::process::exit(code);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result(name: &str, status: CheckStatus, reason_code: Option<&'static str>) -> CheckResult {
        CheckResult {
            name: name.to_string(),
            status,
            reason_code,
            detail: format!("detail for {name}"),
            raw_error: None,
            fail_reason: None,
        }
    }

    #[test]
    fn json_writes_raw_error_after_reason_code_only_when_there_is_one() {
        let mut r = result("deposit", CheckStatus::Inconclusive, Some("unclassified_error"));
        r.raw_error = Some("error: something".to_string());
        let json = serde_json::to_string(&json_results(&[r])).unwrap();
        assert_eq!(
            json,
            r#"[{"name":"deposit","category":"Positive Conformance","status":"INCONCLUSIVE","detail":"detail for deposit","reason_code":"unclassified_error","raw_error":"error: something","reason":{"code":"unclassified_error","message":"A call failed for a reason the tool could not classify. Not a finding about the vault. See detail. raw_error holds the error text when the CLI printed any, and is absent when it printed none."},"mode":"testnet","spec":"SEP-0056 v0.1.2 (Draft)","runs_on":"target"}]"#
        );
    }

    #[test]
    fn json_fail_rows_get_a_reason_but_still_no_reason_code() {
        let results = [
            result("deposit", CheckStatus::Fail, None),
            result("donation_attack", CheckStatus::Fail, None),
        ];
        let json: serde_json::Value = serde_json::to_value(json_results(&results)).unwrap();
        assert_eq!(json[0]["reason"]["code"], "behavior_mismatch");
        assert_eq!(json[0]["runs_on"], "target");
        assert_eq!(json[1]["reason"]["code"], "security_finding");
        assert_eq!(json[1]["runs_on"], "temporary_copy");
        for row in json.as_array().unwrap() {
            assert!(row.get("reason_code").is_none());
            assert_eq!(row["mode"], "testnet");
            assert_eq!(row["spec"], "SEP-0056 v0.1.2 (Draft)");
        }
    }

    #[test]
    fn report_strings_for_all_four_statuses() {
        assert_eq!(CheckStatus::Pass.as_report_str(), "PASS");
        assert_eq!(CheckStatus::Fail.as_report_str(), "FAIL");
        assert_eq!(CheckStatus::Inconclusive.as_report_str(), "INCONCLUSIVE");
        assert_eq!(CheckStatus::NotApplicable.as_report_str(), "NOT_APPLICABLE");
    }

    #[test]
    fn json_omits_reason_code_when_there_is_none() {
        let results = [result("deposit", CheckStatus::Pass, None)];
        let json = serde_json::to_string(&json_results(&results)).unwrap();
        assert_eq!(
            json,
            r#"[{"name":"deposit","category":"Positive Conformance","status":"PASS","detail":"detail for deposit","mode":"testnet","spec":"SEP-0056 v0.1.2 (Draft)","runs_on":"target"}]"#
        );
        assert!(!json.contains("reason_code"));
        assert!(!json.contains("\"reason\""), "a PASS has no reason");
    }

    #[test]
    fn json_writes_reason_code_when_there_is_one() {
        let results = [result(
            "donation_attack",
            CheckStatus::Inconclusive,
            Some("insufficient_token_balance"),
        )];
        let json = serde_json::to_string(&json_results(&results)).unwrap();
        assert_eq!(
            json,
            r#"[{"name":"donation_attack","category":"Security/Adversarial","status":"INCONCLUSIVE","detail":"detail for donation_attack","reason_code":"insufficient_token_balance","reason":{"code":"insufficient_token_balance","message":"A test account holds too little of the vault's underlying asset. Fund it and run again. Not a finding about the vault."},"mode":"testnet","spec":"SEP-0056 v0.1.2 (Draft)","runs_on":"temporary_copy"}]"#
        );
    }

    #[test]
    fn tally_counts_a_mix_of_statuses() {
        let results = [
            result("total_assets", CheckStatus::Pass, None),
            result("deposit", CheckStatus::Pass, None),
            result("mint", CheckStatus::Fail, None),
            result("withdraw", CheckStatus::Inconclusive, Some("x")),
            result("redeem", CheckStatus::NotApplicable, Some("y")),
            result("convert_to_shares", CheckStatus::Inconclusive, Some("x")),
        ];
        assert_eq!(
            tally(&results),
            Tally { total: 6, passed: 2, failed: 1, inconclusive: 2, not_applicable: 1 }
        );
    }

    #[test]
    fn failed_comes_from_fail_not_from_total_minus_passed() {
        // Under the old `total - passed` rule this would report 3 failed.
        let results = [
            result("total_assets", CheckStatus::Pass, None),
            result("deposit", CheckStatus::Inconclusive, Some("x")),
            result("mint", CheckStatus::NotApplicable, Some("y")),
            result("withdraw", CheckStatus::Fail, None),
        ];
        let t = tally(&results);
        assert_eq!(t.failed, 1);
        assert_eq!(
            summary_line(&t),
            "Summary: 4 checks, 1 passed, 1 failed, 1 inconclusive, 1 not applicable"
        );
    }

    #[test]
    fn summary_line_for_passes_and_fails_only_keeps_its_shape() {
        let results = [
            result("total_assets", CheckStatus::Pass, None),
            result("deposit", CheckStatus::Fail, None),
        ];
        assert_eq!(summary_line(&tally(&results)), "Summary: 2 checks, 1 passed, 1 failed");
    }

    fn tally_of(statuses: &[CheckStatus]) -> Tally {
        let results: Vec<CheckResult> = statuses
            .iter()
            .enumerate()
            .map(|(i, status)| result(&format!("check_{i}"), *status, None))
            .collect();
        tally(&results)
    }

    #[test]
    fn a_failure_wins_over_an_inconclusive_result() {
        let t = tally_of(&[CheckStatus::Pass, CheckStatus::Fail, CheckStatus::Inconclusive]);
        assert_eq!(exit_code(&t), 1);
    }

    #[test]
    fn inconclusive_without_a_failure_exits_3() {
        let t = tally_of(&[CheckStatus::Pass, CheckStatus::Inconclusive, CheckStatus::NotApplicable]);
        assert_eq!(exit_code(&t), 3);
    }

    #[test]
    fn not_applicable_alone_exits_0() {
        let t = tally_of(&[CheckStatus::Pass, CheckStatus::NotApplicable, CheckStatus::NotApplicable]);
        assert_eq!(exit_code(&t), 0);
        // A run in which nothing applied exits 0 as well.
        let none = tally_of(&[CheckStatus::NotApplicable, CheckStatus::NotApplicable]);
        assert_eq!(exit_code(&none), 0);
    }

    #[test]
    fn passes_alone_exit_0_and_failures_alone_exit_1() {
        assert_eq!(exit_code(&tally_of(&[CheckStatus::Pass, CheckStatus::Pass])), 0);
        assert_eq!(exit_code(&tally_of(&[CheckStatus::Pass, CheckStatus::Fail])), 1);
    }

    #[test]
    fn the_exit_codes_are_the_documented_ones() {
        assert_eq!(EXIT_CHECKS_FAILED, 1);
        assert_eq!(EXIT_PREFLIGHT_FAILED, 2);
        assert_eq!(EXIT_INCONCLUSIVE, 3);
    }

    #[test]
    fn the_summary_line_adds_counts_only_when_they_are_above_zero() {
        let only_inconclusive = tally_of(&[CheckStatus::Pass, CheckStatus::Inconclusive]);
        assert_eq!(
            summary_line(&only_inconclusive),
            "Summary: 2 checks, 1 passed, 0 failed, 1 inconclusive"
        );
        let only_not_applicable = tally_of(&[CheckStatus::Pass, CheckStatus::NotApplicable]);
        assert_eq!(
            summary_line(&only_not_applicable),
            "Summary: 2 checks, 1 passed, 0 failed, 1 not applicable"
        );
    }

    #[test]
    fn the_original_summary_pattern_still_matches_every_summary_line() {
        // What a consumer written against the original line looks for.
        let original = |line: &str| -> Option<(usize, usize, usize)> {
            let rest = line.strip_prefix("Summary: ")?;
            let mut parts = rest.split(", ");
            let total = parts.next()?.strip_suffix(" checks")?.parse().ok()?;
            let passed = parts.next()?.strip_suffix(" passed")?.parse().ok()?;
            let failed = parts.next()?.strip_suffix(" failed")?.parse().ok()?;
            Some((total, passed, failed))
        };
        let mixed = tally_of(&[
            CheckStatus::Pass,
            CheckStatus::Fail,
            CheckStatus::Inconclusive,
            CheckStatus::NotApplicable,
        ]);
        assert_eq!(original(&summary_line(&mixed)), Some((4, 1, 1)));
        let plain = tally_of(&[CheckStatus::Pass, CheckStatus::Fail]);
        assert_eq!(original(&summary_line(&plain)), Some((2, 1, 1)));
    }
}
