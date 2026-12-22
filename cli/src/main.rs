mod rpc;
mod checks;
mod command_log;
mod compare;
mod interface;
mod labels;
mod mainnet_copy;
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

    /// Network of the vault. `mainnet` is always read-only: nothing is signed
    /// or sent, and no option allows a call that changes state there.
    #[arg(long, value_enum, default_value = "testnet")]
    network: NetworkChoice,

    /// Read-only mode: the target vault is only read, and deposit, mint,
    /// withdraw and redeem are simulated on it with --send=no. On Testnet the 4
    /// security checks still run on a temporary copy. Always on with
    /// --network mainnet.
    #[arg(long)]
    read_only: bool,

    /// Read-only mode: a public key (G…) that holds the vault's underlying
    /// asset, the source of the simulated deposit and mint. On Testnet it
    /// defaults to the address of `alice`; on Mainnet it must not be a local
    /// identity, and without it those two checks are INCONCLUSIVE.
    #[arg(long)]
    depositor: Option<String>,

    /// Read-only mode: a public key (G…) that holds shares of the vault, the
    /// source of the simulated withdraw and redeem. Same defaults and rules as
    /// --depositor.
    #[arg(long)]
    holder: Option<String>,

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

    /// Mainnet only: do not make the Testnet copy of the vault's code. The 4
    /// security checks are then NOT_APPLICABLE.
    #[arg(long)]
    skip_security_copy: bool,

    /// Optional file to append every `stellar` command of the run to, one JSON
    /// line each.
    #[arg(long)]
    command_log: Option<std::path::PathBuf>,

    /// Optional file to write the vault summary to, as one JSON object. Written
    /// only when the summary was read (on Testnet after preflight, before the
    /// checks; on Mainnet when preflight passed).
    #[arg(long)]
    summary_file: Option<std::path::PathBuf>,

    /// Testnet only: simulate each deposit, mint, withdraw and redeem on the
    /// target vault right before the real transaction and write both results to
    /// --compare-file. Changes no result and no exit code.
    #[arg(long, hide = true, requires = "compare_file")]
    compare_simulation: bool,

    /// The file --compare-simulation appends one JSON line per transaction to.
    #[arg(long, hide = true, requires = "compare_simulation")]
    compare_file: Option<std::path::PathBuf>,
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
    /// On every row: the run mode (`testnet`, `testnet_read_only`,
    /// `mainnet_read_only`).
    mode: &'static str,
    /// On every row: the SEP-56 text the checks were written against.
    spec: &'static str,
    /// On every row: `target`, `temporary_copy`, or `simulation` (a write
    /// function simulated in a read-only mode).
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

#[cfg(test)]
fn json_results(results: &[CheckResult]) -> Vec<JsonCheckResult<'_>> {
    json_results_in(labels::MODE, results)
}

/// [`json_results`] for a run in `mode`.
fn json_results_in<'a>(mode: &'static str, results: &'a [CheckResult]) -> Vec<JsonCheckResult<'a>> {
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
            mode,
            spec: labels::SPEC_REFERENCE,
            runs_on: labels::runs_on_in(mode, &r.name),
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
    match output {
        OutputFormat::Text => {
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
            print!("{}", markdown::preflight_report(vault, env!("CARGO_PKG_VERSION"), failure, None));
        }
    }
    std::process::exit(EXIT_PREFLIGHT_FAILED);
}

/// A flag combination clap cannot express; ends like any other usage error.
fn usage_error(message: &str) -> ! {
    use clap::CommandFactory;
    Cli::command().error(clap::error::ErrorKind::ArgumentConflict, message).exit()
}

/// The run mode: Mainnet is always read-only; Testnet is read-only with
/// `--read-only`.
fn run_mode(mainnet: bool, read_only: bool) -> &'static str {
    if mainnet {
        labels::MODE_MAINNET_READ_ONLY
    } else if read_only {
        labels::MODE_TESTNET_READ_ONLY
    } else {
        labels::MODE
    }
}

/// What the read-only checks are simulated against and from.
struct ReadOnlyPlan {
    /// `--network testnet`, or the Mainnet RPC URL and passphrase.
    network: Vec<String>,
    /// The public key the reads of checks 1, 6 and 7 are simulated from.
    reader: String,
    depositor: Option<String>,
    holder: Option<String>,
}

