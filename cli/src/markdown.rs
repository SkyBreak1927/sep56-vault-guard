//! `--output markdown`: a Markdown report of a finished run, or of a failed
//! preflight. It follows the Markdown export of the web checker
//! (`web/src/lib/report.ts`): the same title, header list, summary lines and
//! per-group tables. Nothing here runs a check or changes an exit code, and the
//! `text` and `json` formats do not use this module.
//!
//! Two parts of the web report have no CLI equivalent and are left out: the
//! "Settled at" column (the CLI does not record when each check finished) and
//! the commit in the "Checker" line (the CLI knows its version only).

use crate::category_for;
use crate::checks::{CheckResult, CheckStatus};
use crate::labels::{self, SPEC_REFERENCE};
use crate::preflight::{PreflightError, UNSUPPORTED_INTERFACE};
use crate::summary::VaultSummary;

/// The header line explaining the mode. Testnet is the only mode today.
const MODE_LINE: &str = "- Mode: Testnet. The 7 conformance checks send real transactions to the \
    target vault with Testnet funds and change its state. The 4 security checks run on a \
    temporary copy; the target is only read.";

/// What the checks cover, and what a result does and does not say. Only a run
/// that reached the checks has it; a preflight report has no results.
const SCOPE_LINE: &str = "- Scope: checks 7 core SEP-56 functions and four basic security risks, \
    on Testnet. Events are not checked. A result describes the scenarios that were run; it is \
    not a statement that the vault is safe or correct.";

/// The `Mode:` line of a Testnet `--read-only` run.
const TESTNET_READ_ONLY_MODE_LINE: &str = "- Mode: Testnet read-only. No transaction is sent to the \
    target vault: it is read, and deposit, mint, withdraw and redeem are simulated on it with \
    --send=no; a simulation does not check signatures. The 4 security checks send transactions \
    to a temporary copy only; the target is only read.";

/// The `Scope:` line of a Testnet `--read-only` run.
const TESTNET_READ_ONLY_SCOPE_LINE: &str = "- Scope: checks 7 core SEP-56 functions and four \
    basic security risks, on Testnet in read-only mode. Deposit, mint, withdraw and redeem are \
    simulated, not executed, so their effect on total_assets and total_supply is not checked. \
    Events are not checked. A result describes the scenarios that were run; it is not a \
    statement that the vault is safe or correct.";

/// The `Scope:` line of a Mainnet run.
const MAINNET_SCOPE_LINE: &str = "- Scope: checks 7 core SEP-56 functions and four basic security \
    risks. On Mainnet, deposit, mint, withdraw and redeem are simulated, not executed, so their \
    effect on total_assets and total_supply is not checked. The 4 security checks run on a \
    copy of the vault's code deployed on Testnet, not on the Mainnet instance; the copy holds \
    Testnet XLM and has none of the instance's state, and their results apply to that copy. Events are not checked. A result describes the scenarios that were run; it \
    is not a statement that the vault is safe or correct.";

/// The `Scope:` line for a mode.
fn scope_line(mode: &str) -> &'static str {
    match mode {
        labels::MODE_TESTNET_READ_ONLY => TESTNET_READ_ONLY_SCOPE_LINE,
        labels::MODE_MAINNET_READ_ONLY => MAINNET_SCOPE_LINE,
        _ => SCOPE_LINE,
    }
}

/// `runs_on` as the report's readers see it.
fn runs_on_text(mode: &str, check_name: &str) -> &'static str {
    match labels::runs_on_in(mode, check_name) {
        labels::RUNS_ON_TEMPORARY_COPY => "temporary copy",
        labels::RUNS_ON_SIMULATION => "simulation",
        _ => "target vault",
    }
}

const TITLE: &str = "# Aegis Vault — SEP-56 Check Report";

/// What the report says about the run itself.
pub struct RunInfo<'a> {
    pub vault: &'a str,
    pub cli_version: &'a str,
    /// Unix time in milliseconds, taken just before the checks start.
    pub started_ms: u64,
    /// Unix time in milliseconds, taken once every check has finished.
    pub completed_ms: u64,
    /// The vault summary read before the checks, when it was read.
    pub summary: Option<&'a VaultSummary>,
    /// The run mode (`labels::MODE`, `MODE_TESTNET_READ_ONLY`,
    /// `MODE_MAINNET_READ_ONLY`).
    pub mode: &'static str,
}

/// The `## Vault summary` section: a two-column table. Empty without a summary.
fn summary_lines(summary: Option<&VaultSummary>) -> Vec<String> {
    let Some(summary) = summary else { return Vec::new() };
    let mut lines = vec!["## Vault summary".to_string(), String::new()];
    let note = if summary.network == "testnet" {
        "Read with simulated calls before the checks ran, so these are the values at the start of the run."
    } else {
        "Read with simulated calls (--send=no); nothing was signed or sent."
    };
    lines.push(note.to_string());
    lines.push(String::new());
    lines.push("| Field | Value |".to_string());
    lines.push("|---|---|".to_string());
    for (label, value) in crate::summary::rows(summary) {
        let cell = if label == "Underlying asset" && summary.underlying_asset.is_some() { code_span(&value) } else { escape(&value) };
        lines.push(format!("| {label} | {cell} |"));
    }
    lines.push(String::new());
    lines
}

/// Backslash-escapes the characters Markdown would otherwise act on, and puts
/// line breaks on one line so a value stays inside its table cell or list item.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '|' => {
                out.push('\\');
                out.push(c);
            }
            '\r' | '\n' => {
                if !out.ends_with(' ') {
                    out.push(' ');
                }
            }
            other => out.push(other),
        }
    }
    out
}

/// A value in a code span. A value that itself contains a backtick cannot be
/// put in one, so it is escaped as plain text instead.
fn code_span(text: &str) -> String {
    if text.contains('`') || text.contains('\n') || text.contains('\r') {
        escape(text)
    } else {
        format!("`{text}`")
    }
}

/// `YYYY-MM-DDTHH:MM:SS.mmmZ` (UTC), the shape JavaScript's `toISOString`
/// gives the web report.
fn iso_utc(unix_ms: u64) -> String {
    let secs = unix_ms / 1000;
    let millis = unix_ms % 1000;
    let days = (secs / 86_400) as i64;
    let in_day = secs % 86_400;
    // Days since 1970-01-01 to a civil date (proleptic Gregorian).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 { month_index + 3 } else { month_index - 9 };
    let year = year_of_era + era * 400 + if month <= 2 { 1 } else { 0 };
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{millis:03}Z",
        in_day / 3_600,
        (in_day % 3_600) / 60,
        in_day % 60
    )
}

struct Counts {
    pass: usize,
    fail: usize,
    inconclusive: usize,
    not_applicable: usize,
}

fn count(results: &[&CheckResult]) -> Counts {
    let of = |status: CheckStatus| results.iter().filter(|r| r.status == status).count();
    Counts {
        pass: of(CheckStatus::Pass),
        fail: of(CheckStatus::Fail),
        inconclusive: of(CheckStatus::Inconclusive),
        not_applicable: of(CheckStatus::NotApplicable),
    }
}

/// Headline for the run as a whole (`summaryTitle` in the web report).
fn summary_title(counts: &Counts, total: usize) -> &'static str {
    if counts.fail > 0 {
        "Review required"
    } else if counts.inconclusive > 0 {
        "Some checks could not finish"
    } else if total - counts.not_applicable == 0 {
        "No applicable checks"
    } else if counts.not_applicable > 0 {
        "All applicable checks passed"
    } else {
        "All checks passed"
    }
}

/// "X of N passed" for one group, where N leaves out the checks that did not
/// apply (`summaryLines` in the web report).
fn group_line(label: &str, members: &[&CheckResult]) -> String {
    let counts = count(members);
    let total = members.len() - counts.not_applicable;
    if total == 0 {
        format!("{label}: not applicable")
    } else {
        format!("{label}: {} of {total} passed", counts.pass)
    }
}