/// The 7 conformance checks in the read-only mode, in their fixed order and
/// one after another. Every call to the target is a simulation with
/// `--send=no`.
async fn read_only_conformance(vault: &str, plan: &ReadOnlyPlan, reporter: &StatusReporter) -> [CheckResult; 7] {
    let reader = checks::Caller::Simulate { source: &plan.reader, network: &plan.network };
    let inputs = checks::SimulationInputs {
        network: &plan.network,
        depositor: plan.depositor.as_deref(),
        holder: plan.holder.as_deref(),
    };
    let total_assets = run_tracked(reporter, "total_assets", checks::check_total_assets_by(vault, &reader)).await;
    let deposit = run_tracked(reporter, "deposit", checks::check_deposit_simulated(vault, &inputs)).await;
    let mint = run_tracked(reporter, "mint", checks::check_mint_simulated(vault, &inputs)).await;
    let withdraw = run_tracked(reporter, "withdraw", checks::check_withdraw_simulated(vault, &inputs)).await;
    let redeem = run_tracked(reporter, "redeem", checks::check_redeem_simulated(vault, &inputs)).await;
    let convert_to_shares =
        run_tracked(reporter, "convert_to_shares", checks::check_convert_to_shares_by(vault, &reader)).await;
    let convert_to_assets =
        run_tracked(reporter, "convert_to_assets", checks::check_convert_to_assets_by(vault, &reader)).await;
    [total_assets, deposit, mint, withdraw, redeem, convert_to_shares, convert_to_assets]
}

/// The Testnet identities the 4 security checks of a Mainnet run use, the same
/// as on Testnet.
const COPY_ACCOUNTS: mainnet_copy::Accounts<'static> = mainnet_copy::Accounts {
    attacker: DONATION_ATTACKER_ACCOUNT,
    victim: VICTIM_ACCOUNT,
    overflow: OVERFLOW_DEPLOYER_ACCOUNT,
    rounding: ROUNDING_DEPLOYER_ACCOUNT,
    owner: ACCESS_OWNER_ACCOUNT,
    operator: ACCESS_OPERATOR_ACCOUNT,
};