/// The report for a finished run.
pub fn run_report(info: &RunInfo<'_>, results: &[CheckResult]) -> String {
    let conformance: Vec<&CheckResult> =
        results.iter().filter(|r| category_for(&r.name) == "Positive Conformance").collect();
    let security: Vec<&CheckResult> =
        results.iter().filter(|r| category_for(&r.name) == "Security/Adversarial").collect();
    let all: Vec<&CheckResult> = results.iter().collect();
    let counts = count(&all);

    let mut lines = header(info.vault, info.cli_version, info.mode);
    lines.push(scope_line(info.mode).to_string());
    lines.push(format!("- Started: {}", iso_utc(info.started_ms)));
    lines.push(format!("- Completed: {}", iso_utc(info.completed_ms)));
    let elapsed_ms = info.completed_ms.saturating_sub(info.started_ms);
    lines.push(format!("- Duration: {} s", (elapsed_ms + 500) / 1000));
    lines.push(format!("- Result: {}", summary_title(&counts, results.len())));
    lines.push(format!("- {}", group_line("Core function checks", &conformance)));
    lines.push(format!("- {}", group_line("Basic security checks", &security)));
    if counts.inconclusive > 0 {
        lines.push(format!("- Inconclusive: {}", counts.inconclusive));
    }
    if counts.not_applicable > 0 {
        lines.push(format!("- Not applicable: {}", counts.not_applicable));
    }
    lines.push(String::new());
    lines.extend(summary_lines(info.summary));

    for (title, members) in [("Core function checks", &conformance), ("Basic security checks", &security)] {
        lines.push(format!("## {title}"));
        lines.push(String::new());
        lines.push("| # | Check | Status | Mode | Spec | Runs on | Detail |".to_string());
        lines.push("|---|---|---|---|---|---|---|".to_string());
        for result in members {
            // Numbered in the fixed check order, as in the web report.
            let number = results.iter().position(|r| std::ptr::eq(r, *result)).map_or(0, |i| i + 1);
            lines.push(format!(
                "| {number:02} | {} | {} | {} | {} | {} | {} |",
                code_span(&result.name),
                result.status.as_report_str(),
                escape(info.mode),
                escape(SPEC_REFERENCE),
                runs_on_text(info.mode, &result.name),
                escape(&result.detail)
            ));
        }
        lines.push(String::new());
    }
    lines.extend(reason_lines(results));
    lines.push("_Timestamps are recorded by the CLI when the run starts and when it finishes._".to_string());
    lines.push(String::new());
    lines.join("\n")
}

/// The `## Reasons` section: one item for every row that is not a PASS, with
/// the same `reason {code, message}` the JSON row carries (`labels::reason_for`),
/// and the row's `raw_error`, when there is one, in a code block of its own
/// under that item. Empty when every row passed, so such a report is
/// unchanged. Only added after the tables; no table row changes.
fn reason_lines(results: &[CheckResult]) -> Vec<String> {
    let mut lines = Vec::new();
    for (index, result) in results.iter().enumerate() {
        let Some(reason) = labels::reason_for(result) else { continue };
        if lines.is_empty() {
            lines.push("## Reasons".to_string());
            lines.push(String::new());
        }
        lines.push(format!(
            "- {:02} {} {}: {} {}",
            index + 1,
            code_span(&result.name),
            result.status.as_report_str(),
            code_span(reason.code),
            escape(reason.message)
        ));
        if let Some(raw) = result.raw_error.as_deref() {
            lines.push(String::new());
            lines.push("  Raw error:".to_string());
            lines.push(String::new());
            // A fence longer than any run of backticks in the text, so the
            // text cannot close the block.
            let longest = raw.split(|c| c != '`').map(str::len).max().unwrap_or(0);
            let fence = "`".repeat(longest.max(2) + 1);
            lines.push(format!("  {fence}text"));
            for raw_line in raw.lines() {
                lines.push(format!("  {raw_line}"));
            }
            lines.push(format!("  {fence}"));
            lines.push(String::new());
        }
    }
    if !lines.is_empty() && lines.last().is_some_and(|l| !l.is_empty()) {
        lines.push(String::new());
    }
    lines
}

/// The report when a prerequisite is missing and no check ran: the same
/// information as the `{error, code, problem, fix}` object of `--output json`.
pub fn preflight_report(
    vault: &str,
    cli_version: &str,
    failure: &PreflightError,
    summary: Option<&VaultSummary>,
) -> String {
    let mut lines = header(vault, cli_version, failure.mode);
    lines.push(format!("- Result: {}, no checks were run", failure.headline()));
    lines.push(String::new());
    lines.extend(summary_lines(summary));
    lines.push("## Error".to_string());
    lines.push(String::new());
    lines.push(format!("- Error: {}", code_span(failure.error)));
    lines.push(format!("- Code: {}", code_span(failure.code)));
    lines.push(String::new());
    lines.push("### Problem".to_string());
    lines.push(String::new());
    lines.push(escape(&failure.problem));
    lines.push(String::new());
    if failure.code == UNSUPPORTED_INTERFACE {
        if !failure.missing_functions.is_empty() {
            lines.push("### Missing functions".to_string());
            lines.push(String::new());
            for name in &failure.missing_functions {
                lines.push(format!("- {}", code_span(name)));
            }
            lines.push(String::new());
        }
        if !failure.mismatched_functions.is_empty() {
            lines.push("### Declared with different arguments or types".to_string());
            lines.push(String::new());
            lines.push("| Function | Expected | Found |".to_string());
            lines.push("|---|---|---|".to_string());
            for m in &failure.mismatched_functions {
                lines.push(format!(
                    "| {} | {} | {} |",
                    code_span(&m.name),
                    code_span(&m.expected),
                    code_span(&m.found)
                ));
            }
            lines.push(String::new());
        }
    }
    lines.push("### Fix".to_string());
    lines.push(String::new());
    lines.push(escape(&failure.fix));
    lines.push(String::new());
    lines.push("No checks were run.".to_string());
    lines.push(String::new());
    lines.join("\n")
}