/// Prints the results in the chosen format and ends the process with the exit
/// code of [`exit_code`].
fn finish(cli: &Cli, info: &markdown::RunInfo<'_>, vault_summary: &summary::VaultSummary, results: &[CheckResult]) {
    let tally = tally(results);
    match cli.output {
        OutputFormat::Text => {
            print!("{}", summary::text_block(vault_summary));
            if labels::is_read_only(info.mode) {
                println!("Mode: {} (the target vault is read, and its write functions are simulated with --send=no)", info.mode);
            }
            for result in results {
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
            let output = serde_json::to_string_pretty(&json_results_in(info.mode, results))
                .expect("results are serializable");
            println!("{output}");
        }
        OutputFormat::Markdown => {
            print!("{}", markdown::run_report(info, results));
        }
    }

    let code = exit_code(&tally);
    if code != 0 {
        std::process::exit(code);
    }
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    let vault = cli.vault.as_str();
    let mainnet = cli.network == NetworkChoice::Mainnet;
    let read_only = mainnet || cli.read_only;
    let mode = run_mode(mainnet, read_only);

    if !mainnet && (cli.rpc_url.is_some() || cli.network_passphrase.is_some() || cli.source_address.is_some()) {
        usage_error("--rpc-url, --network-passphrase and --source-address are for --network mainnet only");
    }
    if !mainnet && cli.skip_security_copy {
        usage_error("--skip-security-copy is for --network mainnet only");
    }
    if !read_only && (cli.depositor.is_some() || cli.holder.is_some()) {
        usage_error("--depositor and --holder are for --read-only or --network mainnet only");
    }
    // It needs the real transactions, so there is nothing to compare in a
    // read-only mode, and on Mainnet no transaction exists at all.
    if read_only && cli.compare_simulation {
        usage_error("--compare-simulation is for a normal Testnet run only, not for --read-only or --network mainnet");
    }
    // On Mainnet a malformed address is a preflight error (mainnet_address_refused).
    if !mainnet {
        for (flag, given) in [("--depositor", &cli.depositor), ("--holder", &cli.holder)] {
            if given.as_deref().is_some_and(|a| !net::is_public_key(a)) {
                usage_error(&format!("{flag} takes a public key (G…)"));
            }
        }
    }
    // The default vault is a Testnet deployment.
    if mainnet && vault == REFERENCE_VAULT_CONTRACT_ID {
        usage_error("--network mainnet needs --vault with a Mainnet contract address");
    }

    if let Some(path) = &cli.command_log
        && let Err(e) = command_log::open(path)
    {
        let failure = preflight::PreflightError::command_log_unwritable(
            &path.display().to_string(),
            &e.to_string(),
            mode,
        );
        stop_at_preflight(&failure, &cli.output, vault);
    }

    if let Some(path) = &cli.compare_file
        && let Err(e) = compare::open(path, vault)
    {
        usage_error(&format!("--compare-file {} could not be opened: {e}", path.display()));
    }

    if mainnet {
        let settings = preflight::MainnetSettings {
            rpc_url: preflight::resolve_rpc_url(
                cli.rpc_url.clone(),
                std::env::var("AEGIS_MAINNET_RPC_URL").ok(),
            ),
            passphrase: cli.network_passphrase.clone(),
            source_address: cli.source_address.clone(),
            depositor: cli.depositor.clone(),
            holder: cli.holder.clone(),
        };
        let outcome = preflight::run_mainnet(vault, &settings).await;
        for warning in &outcome.warnings {
            eprintln!("[WARN] {warning}");
        }
        let ready = match outcome.result {
            Ok(ready) => ready,
            Err(failure) => stop_at_preflight(&failure, &cli.output, vault),
        };
        write_summary_file(cli.summary_file.as_deref(), &ready.summary);

        let plan = ReadOnlyPlan {
            network: ready.context.network_flags.clone(),
            reader: ready.context.source.clone(),
            depositor: settings.depositor,
            holder: settings.holder,
        };
        let started_ms = now_ms();
        let reporter = StatusReporter::with_mode(cli.status_file.clone(), vault, mode).await;
        // On Mainnet every call is a read or a simulation that the gate in
        // `run_stellar` lets through. The security checks send transactions on
        // Testnet only, to a copy of the vault's code (`mainnet_copy.rs`), so
        // the two groups share no account and run at the same time.
        let (conformance, security) = tokio::join!(
            read_only_conformance(vault, &plan, &reporter),
            mainnet_copy::security_checks(vault, &ready, &COPY_ACCOUNTS, cli.skip_security_copy, &reporter),
        );
        let results: Vec<CheckResult> = conformance.into_iter().chain(security).collect();
        let info = markdown::RunInfo {
            vault,
            cli_version: env!("CARGO_PKG_VERSION"),
            started_ms,
            completed_ms: now_ms(),
            summary: Some(&ready.summary),
            mode,
        };
        finish(&cli, &info, &ready.summary, &results);
        return;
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
    let (token_args, constructor) = match preflight::run(vault, &accounts).await {
        // Warnings go to stderr in both formats, so stdout stays exactly the
        // payload a consumer parses.
        Ok(preflight) => {
            for warning in &preflight.warnings {
                eprintln!("[WARN] {warning}");
            }
            (preflight.token_args, preflight.constructor)
        }
        Err(mut failure) => {
            failure.mode = mode;
            stop_at_preflight(&failure, &cli.output, vault)
        }
    };

    // Testnet read-only: the reads and simulations are made from `alice`'s
    // public address unless other addresses were given.
    let read_only_plan = if read_only {
        let alice = match preflight::identity_address(SOURCE_ACCOUNT).await {
            Ok(address) => address,
            Err(mut failure) => {
                failure.mode = mode;
                stop_at_preflight(&failure, &cli.output, vault)
            }
        };
        Some(ReadOnlyPlan {
            network: net::testnet_flags(),
            depositor: Some(cli.depositor.clone().unwrap_or_else(|| alice.clone())),
            holder: Some(cli.holder.clone().unwrap_or_else(|| alice.clone())),
            reader: alice,
        })
    } else {
        None
    };

    // The summary is read before any check, so it shows the vault as it was
    // before the conformance checks change it. Simulated reads only.
    let read_context = summary::ReadContext {
        network_name: "testnet",
        mode,
        network_flags: net::testnet_flags(),
        source: SOURCE_ACCOUNT.to_string(),
    };
    let vault_summary = summary::read_summary(vault, &read_context).await;
    write_summary_file(cli.summary_file.as_deref(), &vault_summary);

    let started_ms = now_ms();
    let status_reporter = StatusReporter::with_mode(cli.status_file.clone(), vault, mode).await;

    // The 7 Positive Conformance checks all read and mutate the SAME live
    // target vault and assert exact total_assets deltas (or, for the two
    // convert_* checks, that total_assets is unchanged) — running them
    // concurrently with each other would let one check's deposit or
    // withdrawal land inside another's before/after window and produce a
    // false FAIL. So they stay strictly sequential, in this order, on this
    // one account.
    let conformance = async {
        if let Some(plan) = &read_only_plan {
            return read_only_conformance(vault, plan, &status_reporter).await;
        }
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
    //
    // Those reads of the target are the same for all four, so they are made
    // once, first; when they end in an error, each of the four reports it and
    // nothing is deployed. The conformance sequence does not wait for them.
    let security = async {
        let target = checks::read_target(vault, DONATION_ATTACKER_ACCOUNT, read_only, &constructor).await;
        tokio::join!(
            run_tracked(
                &status_reporter,
                "donation_attack",
                checks::check_donation_attack(&target, DONATION_ATTACKER_ACCOUNT, VICTIM_ACCOUNT),
            ),
            run_tracked(
                &status_reporter,
                "overflow_protection",
                checks::check_overflow_protection(&target, OVERFLOW_DEPLOYER_ACCOUNT),
            ),
            run_tracked(
                &status_reporter,
                "rounding_direction",
                checks::check_rounding_direction(&target, ROUNDING_DEPLOYER_ACCOUNT),
            ),
            run_tracked(
                &status_reporter,
                "access_control_probing",
                checks::check_access_control_probing(
                    &target,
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

    let info = markdown::RunInfo {
        vault,
        cli_version: env!("CARGO_PKG_VERSION"),
        started_ms,
        completed_ms: now_ms(),
        summary: Some(&vault_summary),
        mode,
    };
    finish(&cli, &info, &vault_summary, &results);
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

    // ---- read-only mode (D1 PR 4) ------------------------------------------

    use crate::rpc::testing;

    const VAULT: &str = "CAMDXP2QABDOUMU6F6WPQ5HVKVXCD4MOWPLBZF4KHIBXAD7NT3AGYTNF";
    const ASSET: &str = "CCNIPWVKCN225GVSFC77LBI6Y4TZLQRR3LUTS7JLGBXED3Y2PMDI6SSG";
    /// Public keys only; no secret exists for either in this repository.
    const DEPOSITOR: &str = "GADM7IRJPB5WVSD5CGLEMMWHWUP7TPCX63F75FWXOYU3UWVYHA4LNNF6";
    const HOLDER: &str = "GBVI2LKJ6MP2QAHQGCTIHLZSHUSFZ27JFRXOKCJ7OCJOKN3OGLX6AUW7";

    /// What the fake `stellar` answers: every preview and every simulated write
    /// returns 7, so they match; `holder_shares` is the holder's share balance.
    fn fake_vault(holder_shares: &'static str, deposit_returns: &'static str) -> impl FnMut(&[String]) -> Result<String, rpc::RpcError> {
        move |args| {
            let split = args.iter().position(|a| a == "--").unwrap_or(args.len());
            let function = args.get(split + 1).map(String::as_str).unwrap_or("");
            Ok(match (args.get(1).map(String::as_str), function) {
                (Some("deploy"), _) => "CCOPYAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".to_string(),
                (Some("info"), _) => "ab".repeat(32),
                (_, "total_assets" | "total_supply") => "\"1000000000\"".to_string(),
                (_, f) if f.starts_with("max_") => "\"170141183460469231731687303715884105727\"".to_string(),
                (_, "convert_to_shares" | "convert_to_assets") => "\"4000000\"".to_string(),
                (_, "balance") => format!("\"{holder_shares}\""),
                (_, "query_asset") => format!("\"{ASSET}\""),
                (_, "decimals") => "7".to_string(),
                (_, "deposit") => format!("\"{deposit_returns}\""),
                _ => "\"7\"".to_string(),
            })
        }
    }

    fn plan(network: Vec<String>, depositor: Option<&str>, holder: Option<&str>) -> ReadOnlyPlan {
        ReadOnlyPlan {
            network,
            reader: DEPOSITOR.to_string(),
            depositor: depositor.map(str::to_string),
            holder: holder.map(str::to_string),
        }
    }

    async fn conformance_in(plan: &ReadOnlyPlan, mode: &'static str) -> Vec<CheckResult> {
        let reporter = StatusReporter::with_mode(None, VAULT, mode).await;
        read_only_conformance(VAULT, plan, &reporter).await.into_iter().collect()
    }

    /// The `invoke` lists among `calls` whose `--id` is `contract`.
    fn invokes_of<'a>(calls: &'a [Vec<String>], contract: &str) -> Vec<&'a Vec<String>> {
        calls
            .iter()
            .filter(|c| c.get(1).map(String::as_str) == Some("invoke"))
            .filter(|c| c.windows(2).any(|w| w[0] == "--id" && w[1] == contract))
            .collect()
    }

    fn assert_simulated(call: &[String]) {
        let split = call.iter().position(|a| a == "--").unwrap();
        assert_eq!(call[..split].iter().filter(|a| *a == "--send=no").count(), 1, "{call:?}");
    }

    #[tokio::test]
    async fn testnet_read_only_conformance_only_simulates_on_the_target() {
        testing::install(fake_vault("100000000", "7"));
        let results = conformance_in(&plan(net::testnet_flags(), Some(DEPOSITOR), Some(HOLDER)), labels::MODE_TESTNET_READ_ONLY).await;
        let calls = testing::take_calls();
        for r in &results {
            assert_eq!(r.status, CheckStatus::Pass, "{}: {}", r.name, r.detail);
        }
        assert!(!calls.is_empty());
        for call in &calls {
            assert_eq!(call[1], "invoke", "only invokes, no deploy or upload: {call:?}");
            assert_simulated(call);
            assert!(net::is_testnet_class(call), "{call:?}");
        }
        // The four write functions were simulated, from the given addresses.
        for (function, source) in [("deposit", DEPOSITOR), ("mint", DEPOSITOR), ("withdraw", HOLDER), ("redeem", HOLDER)] {
            let call = calls.iter().find(|c| c.iter().any(|a| a == function) && c.last().map(String::as_str) == Some(source)).unwrap_or_else(|| panic!("{function} was not simulated"));
            let at = call.iter().position(|a| a == "--source-account").unwrap();
            assert_eq!(call[at + 1], source);
        }
        assert!(results[1].detail.contains("Simulated with --send=no"), "{}", results[1].detail);
    }

    /// SOW 2: on the Mainnet path no command signs, sends, deploys or uploads.
    #[tokio::test]
    async fn mainnet_read_only_checks_never_sign_or_submit() {
        testing::install(fake_vault("100000000", "7"));
        let network = net::mainnet_flags("https://rpc.example.org");
        let results = conformance_in(&plan(network, Some(DEPOSITOR), Some(HOLDER)), labels::MODE_MAINNET_READ_ONLY).await;
        let calls = testing::take_calls();
        assert!(results.iter().all(|r| r.status == CheckStatus::Pass));
        for call in &calls {
            assert_eq!(net::mainnet_policy(call), Ok(()), "{call:?}");
            assert!(!net::is_testnet_class(call), "{call:?}");
            assert_simulated(call);
            for forbidden in ["deploy", "upload", "install", "tx", "keys", "--send=yes", "--build-only"] {
                assert!(!call.iter().any(|a| a == forbidden), "{forbidden}: {call:?}");
            }
        }
    }

    /// Decision 5 of 22 Dec 2026: a Testnet side that is not ready ends the 4
    /// security checks only.
    #[tokio::test]
    async fn on_mainnet_the_other_checks_run_when_testnet_is_not_ready() {
        let spec = include_str!("../testdata/interface/reference.json");
        let context = summary::ReadContext {
            network_name: "mainnet",
            mode: labels::MODE_MAINNET_READ_ONLY,
            network_flags: net::mainnet_flags("https://rpc.example.org"),
            source: DEPOSITOR.to_string(),
        };
        let mut vault = fake_vault("100000000", "7");
        testing::install(move |args| if args[0] == "keys" { Err(silent_failure()) } else { vault(args) });
        let ready = preflight::MainnetReady {
            summary: summary::read_summary(VAULT, &context).await,
            token_args: interface::token_arg_names(spec),
            constructor: interface::constructor_of(spec),
            context,
        };
        let plan = plan(ready.context.network_flags.clone(), Some(DEPOSITOR), Some(HOLDER));
        let reporter = StatusReporter::with_mode(None, VAULT, labels::MODE_MAINNET_READ_ONLY).await;
        let (conformance, security) = tokio::join!(
            read_only_conformance(VAULT, &plan, &reporter),
            mainnet_copy::security_checks(VAULT, &ready, &COPY_ACCOUNTS, false, &reporter),
        );
        testing::take_calls();
        assert!(conformance.iter().all(|r| r.status == CheckStatus::Pass));
        assert!(security.iter().all(|r| r.reason_code == Some("testnet_not_ready")));
        let all: Vec<CheckResult> = conformance.into_iter().chain(security).collect();
        assert_eq!(exit_code(&tally(&all)), 3);
    }

    #[tokio::test]
    async fn a_missing_depositor_or_holder_is_missing_input_and_calls_nothing_for_it() {
        testing::install(fake_vault("100000000", "7"));
        let results = conformance_in(&plan(net::mainnet_flags("https://rpc.example.org"), None, None), labels::MODE_MAINNET_READ_ONLY).await;
        let calls = testing::take_calls();
        for (i, flag) in [(1, "--depositor"), (2, "--depositor"), (3, "--holder"), (4, "--holder")] {
            assert_eq!(results[i].status, CheckStatus::Inconclusive);
            assert_eq!(results[i].reason_code, Some("missing_input"));
            assert!(results[i].detail.contains(flag), "{}", results[i].detail);
        }
        for function in ["deposit", "mint", "withdraw", "redeem", "preview_deposit", "max_redeem"] {
            assert!(!calls.iter().any(|c| c.iter().any(|a| a == function)), "{function} was called");
        }
        assert_eq!(results[0].status, CheckStatus::Pass);
        assert_eq!(exit_code(&tally(&results)), 3);
    }

    #[tokio::test]
    async fn a_holder_with_too_few_shares_is_insufficient_shares() {
        testing::install(fake_vault("3", "7"));
        let results = conformance_in(&plan(net::testnet_flags(), Some(DEPOSITOR), Some(HOLDER)), labels::MODE_TESTNET_READ_ONLY).await;
        let calls = testing::take_calls();
        for i in [3, 4] {
            assert_eq!(results[i].status, CheckStatus::Inconclusive, "{}", results[i].detail);
            assert_eq!(results[i].reason_code, Some("insufficient_shares"));
            assert!(results[i].detail.contains("holds 3 shares"), "{}", results[i].detail);
        }
        assert!(results[3].detail.contains("needs 7"), "{}", results[3].detail);
        assert!(results[4].detail.contains("needs 1000000"), "{}", results[4].detail);
        // The balance read is the vault's own `balance`, and neither write was simulated.
        assert!(invokes_of(&calls, VAULT).iter().any(|c| c.iter().any(|a| a == "balance")));
        assert!(!calls.iter().any(|c| c.iter().any(|a| a == "withdraw" || a == "redeem")));
    }

    #[tokio::test]
    async fn a_simulated_result_that_differs_from_the_preview_is_a_fail() {
        testing::install(fake_vault("100000000", "8"));
        let results = conformance_in(&plan(net::testnet_flags(), Some(DEPOSITOR), Some(HOLDER)), labels::MODE_TESTNET_READ_ONLY).await;
        testing::take_calls();
        assert_eq!(results[1].status, CheckStatus::Fail);
        assert!(results[1].detail.contains("does not match preview_deposit"), "{}", results[1].detail);
        assert_eq!(labels::reason_for(&results[1]).unwrap().code, "behavior_mismatch");
    }

    #[tokio::test]
    async fn testnet_read_only_security_checks_only_simulate_on_the_target() {
        let tokens: interface::TokenArgs = Err("not read in this test".to_string());
        let unread = interface::Constructor::Unknown;
        for check in 0..4 {
            testing::install(fake_vault("100000000", "7"));
            let target = checks::read_target(VAULT, "grace", true, &unread).await;
            let _ = match check {
                0 => checks::check_donation_attack(&target, "grace", "bob").await,
                1 => checks::check_overflow_protection(&target, "carol").await,
                2 => checks::check_rounding_direction(&target, "dave").await,
                _ => checks::check_access_control_probing(&target, "erin", "frank", &tokens).await,
            };
            let calls = testing::take_calls();
            let target = invokes_of(&calls, VAULT);
            assert!(!target.is_empty(), "check {check} read nothing of the target");
            for call in target {
                assert_simulated(call);
            }
            // A deploy, when there is one, makes the temporary copy, never the target.
            for call in calls.iter().filter(|c| c.get(1).map(String::as_str) == Some("deploy")) {
                assert!(!call.iter().any(|a| a == VAULT), "{call:?}");
            }
        }
    }

    /// The 4 security checks with the given target reads.
    async fn security_with(target: &checks::TargetRead, tokens: &interface::TokenArgs) -> [CheckResult; 4] {
        [
            checks::check_donation_attack(target, "grace", "bob").await,
            checks::check_overflow_protection(target, "carol").await,
            checks::check_rounding_direction(target, "dave").await,
            checks::check_access_control_probing(target, "erin", "frank", tokens).await,
        ]
    }

    fn silent_failure() -> rpc::RpcError {
        rpc::RpcError::CommandFailed { exit_code: Some(1), stderr: String::new() }
    }

    fn unreachable() -> rpc::RpcError {
        rpc::RpcError::CommandFailed { exit_code: Some(1), stderr: "❌ error: client error (Connect)".to_string() }
    }

    /// Reads the target with `stellar` failing the first `failures` commands
    /// that name `word`; returns the reads and the commands that were run.
    async fn read_with_failures(word: &'static str, failures: usize, error: fn() -> rpc::RpcError) -> (checks::TargetRead, Vec<Vec<String>>) {
        let mut left = failures;
        let mut vault = fake_vault("100000000", "7");
        testing::install(move |args| {
            if left > 0 && args.iter().any(|a| a == word) {
                left -= 1;
                return Err(error());
            }
            vault(args)
        });
        let target = checks::read_target(VAULT, "grace", false, &interface::Constructor::Unknown).await;
        (target, testing::take_calls())
    }

    #[tokio::test]
    async fn the_target_is_read_once_for_all_four_security_checks() {
        let tokens: interface::TokenArgs = Err("not read in this test".to_string());
        testing::install(fake_vault("100000000", "7"));
        let target = checks::read_target(VAULT, "grace", false, &interface::Constructor::Unknown).await;
        security_with(&target, &tokens).await;
        let calls = testing::take_calls();
        let hash_reads = calls.iter().filter(|c| c[1] == "info" && c.iter().any(|a| a == VAULT)).count();
        assert_eq!(hash_reads, 1);
        let on_target: Vec<&str> = invokes_of(&calls, VAULT)
            .iter()
            .map(|c| c[c.iter().position(|a| a == "--").unwrap() + 1].as_str())
            .collect();
        assert_eq!(on_target, ["query_asset", "decimals"]);
        assert_eq!(calls.iter().filter(|c| c[1] == "deploy").count(), 3, "access control stops at its token names");
    }

    #[tokio::test]
    async fn a_read_that_works_the_second_time_is_enough() {
        for word in ["hash", "query_asset", "decimals"] {
            let (target, _) = read_with_failures(word, 1, unreachable).await;
            let source = target.unwrap_or_else(|stop| panic!("{word}: {stop}"));
            assert_eq!((source.underlying_asset.as_str(), source.decimals_offset), (ASSET, 0));
        }
    }

    #[tokio::test]
    async fn a_failure_without_any_text_is_tried_once_more() {
        // The first call fails silently and its repeat works, so the cause is unknown.
        let (target, calls) = read_with_failures("query_asset", 1, silent_failure).await;
        assert!(target.is_ok());
        assert_eq!(calls.iter().filter(|c| c.iter().any(|a| a == "hash")).count(), 2);
    }

    #[tokio::test]
    async fn an_unreachable_network_ends_all_four_as_network_error_without_a_deploy() {
        let tokens: interface::TokenArgs = Err("not read in this test".to_string());
        for word in ["hash", "query_asset", "decimals"] {
            let (target, calls) = read_with_failures(word, usize::MAX, unreachable).await;
            let tries = calls.iter().filter(|c| c.iter().any(|a| a == word)).count();
            assert_eq!(tries, 2, "{word}: one retry, not more");
            testing::install(fake_vault("100000000", "7"));
            let results = security_with(&target, &tokens).await;
            assert!(testing::take_calls().is_empty(), "nothing runs after the reads failed");
            for r in &results {
                assert_eq!((r.status, r.reason_code), (CheckStatus::Inconclusive, Some("network_error")), "{word}: {}", r.name);
            }
            assert_eq!(exit_code(&tally(&results)), 3);
        }
    }

    #[tokio::test]
    async fn a_rate_limit_is_tried_again_and_keeps_its_reason() {
        let refused = || rpc::RpcError::CommandFailed { exit_code: Some(1), stderr: "❌ error: Request rejected `429`".to_string() };
        let (target, calls) = read_with_failures("hash", usize::MAX, refused).await;
        assert_eq!(calls.len(), 2);
        assert!(matches!(target, Err(checks::Stop::Inconclusive { reason: "rpc_rate_limited", .. })));
    }

    #[tokio::test]
    async fn a_timed_out_read_is_not_repeated() {
        let (target, calls) = read_with_failures("hash", usize::MAX, || rpc::RpcError::Timeout { secs: 60 }).await;
        assert_eq!(calls.len(), 1);
        assert!(matches!(target, Err(checks::Stop::Inconclusive { reason: "rpc_timeout", .. })));
    }

    #[tokio::test]
    async fn a_target_without_query_asset_is_not_retried_and_stays_not_applicable() {
        let tokens: interface::TokenArgs = Err("not read in this test".to_string());
        let missing = || rpc::RpcError::CommandFailed { exit_code: Some(2), stderr: "error: unrecognized subcommand 'query_asset'".to_string() };
        let (target, calls) = read_with_failures("query_asset", usize::MAX, missing).await;
        assert_eq!(calls.len(), 2, "the hash and query_asset, once each");
        for r in security_with(&target, &tokens).await {
            assert_eq!((r.status, r.reason_code), (CheckStatus::NotApplicable, Some("not_a_standard_vault")));
        }
    }

    /// The conformance checks do not depend on the shared reads.
    #[tokio::test]
    async fn conformance_runs_when_the_shared_reads_fail() {
        let (target, _) = read_with_failures("hash", usize::MAX, unreachable).await;
        assert!(target.is_err());
        testing::install(fake_vault("100000000", "7"));
        let results = conformance_in(&plan(net::testnet_flags(), Some(DEPOSITOR), Some(HOLDER)), labels::MODE_TESTNET_READ_ONLY).await;
        testing::take_calls();
        assert_eq!(results.len(), 7);
        assert!(results.iter().all(|r| r.status == CheckStatus::Pass));
    }

    /// A constructor the tool cannot call ends all four security checks before
    /// any deploy, INCONCLUSIVE, with the target's own argument list.
    #[tokio::test]
    async fn a_constructor_that_does_not_fit_is_inconclusive_and_deploys_nothing() {
        let tokens: interface::TokenArgs = Err("not read in this test".to_string());
        let needs_admin = interface::constructor_of(include_str!("../testdata/interface/extra-arg.json"));
        testing::install(fake_vault("100000000", "7"));
        let target = checks::read_target(VAULT, "grace", false, &needs_admin).await;
        let results = security_with(&target, &tokens).await;
        let calls = testing::take_calls();
        for r in &results {
            assert_eq!(r.status, CheckStatus::Inconclusive, "{}: {}", r.name, r.detail);
            assert_eq!(r.reason_code, Some("constructor_mismatch"));
            assert!(r.detail.contains("admin: address") && r.detail.contains("not a finding about the vault"), "{}", r.detail);
            assert_eq!(labels::reason_for(r).unwrap().code, "constructor_mismatch");
        }
        assert!(!calls.iter().any(|c| c.get(1).map(String::as_str) == Some("deploy")), "a copy was deployed");
        assert_eq!(exit_code(&tally(&results)), 3);
    }

    #[test]
    fn read_only_json_rows_carry_the_mode_and_simulation() {
        let results = [
            result("total_assets", CheckStatus::Pass, None),
            result("deposit", CheckStatus::Inconclusive, Some("missing_input")),
            result("withdraw", CheckStatus::Inconclusive, Some("insufficient_shares")),
            result("donation_attack", CheckStatus::NotApplicable, Some("skipped_by_user")),
        ];
        let json: serde_json::Value = serde_json::to_value(json_results_in(labels::MODE_MAINNET_READ_ONLY, &results)).unwrap();
        assert_eq!(json[0]["runs_on"], "target");
        assert_eq!(json[1]["runs_on"], "simulation");
        assert_eq!(json[1]["reason"]["code"], "missing_input");
        assert_eq!(json[2]["reason"]["code"], "insufficient_shares");
        assert_eq!(json[3]["runs_on"], "temporary_copy");
        assert_eq!(json[3]["reason"]["code"], "skipped_by_user");
        for row in json.as_array().unwrap() {
            assert_eq!(row["mode"], "mainnet_read_only");
        }
        let testnet: serde_json::Value = serde_json::to_value(json_results_in(labels::MODE_TESTNET_READ_ONLY, &results)).unwrap();
        assert_eq!(testnet[1]["mode"], "testnet_read_only");
        assert_eq!(testnet[1]["runs_on"], "simulation");
        // Without --read-only nothing changes.
        assert_eq!(serde_json::to_value(json_results(&results)).unwrap()[1]["runs_on"], "target");
    }

    #[test]
    fn the_mode_follows_the_network_and_the_flag() {
        assert_eq!(run_mode(false, false), "testnet");
        assert_eq!(run_mode(false, true), "testnet_read_only");
        assert_eq!(run_mode(true, false), "mainnet_read_only");
        assert_eq!(run_mode(true, true), "mainnet_read_only");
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