/// The title and the list lines both reports start with.
/// The `Mode:` line of a Mainnet report.
const MAINNET_MODE_LINE: &str = "- Mode: Mainnet read-only. No transaction is sent to Mainnet and \
    no key is used there. Calls on Mainnet are reads, or simulations with --send=no: deposit, mint, \
    withdraw and redeem are simulated on the Mainnet vault, and a simulation does not check \
    signatures. The 4 security checks send transactions on Testnet only, to a temporary copy of \
    the vault's code.";

fn header(vault: &str, cli_version: &str, mode: &str) -> Vec<String> {
    let (network, mode_line) = match mode {
        labels::MODE_MAINNET_READ_ONLY => ("- Network: Mainnet (read only)", MAINNET_MODE_LINE),
        labels::MODE_TESTNET_READ_ONLY => ("- Network: testnet", TESTNET_READ_ONLY_MODE_LINE),
        _ => ("- Network: testnet", MODE_LINE),
    };
    vec![
        TITLE.to_string(),
        String::new(),
        format!("- Vault: {}", code_span(vault)),
        network.to_string(),
        mode_line.to_string(),
        format!("- Spec: {SPEC_REFERENCE}"),
        format!("- Checker: sep56-vault-guard {}", escape(cli_version)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    const VAULT: &str = "CAMDXP2QABDOUMU6F6WPQ5HVKVXCD4MOWPLBZF4KHIBXAD7NT3AGYTNF";

    fn result(name: &str, status: CheckStatus, detail: &str) -> CheckResult {
        CheckResult { name: name.to_string(), status, reason_code: None, detail: detail.to_string(), raw_error: None, fail_reason: None }
    }

    /// The 11 checks in their fixed order, all with the same status.
    fn all_with(status: CheckStatus) -> Vec<CheckResult> {
        [
            "total_assets",
            "deposit",
            "mint",
            "withdraw",
            "redeem",
            "convert_to_shares",
            "convert_to_assets",
            "donation_attack",
            "overflow_protection",
            "rounding_direction",
            "access_control_probing",
        ]
        .iter()
        .map(|name| result(name, status, "d"))
        .collect()
    }

    fn info() -> RunInfo<'static> {
        RunInfo { vault: VAULT, cli_version: "0.4.0", started_ms: 1_760_000_000_000, completed_ms: 1_760_000_061_400, summary: None, mode: labels::MODE }
    }

    #[test]
    fn iso_utc_matches_known_instants() {
        assert_eq!(iso_utc(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso_utc(1_760_000_000_000), "2025-10-09T08:53:20.000Z");
        assert_eq!(iso_utc(951_782_400_123), "2000-02-29T00:00:00.123Z");
        assert_eq!(iso_utc(1_709_251_199_999), "2024-02-29T23:59:59.999Z");
    }

    #[test]
    fn escapes_the_characters_markdown_acts_on() {
        assert_eq!(escape("a|b"), "a\\|b");
        assert_eq!(escape("a*b_c"), "a\\*b\\_c");
        assert_eq!(escape("`x` [y] <z> \\"), "\\`x\\` \\[y\\] \\<z\\> \\\\");
        assert_eq!(escape("line one\nline two\r\nthree"), "line one line two three");
    }

    #[test]
    fn code_span_falls_back_to_escaping_when_it_cannot_hold_the_value() {
        assert_eq!(code_span("deposit"), "`deposit`");
        assert_eq!(code_span("a`b"), "a\\`b");
    }

    #[test]
    fn header_and_result_for_a_clean_run() {
        let report = run_report(&info(), &all_with(CheckStatus::Pass));
        assert!(report.starts_with("# Aegis Vault — SEP-56 Check Report\n\n"));
        for line in [
            "- Vault: `CAMDXP2QABDOUMU6F6WPQ5HVKVXCD4MOWPLBZF4KHIBXAD7NT3AGYTNF`",
            "- Network: testnet",
            "- Mode: Testnet. The 7 conformance checks send real transactions to the target vault with Testnet funds and change its state. The 4 security checks run on a temporary copy; the target is only read.",
            "- Scope: checks 7 core SEP-56 functions and four basic security risks, on Testnet. Events are not checked. A result describes the scenarios that were run; it is not a statement that the vault is safe or correct.",
            "- Spec: SEP-0056 v0.1.2 (Draft)",
            "- Checker: sep56-vault-guard 0.4.0",
            "- Started: 2025-10-09T08:53:20.000Z",
            "- Completed: 2025-10-09T08:54:21.400Z",
            "- Duration: 61 s",
            "- Result: All checks passed",
            "- Core function checks: 7 of 7 passed",
            "- Basic security checks: 4 of 4 passed",
        ] {
            assert!(report.lines().any(|l| l == line), "missing line: {line}");
        }
        assert!(!report.contains("- Inconclusive:"));
        assert!(!report.contains("- Not applicable:"));
    }

    #[test]
    fn tables_hold_every_check_in_order_under_its_group() {
        let report = run_report(&info(), &all_with(CheckStatus::Pass));
        let conformance = report.find("## Core function checks").unwrap();
        let security = report.find("## Basic security checks").unwrap();
        assert!(conformance < security);
        assert!(report.contains(
            "| # | Check | Status | Mode | Spec | Runs on | Detail |\n|---|---|---|---|---|---|---|\n| 01 | `total_assets` | PASS | testnet | SEP-0056 v0.1.2 (Draft) | target vault | d |"
        ));
        assert!(report.contains("| 07 | `convert_to_assets` | PASS | testnet | SEP-0056 v0.1.2 (Draft) | target vault | d |"));
        assert!(report.contains("| 08 | `donation_attack` | PASS | testnet | SEP-0056 v0.1.2 (Draft) | temporary copy | d |"));
        assert!(report.contains("| 11 | `access_control_probing` | PASS | testnet | SEP-0056 v0.1.2 (Draft) | temporary copy | d |"));
        assert_eq!(report.matches("\n| 0").count() + report.matches("\n| 1").count(), 11);
        // The security rows come after the security heading only.
        assert!(report[..security].contains("| 07 |"));
        assert!(!report[..security].contains("| 08 |"));
    }

    #[test]
    fn a_failure_needs_remediation() {
        let mut results = all_with(CheckStatus::Pass);
        results[7] = result("donation_attack", CheckStatus::Fail, "VULNERABLE");
        let report = run_report(&info(), &results);
        assert!(report.contains("- Result: Review required"));
        assert!(report.contains("- Basic security checks: 3 of 4 passed"));
        assert!(report.contains("| 08 | `donation_attack` | FAIL | testnet | SEP-0056 v0.1.2 (Draft) | temporary copy | VULNERABLE |"));
    }

    #[test]
    fn inconclusive_and_not_applicable_are_counted_and_listed() {
        let mut results = all_with(CheckStatus::Pass);
        results[1] = result("deposit", CheckStatus::Inconclusive, "no balance");
        for i in 7..11 {
            results[i].status = CheckStatus::NotApplicable;
        }
        let report = run_report(&info(), &results);
        assert!(report.contains("- Result: Some checks could not finish"));
        assert!(report.contains("- Core function checks: 6 of 7 passed"));
        assert!(report.contains("- Basic security checks: not applicable"));
        assert!(report.contains("- Inconclusive: 1"));
        assert!(report.contains("- Not applicable: 4"));
        assert!(report.contains("| 02 | `deposit` | INCONCLUSIVE | testnet | SEP-0056 v0.1.2 (Draft) | target vault | no balance |"));
        assert!(report.contains("| 11 | `access_control_probing` | NOT_APPLICABLE | testnet | SEP-0056 v0.1.2 (Draft) | temporary copy | d |"));
    }

    #[test]
    fn a_run_where_nothing_applied_says_so() {
        let report = run_report(&info(), &all_with(CheckStatus::NotApplicable));
        assert!(report.contains("- Result: No applicable checks"));
    }

    #[test]
    fn all_applicable_checks_passed_when_only_some_did_not_apply() {
        let mut results = all_with(CheckStatus::Pass);
        results[10].status = CheckStatus::NotApplicable;
        let report = run_report(&info(), &results);
        assert!(report.contains("- Result: All applicable checks passed"));
        assert!(report.contains("- Basic security checks: 3 of 3 passed"));
    }

    #[test]
    fn detail_text_cannot_break_the_table() {
        let mut results = all_with(CheckStatus::Pass);
        results[0] = result("total_assets", CheckStatus::Pass, "a | b *c* _d_\nnext `e` <f> [g]");
        let report = run_report(&info(), &results);
        assert!(report.contains("| 01 | `total_assets` | PASS | testnet | SEP-0056 v0.1.2 (Draft) | target vault | a \\| b \\*c\\* \\_d\\_ next \\`e\\` \\<f\\> \\[g\\] |"));
        // Every table row still has exactly four cells (five unescaped bars).
        for row in report.lines().filter(|l| l.starts_with("| 0") || l.starts_with("| 1")) {
            assert_eq!(row.replace("\\|", "").matches('|').count(), 8, "{row}");
        }
    }

    #[test]
    fn a_failed_preflight_reports_code_problem_and_fix() {
        let failure = PreflightError {
            error: "preflight_failed",
            code: "vault_not_a_contract",
            problem: "The address `CABC` is not a contract_on_testnet.".to_string(),
            fix: "Check the address.\nThen run again.".to_string(),
            missing_functions: Vec::new(),
            mismatched_functions: Vec::new(),
            mode: "testnet",
            spec: "SEP-0056 v0.1.2 (Draft)",
        };
        let report = preflight_report(VAULT, "0.4.0", &failure, None);
        assert!(report.starts_with("# Aegis Vault — SEP-56 Check Report\n\n"));
        for line in [
            "- Vault: `CAMDXP2QABDOUMU6F6WPQ5HVKVXCD4MOWPLBZF4KHIBXAD7NT3AGYTNF`",
            "- Result: Prerequisite missing, no checks were run",
            "## Error",
            "- Error: `preflight_failed`",
            "- Code: `vault_not_a_contract`",
            "### Problem",
            "The address \\`CABC\\` is not a contract\\_on\\_testnet.",
            "### Fix",
            "Check the address. Then run again.",
            "No checks were run.",
        ] {
            assert!(report.lines().any(|l| l == line), "missing line: {line}");
        }
        assert!(!report.contains("| # |"), "no check table when no check ran");
        assert!(!report.contains("Started:"));
        assert!(!report.contains("### Missing functions"));
    }

    #[test]
    fn an_unsupported_interface_report_lists_the_functions() {
        let failure = PreflightError {
            error: "preflight_failed",
            code: UNSUPPORTED_INTERFACE,
            problem: "CABC does not have the SEP-56 vault interface this tool checks.".to_string(),
            fix: "Declare the functions.".to_string(),
            missing_functions: vec!["max_redeem".to_string()],
            mismatched_functions: vec![crate::interface::Mismatch {
                name: "deposit".to_string(),
                expected: "deposit(assets: i128) -> i128".to_string(),
                found: "deposit(amount: i128) -> i128".to_string(),
            }],
            mode: "testnet",
            spec: "SEP-0056 v0.1.2 (Draft)",
        };
        let report = preflight_report(VAULT, "0.5.0", &failure, None);
        for line in [
            "- Result: Unsupported interface, no checks were run",
            "- Code: `unsupported_interface`",
            "### Missing functions",
            "- `max_redeem`",
            "### Declared with different arguments or types",
            "| `deposit` | `deposit(assets: i128) -> i128` | `deposit(amount: i128) -> i128` |",
            "No checks were run.",
        ] {
            assert!(report.lines().any(|l| l == line), "missing line: {line}");
        }
        assert!(!report.contains("Review required"));
        assert!(!report.contains("- Scope:"), "a preflight report has no results to scope");
    }

    #[test]
    fn a_run_where_every_check_passed_has_no_reasons_section() {
        let report = run_report(&info(), &all_with(CheckStatus::Pass));
        assert!(!report.contains("## Reasons"));
        assert!(!report.contains("Raw error"));
    }

    #[test]
    fn an_inconclusive_row_lists_its_reason_and_keeps_raw_error_apart() {
        let mut results = all_with(CheckStatus::Pass);
        results[1] = CheckResult {
            name: "deposit".to_string(),
            status: CheckStatus::Inconclusive,
            reason_code: Some("insufficient_token_balance"),
            detail: "alice holds too little".to_string(),
            raw_error: Some("error: balance is not sufficient\nsecond line".to_string()),
            fail_reason: None,
        };
        let report = run_report(&info(), &results);
        let expected = "## Reasons\n\n\
            - 02 `deposit` INCONCLUSIVE: `insufficient_token_balance` A test account holds too little \
            of the vault's underlying asset. Fund it and run again. Not a finding about the vault.\n\n  \
            Raw error:\n\n  ```text\n  error: balance is not sufficient\n  second line\n  ```\n\n\
            _Timestamps";
        assert!(report.contains(expected), "{report}");
        // The table row is what it was before the section existed.
        assert!(report.contains("| 02 | `deposit` | INCONCLUSIVE | testnet | SEP-0056 v0.1.2 (Draft) | target vault | alice holds too little |"));
        // The raw text appears only inside its block, not in the reason line.
        assert_eq!(report.matches("balance is not sufficient").count(), 1);
    }

    #[test]
    fn reasons_follow_the_json_reason_for_fail_and_not_applicable_rows() {
        let mut results = all_with(CheckStatus::Pass);
        results[2] = result("mint", CheckStatus::Fail, "missing");
        results[2].fail_reason = Some(labels::INTERFACE_MISSING);
        results[7] = result("donation_attack", CheckStatus::Fail, "VULNERABLE");
        results[10] = result("access_control_probing", CheckStatus::NotApplicable, "d");
        results[10].reason_code = Some("token_interface_mismatch");
        let report = run_report(&info(), &results);
        let section = &report[report.find("## Reasons").unwrap()..];
        let items: Vec<&str> = section.lines().filter(|l| l.starts_with("- ")).collect();
        assert_eq!(items.len(), 3);
        for (item, result) in items.iter().zip([&results[2], &results[7], &results[10]]) {
            let reason = labels::reason_for(result).unwrap();
            assert!(item.contains(&format!("`{}` {}: `{}` ", result.name, result.status.as_report_str(), reason.code)), "{item}");
            assert!(item.ends_with(&escape(reason.message)), "{item}");
        }
        assert!(items[0].starts_with("- 03 `mint` FAIL: `interface_missing`"));
        assert!(items[1].starts_with("- 08 `donation_attack` FAIL: `security_finding`"));
        assert!(!section.contains("Raw error"), "no raw_error, no block");
    }

    #[test]
    fn a_raw_error_with_backticks_cannot_close_its_block() {
        let mut results = all_with(CheckStatus::Pass);
        results[0] = CheckResult {
            name: "total_assets".to_string(),
            status: CheckStatus::Inconclusive,
            reason_code: Some("unclassified_error"),
            detail: "d".to_string(),
            raw_error: Some("x ```` y".to_string()),
            fail_reason: None,
        };
        let report = run_report(&info(), &results);
        assert!(report.contains("  `````text\n  x ```` y\n  `````\n"), "{report}");
    }

    #[test]
    fn an_unsupported_interface_report_has_no_reasons_section() {
        // A failed preflight has no rows. Its JSON object carries `code` and
        // `problem`, not `reason`, and the Markdown shows those two.
        let failure = PreflightError {
            error: "preflight_failed",
            code: UNSUPPORTED_INTERFACE,
            problem: "CABC does not have the SEP-56 vault interface this tool checks.".to_string(),
            fix: "Declare the functions.".to_string(),
            missing_functions: vec!["deposit".to_string()],
            mismatched_functions: Vec::new(),
            mode: "testnet",
            spec: "SEP-0056 v0.1.2 (Draft)",
        };
        let report = preflight_report(VAULT, "0.5.0", &failure, None);
        assert!(report.contains("- Code: `unsupported_interface`"));
        assert!(report.contains("CABC does not have the SEP-56 vault interface this tool checks."));
        assert!(!report.contains("## Reasons"));
        assert!(!report.contains("Raw error"));
    }

    fn sample_summary(network: &'static str) -> VaultSummary {
        use crate::summary::Amount;
        let mut unavailable = std::collections::BTreeMap::new();
        unavailable.insert("asset_symbol", "`symbol` on the underlying asset could not be read (network_error)".to_string());
        VaultSummary {
            vault: VAULT.to_string(),
            network,
            mode: if network == "testnet" { "testnet" } else { "mainnet_read_only" },
            underlying_asset: Some("CCNIPWVKCN225GVSFC77LBI6Y4TZLQRR3LUTS7JLGBXED3Y2PMDI6SSG".to_string()),
            asset_type: crate::summary::AssetType::Custom,
            asset_code: None,
            asset_issuer: None,
            asset_symbol: None,
            asset_decimals: Some(7),
            vault_decimals: Some(10),
            total_assets: Some(Amount { raw: "40031000".into(), formatted: Some("4.0031000".into()) }),
            total_supply: Some(Amount { raw: "40031000000".into(), formatted: Some("4.0031000000".into()) }),
            share_price: Some(Amount { raw: "10000000".into(), formatted: Some("1.0000000".into()) }),
            unavailable,
        }
    }

    #[test]
    fn a_run_report_opens_with_the_vault_summary() {
        let summary = sample_summary("testnet");
        let info = RunInfo { summary: Some(&summary), ..info() };
        let report = run_report(&info, &all_with(CheckStatus::Pass));
        let at = report.find("## Vault summary").unwrap();
        assert!(at < report.find("## Core function checks").unwrap());
        assert!(at > report.find("- Result:").unwrap());
        for line in [
            "Read with simulated calls before the checks ran, so these are the values at the start of the run.",
            "| Field | Value |",
            "| Underlying asset | `CCNIPWVKCN225GVSFC77LBI6Y4TZLQRR3LUTS7JLGBXED3Y2PMDI6SSG` |",
            "| Asset type | Custom token contract |",
            "| Asset symbol | unavailable: \\`symbol\\` on the underlying asset could not be read (network\\_error) |",
            "| Asset decimals | 7 |",
            "| Vault decimals | 10 |",
            "| Total assets | 4.0031000 (raw 40031000) |",
            "| Total supply (shares) | 4.0031000000 (raw 40031000000) |",
            "| Share price (assets per 1 share) | 1.0000000 (raw 10000000) |",
        ] {
            assert!(report.lines().any(|l| l == line), "missing line: {line}\n{report}");
        }
    }

    #[test]
    fn without_a_summary_the_report_is_unchanged() {
        let report = run_report(&info(), &all_with(CheckStatus::Pass));
        assert!(!report.contains("## Vault summary"));
    }

    #[test]
    fn a_mainnet_preflight_report_can_carry_the_summary() {
        let failure = PreflightError {
            error: "preflight_failed",
            code: "rpc_unavailable",
            problem: "preflight passed".to_string(),
            fix: "Run on Testnet.".to_string(),
            missing_functions: Vec::new(),
            mismatched_functions: Vec::new(),
            mode: labels::MODE_MAINNET_READ_ONLY,
            spec: "SEP-0056 v0.1.2 (Draft)",
        };
        let summary = sample_summary("mainnet");
        let report = preflight_report(VAULT, "0.5.0", &failure, Some(&summary));
        let at = report.find("## Vault summary").unwrap();
        assert!(at < report.find("## Error").unwrap());
        assert!(report.contains("Read with simulated calls (--send=no); nothing was signed or sent."));
        assert!(report.contains("- Network: Mainnet (read only)"));
    }

    #[test]
    fn a_read_only_report_names_its_mode_and_the_simulated_rows() {
        for (mode, network, mode_line) in [
            (labels::MODE_TESTNET_READ_ONLY, "- Network: testnet", TESTNET_READ_ONLY_MODE_LINE),
            (labels::MODE_MAINNET_READ_ONLY, "- Network: Mainnet (read only)", MAINNET_MODE_LINE),
        ] {
            let summary = sample_summary(if mode == labels::MODE_MAINNET_READ_ONLY { "mainnet" } else { "testnet" });
            let info = RunInfo { mode, summary: Some(&summary), ..info() };
            let report = run_report(&info, &all_with(CheckStatus::Pass));
            assert!(report.lines().any(|l| l == network), "{report}");
            assert!(report.lines().any(|l| l == mode_line), "{report}");
            assert!(report.lines().any(|l| l == scope_line(mode)), "{report}");
            assert!(report.find("## Vault summary").unwrap() < report.find("## Core function checks").unwrap());
            let escaped = escape(mode);
            for (n, name, runs_on) in [
                ("01", "total_assets", "target vault"),
                ("02", "deposit", "simulation"),
                ("05", "redeem", "simulation"),
                ("08", "donation_attack", "temporary copy"),
            ] {
                let row = format!("| {n} | `{name}` | PASS | {escaped} | SEP-0056 v0.1.2 (Draft) | {runs_on} | d |");
                assert!(report.lines().any(|l| l == row), "missing row: {row}\n{report}");
            }
            assert!(!report.contains(SCOPE_LINE));
            assert!(!report.contains("checks send real transactions"));
        }
    }

    #[test]
    fn mainnet_scope_says_the_security_checks_are_not_run_on_the_mainnet_instance() {
        assert!(MAINNET_SCOPE_LINE.contains("not on the Mainnet instance"));
        assert!(MAINNET_SCOPE_LINE.starts_with("- Scope: checks 7 core SEP-56 functions and four basic security risks."));
    }

    #[test]
    fn output_has_none_of_the_claims_the_project_does_not_make() {
        let report = run_report(&info(), &all_with(CheckStatus::Pass)).to_lowercase();
        for word in ["audit", "certif", "guarantee", "full conformance", "100% secure", "sertifikasi", "menjamin"] {
            assert!(!report.contains(word), "{word}");
        }
    }
}
