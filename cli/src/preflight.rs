//! Prerequisite checks that run once, before any vault check.
//!
//! Without these, a missing prerequisite surfaced as all 11 checks failing
//! with a low-level spawn or RPC error, which says nothing about what the
//! operator actually has to fix. This module answers that question first and
//! stops the run, so a prerequisite problem is never mistaken for a finding
//! about the vault.
//!
//! Every probe here goes through the same `run_stellar` helper the checks
//! themselves use. That matters on Windows: the checker starts the executable
//! directly, so a `stellar.cmd` or `stellar.bat` shim that works in a terminal
//! is not resolved. Probing through a shell instead would let preflight pass
//! and leave all 11 checks failing anyway.

// `PreflightError` grew two lists for `unsupported_interface`, which makes the
// `Err` variant large. It is built at most once per run and ends the process,
// so boxing it would only add noise.
#![allow(clippy::result_large_err)]

use serde::Serialize;

use crate::interface::{self, Assessment, Constructor, Mismatch, TokenArgs};
use crate::labels;
use crate::net;
use crate::rpc::{diagnose_info, diagnose_info_hash, run_stellar, ErrorClass, RpcError};

/// Lowest `stellar` major version the checks are known to work against.
const MIN_STELLAR_MAJOR: u32 = 28;

/// Native (XLM) balance below which a test account is flagged. The seven
/// accounts pay transaction fees and, for the security checks, the rent and
/// fees of a freshly deployed vault copy, so a nearly empty account will fail
/// partway through a run rather than cleanly at the start.
const LOW_BALANCE_XLM: f64 = 5.0;

/// A prerequisite that is missing, with what to do about it.
///
/// Serialized as the whole `--output json` payload when preflight fails, in
/// place of the usual array of check results.
#[derive(Serialize)]
pub struct PreflightError {
    /// Always `"preflight_failed"`, so a consumer can tell this payload from
    /// an array of check results without inspecting its shape.
    pub error: &'static str,
    /// Machine-readable reason, stable across message wording changes.
    pub code: &'static str,
    /// What is wrong, in one sentence.
    pub problem: String,
    /// What the operator should do about it.
    pub fix: String,
    /// Only for `code: "unsupported_interface"`: the SEP-56 functions the
    /// contract does not declare. Left out when empty, so every other
    /// preflight error serializes exactly as before.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub missing_functions: Vec<String>,
    /// Only for `code: "unsupported_interface"`: functions declared with other
    /// argument names or types than the checks call. Left out when empty.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub mismatched_functions: Vec<Mismatch>,
    /// The run mode (`testnet`), as on every check row.
    pub mode: &'static str,
    /// The SEP-56 text the checks were written against, as on every check row.
    pub spec: &'static str,
}

/// `code` of the preflight error for a contract without the SEP-56 interface.
pub const UNSUPPORTED_INTERFACE: &str = "unsupported_interface";

/// `code` when the endpoint of the named network reports another passphrase.
pub const NETWORK_MISMATCH: &str = "network_mismatch";
/// `code` when the RPC could not be reached, did not answer in time, or refused
/// requests (HTTP 429) during preflight. Not a finding about the vault: run
/// again later.
pub const RPC_UNAVAILABLE: &str = "rpc_unavailable";
/// `code` of a Mainnet run without an RPC URL.
pub const MAINNET_RPC_MISSING: &str = "mainnet_rpc_missing";
/// `code` of a Mainnet run whose source address may not be used.
pub const MAINNET_ADDRESS_REFUSED: &str = "mainnet_address_refused";
/// `code` when the endpoint could not simulate a read.
pub const MAINNET_SIMULATION_FAILED: &str = "mainnet_simulation_failed";

impl PreflightError {
    fn new(code: &'static str, problem: String, fix: String) -> Self {
        PreflightError {
            error: "preflight_failed",
            code,
            problem,
            fix,
            missing_functions: Vec::new(),
            mismatched_functions: Vec::new(),
            mode: crate::labels::MODE,
            spec: crate::labels::SPEC_REFERENCE,
        }
    }

    fn unsupported_interface(vault: &str, missing: Vec<String>, mismatched: Vec<Mismatch>) -> Self {
        PreflightError {
            problem: interface::unsupported_problem(vault, &missing, &mismatched),
            missing_functions: missing,
            mismatched_functions: mismatched,
            ..PreflightError::new(UNSUPPORTED_INTERFACE, String::new(), interface::unsupported_fix())
        }
    }

    /// Lead-in for the text and Markdown output: "Unsupported interface" for a
    /// contract without the SEP-56 interface, "Prerequisite missing" otherwise
    /// (as before).
    pub fn headline(&self) -> &'static str {
        match self.code {
            UNSUPPORTED_INTERFACE => "Unsupported interface",
            RPC_UNAVAILABLE => "RPC unavailable",
            _ => "Prerequisite missing",
        }
    }

    /// The error of a command log that could not be opened.
    pub fn command_log_unwritable(path: &str, why: &str, mode: &'static str) -> Self {
        let mut error = PreflightError::new(
            "command_log_unwritable",
            format!("the command log {path} could not be opened: {why}"),
            "Give --command-log a path that can be written, or leave it out.".to_string(),
        );
        error.mode = mode;
        error
    }
}

/// What preflight found when it did not fail: advisory notes that are worth
/// printing but are not reasons to stop.
pub struct Preflight {
    pub warnings: Vec<String>,
    /// The `approve`/`allowance` parameter names read from the target's spec
    /// during the interface probe, for `access_control_probing`.
    pub token_args: TokenArgs,
    /// The target's constructor, from the same read, for the 4 security checks.
    pub constructor: Constructor,
}

/// How to install a `stellar` the checker can actually start.
fn install_hint() -> String {
    let mut hint = String::from(
        "Install Stellar CLI v28 or newer and make sure it is on PATH \
         (https://github.com/stellar/stellar-cli/releases).",
    );
    if cfg!(windows) {
        hint.push_str(
            " On Windows, use a package that provides stellar.exe, such as the \
             official stellar-cli-<version>-x86_64-pc-windows-msvc archive. A \
             stellar.cmd or stellar.bat shim is not enough: the checker starts the \
             executable directly rather than through a shell, so a shim that works \
             in your terminal will not be found here.",
        );
    }
    hint
}

/// Runs every prerequisite check in order and stops at the first failure.
///
/// `Ok` means the run may proceed; any warnings are advisory. `Err` means no
/// check should run at all.
pub async fn run(vault: &str, accounts: &[&str]) -> Result<Preflight, PreflightError> {
    check_stellar_available().await?;
    check_identities(accounts).await?;
    check_vault_address(vault)?;
    check_network(&net::testnet_flags(), net::TESTNET_PASSPHRASE, "testnet", vault).await?;
    check_vault_is_a_contract(vault).await?;
    let mut warnings = Vec::new();
    let (warning, token_args, constructor) = check_interface(vault).await?;
    warnings.extend(warning);
    warnings.extend(check_balances(accounts).await);
    Ok(Preflight { warnings, token_args, constructor })
}

/// (c2) The contract declares the SEP-56 functions the conformance checks call
/// (see [`interface`]). A ledger read only: nothing is invoked. A spec that
/// cannot be read is a warning, and the run goes ahead as before. The same
/// read also yields the `approve`/`allowance` parameter names and the
/// constructor's arguments.
async fn check_interface(vault: &str) -> Result<(Option<String>, TokenArgs, Constructor), PreflightError> {
    let probe = interface::probe(vault).await;
    match probe.assessment {
        Assessment::Complete => Ok((None, probe.token_args, probe.constructor)),
        Assessment::Incomplete { missing, mismatched } => {
            Err(PreflightError::unsupported_interface(vault, missing, mismatched))
        }
        Assessment::Unreadable(reason) => Ok((
            Some(format!(
                "the interface of {vault} could not be read before the run ({reason}); the checks \
                 run without that check"
            )),
            probe.token_args,
            probe.constructor,
        )),
    }
}

/// (a) `stellar` can be started, and is at least `MIN_STELLAR_MAJOR`.
async fn check_stellar_available() -> Result<(), PreflightError> {
    let raw = match run_stellar(&["--version".to_string()]).await {
        Ok(out) => out,
        Err(RpcError::Spawn(e)) => {
            return Err(PreflightError::new(
                "stellar_not_found",
                format!("the `stellar` executable could not be started: {e}"),
                install_hint(),
            ));
        }
        Err(e) => {
            return Err(PreflightError::new(
                "stellar_version_unreadable",
                format!("`stellar --version` did not succeed: {e}"),
                install_hint(),
            ));
        }
    };

    let version = raw.lines().next().unwrap_or_default().trim().to_string();
    match parse_major(&version) {
        Some(major) if major >= MIN_STELLAR_MAJOR => Ok(()),
        Some(major) => Err(PreflightError::new(
            "stellar_version_too_old",
            format!(
                "found `stellar` major version {major}, but the checks require \
                 {MIN_STELLAR_MAJOR} or newer (reported: {version})"
            ),
            install_hint(),
        )),
        None => Err(PreflightError::new(
            "stellar_version_unreadable",
            format!("could not read a version number out of `stellar --version` ({version:?})"),
            install_hint(),
        )),
    }
}

/// Pulls the major version out of a line like `stellar 28.0.0 (abc123)`.
fn parse_major(version_line: &str) -> Option<u32> {
    version_line
        .split_whitespace()
        .find_map(|word| word.split('.').next()?.parse::<u32>().ok())
}

/// (b) Every account the checks use resolves to an address.
async fn check_identities(accounts: &[&str]) -> Result<(), PreflightError> {
    let mut missing = Vec::new();
    for name in accounts {
        let args = vec!["keys".to_string(), "address".to_string(), (*name).to_string()];
        match run_stellar(&args).await {
            Ok(address) if address.starts_with('G') => {}
            _ => missing.push((*name).to_string()),
        }
    }

    if missing.is_empty() {
        return Ok(());
    }

    let list = missing.join(", ");
    let spaced = missing.join(" ");
    let quoted = missing.join("\",\"");
    let fix = [
        "Create and fund them on testnet, for example:".to_string(),
        format!("  sh:         for n in {spaced}; do stellar keys generate $n --network testnet --fund; done"),
        format!("  PowerShell: foreach ($n in \"{quoted}\") {{ stellar keys generate $n --network testnet --fund }}"),
        format!("  cmd:        for %n in ({spaced}) do stellar keys generate %n --network testnet --fund"),
    ]
    .join("
");

    Err(PreflightError::new(
        "identities_missing",
        format!("these test identities do not exist: {list}"),
        fix,
    ))
}

/// The public address of a local Testnet identity (`keys address`, a local
/// read). The read-only mode uses `alice`'s address when `--depositor` or
/// `--holder` is not given on Testnet.
pub async fn identity_address(name: &str) -> Result<String, PreflightError> {
    let args = vec!["keys".to_string(), "address".to_string(), name.to_string()];
    match run_stellar(&args).await {
        Ok(address) if net::is_public_key(address.trim()) => Ok(address.trim().to_string()),
        _ => Err(PreflightError::new(
            "identities_missing",
            format!("the public address of the test identity {name} could not be read"),
            format!("Create it with: stellar keys generate {name} --network testnet --fund"),
        )),
    }
}

/// (c) The vault address is a Soroban contract that exists on testnet.
async fn check_vault_is_a_contract(vault: &str) -> Result<(), PreflightError> {
    check_vault_address(vault)?;
    contract_hash_read(vault, &net::testnet_flags(), "testnet").await
}

/// Catch an obviously malformed address before spending a round trip, so the
/// message names the real problem instead of relaying an RPC error.
fn check_vault_address(vault: &str) -> Result<(), PreflightError> {
    let well_formed = vault.len() == 56
        && vault.starts_with('C')
        && vault.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
    if !well_formed {
        return Err(PreflightError::new(
            "vault_address_malformed",
            format!(
                "{vault} is not a contract address: a Soroban contract address is 56 \
                 characters and starts with C"
            ),
            "Pass a deployed vault's contract address with --vault.".to_string(),
        ));
    }
    Ok(())
}

/// `stellar contract info hash` on the given network: does the address have
/// Wasm of its own there? A read; nothing is invoked.
async fn contract_hash_read(vault: &str, network: &[String], name: &str) -> Result<(), PreflightError> {
    let mut args: Vec<String> =
        ["contract", "info", "hash", "--contract-id", vault].iter().map(|s| s.to_string()).collect();
    args.extend_from_slice(network);
    let without_quiet = args.clone();
    args.push("--quiet".to_string());

    match run_stellar(&args).await {
        Ok(_) => Ok(()),
        Err(e) => {
            // With `--quiet` the CLI prints nothing about why it failed, so the
            // raw error would only say "exit code Some(1)". Ask once, without
            // `--quiet` (read-only), and name the actual cause.
            let diagnosis = if name == "testnet" {
                diagnose_info_hash(vault, &e).await
            } else {
                diagnose_info(&e, without_quiet).await
            };
            // The RPC, not the address: say so under its own code.
            if diagnosis.class.is_network() {
                return Err(PreflightError::new(
                    RPC_UNAVAILABLE,
                    problem_on(name, vault, diagnosis.class, diagnosis.raw.as_deref()),
                    rpc_unavailable_fix(name),
                ));
            }
            Err(PreflightError::new(
                "vault_not_a_contract",
                problem_on(name, vault, diagnosis.class, diagnosis.raw.as_deref()),
                format!(
                    "Check the address, and that it is deployed on {name} rather than \
                     another network."
                ),
            ))
        }
    }
}

/// The endpoint of the named network must report that network's passphrase.
/// A local config entry called `testnet` can point anywhere, and this is what
/// notices it. A read; nothing is invoked.
async fn check_network(
    network: &[String],
    expected: &str,
    name: &str,
    vault: &str,
) -> Result<(), PreflightError> {
    let mut args: Vec<String> = vec!["network".to_string(), "info".to_string()];
    args.extend_from_slice(network);
    args.extend(["--output", "json", "--quiet"].map(str::to_string));

    let fix = if name == "testnet" {
        "Check the connection, and any local network entry called `testnet` \
         (`stellar network ls --long`); remove or correct it."
    } else {
        "Check the connection and the RPC URL; it must be a Mainnet endpoint."
    };

    // With `--quiet` the CLI prints nothing about why `network info` failed;
    // whatever the cause, the endpoint did not answer the question.
    let out = match run_stellar(&args).await {
        Ok(out) => out,
        Err(e) => {
            let class = if e.is_timeout() { ErrorClass::Timeout } else { ErrorClass::Network };
            return Err(PreflightError::new(
                RPC_UNAVAILABLE,
                problem_on(name, vault, class, None),
                rpc_unavailable_fix(name),
            ));
        }
    };
    let reported = serde_json::from_str::<serde_json::Value>(&out)
        .ok()
        .and_then(|v| v.get("passphrase").and_then(|p| p.as_str()).map(str::to_string));
    match reported {
        Some(found) if found == expected => Ok(()),
        found => Err(PreflightError::new(
            NETWORK_MISMATCH,
            match found {
                Some(found) => format!(
                    "the {name} endpoint reports the passphrase \"{found}\", not \"{expected}\". \
                     No check was run."
                ),
                None => format!(
                    "the {name} endpoint did not report a passphrase, so it could not be \
                     confirmed. No check was run."
                ),
            },
            fix.to_string(),
        )),
    }
}

/// What a Mainnet run was given.
pub struct MainnetSettings {
    /// From `--rpc-url`, else `AEGIS_MAINNET_RPC_URL`.
    pub rpc_url: Option<String>,
    /// From `--network-passphrase`; only the Mainnet one is accepted.
    pub passphrase: Option<String>,
    /// From `--source-address`: the public key simulations are made from.
    pub source_address: Option<String>,
    /// From `--depositor`: a public key that holds the underlying asset, for
    /// the simulated `deposit` and `mint`. May be left out (`missing_input`).
    pub depositor: Option<String>,
    /// From `--holder`: a public key that holds vault shares, for the
    /// simulated `withdraw` and `redeem`. May be left out (`missing_input`).
    pub holder: Option<String>,
}

/// The RPC URL of a Mainnet run: the flag wins over the variable, and an empty
/// value counts as none.
pub fn resolve_rpc_url(flag: Option<String>, variable: Option<String>) -> Option<String> {
    [flag, variable].into_iter().flatten().map(|u| u.trim().to_string()).find(|u| !u.is_empty())
}

/// How a Mainnet preflight ended: either the reads and simulations may start,
/// or no check runs and this is the error.
pub struct MainnetOutcome {
    pub warnings: Vec<String>,
    pub result: Result<MainnetReady, PreflightError>,
}

/// A Mainnet run whose preflight passed.
pub struct MainnetReady {
    /// Where the reads and simulations go, and the `--source-address` they are
    /// made from.
    pub context: crate::summary::ReadContext,
    /// Read after preflight, before any check.
    pub summary: crate::summary::VaultSummary,
    /// From the same spec read as the interface check, for the security checks.
    pub token_args: TokenArgs,
    pub constructor: Constructor,
}

/// The Mainnet preflight: reads and one simulation, nothing signed or sent.
/// When it passes, the vault summary is read the same way, and the read-only
/// checks may run.
pub async fn run_mainnet(vault: &str, settings: &MainnetSettings) -> MainnetOutcome {
    let mut warnings = Vec::new();
    let result = match mainnet_steps(vault, settings, &mut warnings).await {
        Ok((context, token_args, constructor)) => {
            let summary = crate::summary::read_summary(vault, &context).await;
            Ok(MainnetReady { context, summary, token_args, constructor })
        }
        Err(mut error) => {
            error.mode = labels::MODE_MAINNET_READ_ONLY;
            Err(error)
        }
    };
    MainnetOutcome { warnings, result }
}

/// The preflight steps; on success, where and from whom later reads go.
async fn mainnet_steps(
    vault: &str,
    settings: &MainnetSettings,
    warnings: &mut Vec<String>,
) -> Result<(crate::summary::ReadContext, TokenArgs, Constructor), PreflightError> {
    // What was given, before any process is started.
    let Some(rpc_url) = settings.rpc_url.as_deref() else {
        return Err(PreflightError::new(
            MAINNET_RPC_MISSING,
            "a Mainnet run needs an RPC URL, and none was given; no endpoint is built in".to_string(),
            "Pass --rpc-url <URL> or set AEGIS_MAINNET_RPC_URL.".to_string(),
        ));
    };
    if let Some(passphrase) = settings.passphrase.as_deref()
        && passphrase != net::MAINNET_PASSPHRASE
    {
        return Err(PreflightError::new(
            NETWORK_MISMATCH,
            format!(
                "--network-passphrase is not the Mainnet passphrase \"{}\"",
                net::MAINNET_PASSPHRASE
            ),
            "Leave --network-passphrase out, or give exactly the Mainnet passphrase.".to_string(),
        ));
    }
    let source = match settings.source_address.as_deref() {
        Some(source) if net::is_public_key(source) => source,
        given => {
            return Err(address_refused(match given {
                Some(_) => "--source-address is not a public key (G…)",
                None => "a Mainnet run needs --source-address",
            }));
        }
    };
    let mut addresses = vec![("--source-address", source)];
    for (flag, given) in [("--depositor", &settings.depositor), ("--holder", &settings.holder)] {
        if let Some(address) = given.as_deref() {
            if !net::is_public_key(address) {
                return Err(address_refused(&format!("{flag} is not a public key (G…)")));
            }
            addresses.push((flag, address));
        }
    }
    check_vault_address(vault)?;

    check_stellar_available().await?;
    check_not_a_local_identity(&addresses).await?;

    let network = net::mainnet_flags(rpc_url);
    check_network(&network, net::MAINNET_PASSPHRASE, "Mainnet", vault).await?;
    check_simulation(&network, source).await?;
    contract_hash_read(vault, &network, "Mainnet").await?;

    let probe = interface::probe_on(vault, &network).await;
    match probe.assessment {
        Assessment::Complete => {}
        Assessment::Incomplete { missing, mismatched } => {
            return Err(PreflightError::unsupported_interface(vault, missing, mismatched));
        }
        Assessment::Unreadable(reason) => {
            warnings.push(format!("the interface of {vault} could not be read ({reason})"));
        }
    }
    let context = crate::summary::ReadContext {
        network_name: "mainnet",
        mode: labels::MODE_MAINNET_READ_ONLY,
        network_flags: network,
        source: source.to_string(),
    };
    Ok((context, probe.token_args, probe.constructor))
}

/// The optional identity that pays for the Testnet copy. No preflight asks for
/// it, and a run without it works as it did before.
pub const COPY_ACCOUNT: &str = "aegis-copy";

/// The accounts that could pay for the Testnet copy of a Mainnet vault's code,
/// with their XLM.
#[derive(Debug)]
pub struct Payers {
    /// The test account with the most XLM; `None` when no balance could be read.
    pub richest: Option<(String, f64)>,
    /// What [`COPY_ACCOUNT`] holds; `None` when there is no such identity, or it
    /// is not on Testnet, or its balance could not be read.
    pub copy_account: Option<f64>,
}

async fn copy_account_balance() -> Option<f64> {
    let args = ["keys".to_string(), "address".to_string(), COPY_ACCOUNT.to_string()];
    let address = run_stellar(&args).await.ok()?;
    native_balance(address.trim()).await.ok()?
}

/// The Testnet side of a Mainnet run, before a copy of the vault's code is put
/// there: every identity exists, the endpoint behind `--network testnet`
/// reports the Testnet passphrase (a local entry of that name could point
/// anywhere), and every account exists on Testnet. `Err` is one or two
/// sentences for the reader; it ends the 4 security checks only. `Ok` is who could
/// pay for the copy.
pub async fn testnet_ready(vault: &str, accounts: &[&str]) -> Result<Payers, String> {
    let sentence = |e: PreflightError| {
        let problem = e.problem.trim_end_matches(". No check was run.").trim_end_matches('.');
        format!("{problem} (`{}`).", e.code)
    };
    check_identities(accounts).await.map_err(sentence)?;
    check_network(&net::testnet_flags(), net::TESTNET_PASSPHRASE, "testnet", vault).await.map_err(|e| {
        // The general sentence says the vault could not be looked up, which is
        // not what Testnet is asked for here.
        if e.code == RPC_UNAVAILABLE { "the Testnet RPC could not be used (`rpc_unavailable`).".to_string() } else { sentence(e) }
    })?;
    let Balances { unfunded, warnings, richest } = balances(accounts).await;
    for warning in warnings {
        eprintln!("[WARN] {warning}");
    }
    if unfunded.is_empty() {
        Ok(Payers { richest, copy_account: copy_account_balance().await })
    } else {
        Err(format!(
            "these test accounts do not exist on Testnet yet: {}. Fund each with `stellar keys fund \
             <name> --network testnet`.",
            unfunded.join(", ")
        ))
    }
}

fn address_refused(why: &str) -> PreflightError {
    PreflightError::new(
        MAINNET_ADDRESS_REFUSED,
        why.to_string(),
        "Pass --source-address, and --depositor and --holder when given, with a public key \
         (G…) that is not one of the identities in your local Stellar key store."
            .to_string(),
    )
}

/// No address given for Mainnet may belong to a local identity (decision D6),
/// so that no key on this machine could ever stand behind a Mainnet call. If
/// the identities cannot all be read, the addresses are refused.
async fn check_not_a_local_identity(addresses: &[(&str, &str)]) -> Result<(), PreflightError> {
    let unreadable = || {
        address_refused(
            "the local identities could not all be read, so the given addresses could not be \
             compared with them",
        )
    };
    let listed = run_stellar(&["keys".to_string(), "ls".to_string()]).await.map_err(|_| unreadable())?;
    for name in listed.lines().map(str::trim).filter(|name| !name.is_empty()) {
        let args = ["keys".to_string(), "address".to_string(), name.to_string()];
        let address = run_stellar(&args).await.map_err(|_| unreadable())?;
        let address = address.trim();
        if !net::is_public_key(address) {
            return Err(unreadable());
        }
        if let Some((flag, _)) = addresses.iter().find(|(_, given)| *given == address) {
            return Err(address_refused(&format!(
                "{flag} is the address of the local identity `{name}`"
            )));
        }
    }
    Ok(())
}

/// One read simulated from the source address: `decimals` on the native asset
/// contract, with `--send=no`.
async fn check_simulation(network: &[String], source: &str) -> Result<(), PreflightError> {
    let failed = |e: RpcError| {
        PreflightError::new(
            MAINNET_SIMULATION_FAILED,
            format!(
                "a read-only simulation (`decimals` on the native asset contract) failed on \
                 this endpoint, so the vault was not looked at: {e}"
            ),
            "Check the RPC URL, or use another Mainnet RPC provider.".to_string(),
        )
    };

    let mut id_args: Vec<String> =
        ["contract", "id", "asset", "--asset", "native"].iter().map(|s| s.to_string()).collect();
    id_args.extend_from_slice(network);
    id_args.push("--quiet".to_string());
    let native = run_stellar(&id_args).await.map_err(failed)?;

    let mut args: Vec<String> = ["contract", "invoke", "--id", native.trim(), "--source-account", source]
        .iter()
        .map(|s| s.to_string())
        .collect();
    args.extend_from_slice(network);
    args.extend(["--quiet", "--send=no", "--", "decimals"].map(str::to_string));
    run_stellar(&args).await.map_err(failed)?;
    Ok(())
}

/// The sentence shown when the target could not be confirmed as a contract
/// with Wasm of its own. Built from what `stellar` said when asked again
/// without `--quiet`; never relays an exit code or a placeholder.
#[cfg(test)]
fn vault_not_a_contract_problem(vault: &str, class: ErrorClass, raw: Option<&str>) -> String {
    problem_on("testnet", vault, class, raw)
}

fn problem_on(network: &str, vault: &str, class: ErrorClass, raw: Option<&str>) -> String {
    let raw = raw.unwrap_or("");
    if raw.contains("network built-in asset contract") {
        format!(
            "{vault} is a Stellar Asset Contract. It has no Wasm of its own, so it is \
             not a SEP-56 vault."
        )
    } else if raw.contains("contract not found") {
        format!("{vault} is not a contract on {network}.")
    } else if class == ErrorClass::Network {
        format!("The {network} RPC could not be reached, so {vault} could not be looked up.")
    } else if class == ErrorClass::Timeout {
        format!("The {network} RPC did not answer in time, so {vault} could not be looked up.")
    } else if class == ErrorClass::RateLimited {
        format!(
            "The {network} RPC refused the request because of too many requests (HTTP 429), so \
             {vault} could not be looked up."
        )
    } else {
        format!(
            "{vault} could not be confirmed as a contract on {network}: it does not exist \
             there, or it has no Wasm of its own (a Stellar Asset Contract has none)."
        )
    }
}

/// What to do about [`RPC_UNAVAILABLE`].
fn rpc_unavailable_fix(network: &str) -> String {
    if network == "testnet" {
        "This is not a finding about the vault. Check the connection and run again later. If it \
         keeps happening, check any local network entry called `testnet` (`stellar network ls \
         --long`)."
            .to_string()
    } else {
        "This is not a finding about the vault. Check the connection and the RPC URL, and run \
         again later."
            .to_string()
    }
}

/// (d) The test accounts hold enough XLM to pay their way through a run.
///
/// Advisory only: a thin balance is reported as a warning, never as a reason
/// to stop. Horizon being unreachable is not reported at all -- the checks
/// themselves will surface a network problem soon enough, and a warning about
/// a balance we could not read would only add noise.
async fn check_balances(accounts: &[&str]) -> Vec<String> {
    balances(accounts).await.warnings
}

/// What Horizon says about the test accounts.
struct Balances {
    /// The accounts Horizon does not know.
    unfunded: Vec<String>,
    /// The warnings of [`check_balances`].
    warnings: Vec<String>,
    /// The account with the most XLM, and how much.
    richest: Option<(String, f64)>,
}

async fn balances(accounts: &[&str]) -> Balances {
    let mut unfunded = Vec::new();
    let mut warnings = Vec::new();
    let mut richest: Option<(String, f64)> = None;

    for name in accounts {
        let args = vec!["keys".to_string(), "address".to_string(), (*name).to_string()];
        let Ok(address) = run_stellar(&args).await else { continue };

        let found = native_balance(&address).await;
        if let Ok(Some(balance)) = found
            && richest.as_ref().is_none_or(|(_, most)| balance > *most)
        {
            richest = Some(((*name).to_string(), balance));
        }
        match found {
            Ok(Some(balance)) if balance < LOW_BALANCE_XLM => warnings.push(format!(
                "{name} ({address}) holds {balance:.1} XLM, under the {LOW_BALANCE_XLM:.0} XLM \
                 a run is expected to need; top it up with Friendbot if a check runs out of funds"
            )),
            Ok(None) => {
                unfunded.push((*name).to_string());
                warnings.push(format!(
                    "{name} ({address}) does not exist on testnet yet; fund it with \
                     `stellar keys fund {name} --network testnet`"
                ));
            }
            _ => {}
        }
    }

    Balances { unfunded, warnings, richest }
}

/// The address [`native_balance`] reports as unknown under a recording runner.
#[cfg(test)]
pub const UNFUNDED_IN_TESTS: &str = "GUNFUNDED";
/// The address with the largest balance under a recording runner.
#[cfg(test)]
pub const RICHEST_IN_TESTS: &str = "GRICHEST";
/// Addresses of [`COPY_ACCOUNT`] with enough XLM, and with too little.
#[cfg(test)]
pub const COPY_ACCOUNT_IN_TESTS: &str = "GCOPYACCOUNT";
#[cfg(test)]
pub const POOR_COPY_ACCOUNT_IN_TESTS: &str = "GPOORCOPYACCOUNT";

/// Reads an account's native balance from Horizon. `Ok(None)` means Horizon
/// knows nothing about the account, which for testnet means unfunded.
async fn native_balance(address: &str) -> Result<Option<f64>, String> {
    #[derive(serde::Deserialize)]
    struct Account {
        balances: Vec<Balance>,
    }
    #[derive(serde::Deserialize)]
    struct Balance {
        asset_type: String,
        balance: String,
    }

    // Under test with a recording runner there is no network: a funded account,
    // except the address the tests use for an unfunded one.
    #[cfg(test)]
    if crate::rpc::testing::recording() {
        return Ok(match address {
            UNFUNDED_IN_TESTS => None,
            RICHEST_IN_TESTS => Some(20_000.0),
            COPY_ACCOUNT_IN_TESTS => Some(9_000.0),
            POOR_COPY_ACCOUNT_IN_TESTS => Some(50.0),
            _ => Some(10_000.0),
        });
    }

    let url = format!("https://horizon-testnet.stellar.org/accounts/{address}");
    let response = reqwest::get(&url).await.map_err(|e| e.to_string())?;

    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }

    let account: Account = response.json().await.map_err(|e| e.to_string())?;
    Ok(account
        .balances
        .iter()
        .find(|b| b.asset_type == "native")
        .and_then(|b| b.balance.parse::<f64>().ok()))
}

#[cfg(test)]
mod tests {
    use super::{parse_major, vault_not_a_contract_problem, PreflightError, UNSUPPORTED_INTERFACE};
    use crate::interface::Mismatch;
    use crate::rpc::ErrorClass;

    const V: &str = "CAAA";

    #[test]
    fn other_preflight_errors_keep_their_json_shape_and_headline() {
        let e = PreflightError::new("identities_missing", "p".to_string(), "f".to_string());
        assert_eq!(
            serde_json::to_string(&e).unwrap(),
            r#"{"error":"preflight_failed","code":"identities_missing","problem":"p","fix":"f","mode":"testnet","spec":"SEP-0056 v0.1.2 (Draft)"}"#
        );
        assert_eq!(e.headline(), "Prerequisite missing");
    }

    #[test]
    fn an_unsupported_interface_lists_its_functions_in_the_json() {
        let e = PreflightError::unsupported_interface(
            V,
            vec!["mint".to_string()],
            vec![Mismatch {
                name: "deposit".to_string(),
                expected: "deposit(assets: i128) -> i128".to_string(),
                found: "deposit(amount: i128) -> i128".to_string(),
            }],
        );
        assert_eq!(e.code, UNSUPPORTED_INTERFACE);
        assert_eq!(e.headline(), "Unsupported interface");
        let json: serde_json::Value = serde_json::to_value(&e).unwrap();
        assert_eq!(json["error"], "preflight_failed");
        assert_eq!(json["missing_functions"], serde_json::json!(["mint"]));
        assert_eq!(json["mismatched_functions"][0]["found"], "deposit(amount: i128) -> i128");
        assert!(json["problem"].as_str().unwrap().contains("Missing (1 of the 16"));
    }

    #[test]
    fn a_stellar_asset_contract_is_named_as_such() {
        let text = "error: cannot fetch wasm for contract because the contract is a network built-in asset contract that does not have a downloadable code binary";
        let msg = vault_not_a_contract_problem(V, ErrorClass::NotAStandardVault, Some(text));
        assert!(msg.contains("Stellar Asset Contract"));
        assert!(!msg.contains("exit code") && !msg.contains("no stderr"));
    }

    #[test]
    fn a_missing_contract_says_it_is_not_on_testnet() {
        let msg = vault_not_a_contract_problem(V, ErrorClass::NotAStandardVault, Some("error: contract not found: CAAA"));
        assert_eq!(msg, "CAAA is not a contract on testnet.");
    }

    #[test]
    fn an_unreachable_rpc_is_not_blamed_on_the_address() {
        let msg = vault_not_a_contract_problem(V, ErrorClass::Network, Some("client error (Connect)"));
        assert!(msg.contains("could not be reached"));
    }

    #[test]
    fn no_text_at_all_still_gives_a_plain_message() {
        let msg = vault_not_a_contract_problem(V, ErrorClass::Unclassified, None);
        assert!(msg.contains("could not be confirmed"));
        assert!(!msg.contains("exit code") && !msg.contains("no stderr"));
    }

    #[test]
    fn reads_the_major_version_from_the_cli_banner() {
        assert_eq!(parse_major("stellar 28.0.0 (300aaf69ab)"), Some(28));
        assert_eq!(parse_major("stellar 29.1.4"), Some(29));
        assert_eq!(parse_major("stellar 7.0.0"), Some(7));
    }

    #[test]
    fn returns_nothing_when_there_is_no_version_to_read() {
        assert_eq!(parse_major("stellar"), None);
        assert_eq!(parse_major(""), None);
    }
}

#[cfg(test)]
mod network_tests {
    use super::*;
    use crate::net::{mainnet_policy, MAINNET_PASSPHRASE, TESTNET_PASSPHRASE};
    use crate::rpc::testing;

    const RPC: &str = "https://rpc.example.org";
    const VAULT: &str = "CAMDXP2QABDOUMU6F6WPQ5HVKVXCD4MOWPLBZF4KHIBXAD7NT3AGYTNF";
    const NATIVE: &str = "CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC";
    /// Public keys (no secret exists for either in this repository).
    const SOURCE: &str = "GADM7IRJPB5WVSD5CGLEMMWHWUP7TPCX63F75FWXOYU3UWVYHA4LNNF6";
    const LOCAL: &str = "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF";
    const CONFORMING_SPEC: &str = include_str!("../testdata/interface/reference.json");
    const OTHER_SPEC: &str = include_str!("../testdata/interface/celengan.json");

    /// What the fake `stellar` answers.
    #[derive(Clone, Copy, PartialEq)]
    enum World {
        Good,
        AssetContract,
        NotSep56,
        TestnetEndpoint,
        Unreachable,
        SimulationFails,
        LocalSource,
        UnreadableIdentity,
    }

    fn failed() -> RpcError {
        RpcError::CommandFailed { exit_code: Some(1), stderr: "error: client error (Connect)".to_string() }
    }

    fn reply(world: World, args: &[String]) -> Result<String, RpcError> {
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        match words.as_slice() {
            ["--version"] => Ok("stellar 28.0.0 (fake)".to_string()),
            ["keys", "ls"] => Ok("alice\nbob".to_string()),
            ["keys", "address", "bob"] if world == World::UnreadableIdentity => Err(failed()),
            ["keys", "address", "bob"] if world == World::LocalSource => Ok(SOURCE.to_string()),
            ["keys", "address", _] => Ok(LOCAL.to_string()),
            ["network", "info", ..] => match world {
                World::Unreachable => Err(failed()),
                World::TestnetEndpoint => Ok(format!(r#"{{"passphrase":"{TESTNET_PASSPHRASE}"}}"#)),
                _ => Ok(format!(r#"{{"passphrase":"{MAINNET_PASSPHRASE}"}}"#)),
            },
            ["contract", "id", "asset", ..] => Ok(NATIVE.to_string()),
            ["contract", "invoke", ..] if world == World::SimulationFails => Err(failed()),
            ["contract", "invoke", ..] => Ok("7".to_string()),
            ["contract", "info", "hash", ..] if world == World::AssetContract => Err(RpcError::CommandFailed {
                exit_code: Some(1),
                stderr: "❌ error: cannot fetch wasm for contract because the contract is a network built-in \
                         asset contract that does not have a downloadable code binary"
                    .to_string(),
            }),
            ["contract", "info", "hash", ..] => Ok("ab".repeat(32)),
            ["contract", "info", "interface", ..] => Ok(
                if world == World::NotSep56 { OTHER_SPEC } else { CONFORMING_SPEC }.to_string(),
            ),
            _ => panic!("a command the Mainnet preflight must not run: {words:?}"),
        }
    }

    fn settings() -> MainnetSettings {
        MainnetSettings {
            rpc_url: Some(RPC.to_string()),
            passphrase: None,
            source_address: Some(SOURCE.to_string()),
            depositor: None,
            holder: None,
        }
    }

    /// What `run_in` returns for a preflight that passed.
    const PASSED: &str = "passed";

    /// Runs the Mainnet preflight in the given world and returns the error code
    /// and every argument list `run_stellar` started a command with.
    async fn run_in(world: World, settings: MainnetSettings) -> (&'static str, Vec<Vec<String>>) {
        testing::install(move |args| reply(world, args));
        let outcome = run_mainnet(VAULT, &settings).await;
        let code = match &outcome.result {
            Ok(ready) => {
                assert_eq!(ready.summary.mode, "mainnet_read_only");
                assert_eq!(ready.context.source, SOURCE);
                PASSED
            }
            Err(error) => {
                assert_eq!(error.mode, "mainnet_read_only");
                error.code
            }
        };
        (code, testing::take_calls())
    }

    /// SOW 2 evidence: whatever happens, the Mainnet path only reads and
    /// simulates. No command signs, sends, uploads or deploys.
    #[tokio::test]
    async fn mainnet_path_never_signs_or_submits_a_transaction() {
        let mut invokes = 0;
        for (world, code) in [
            (World::Good, PASSED),
            (World::AssetContract, "vault_not_a_contract"),
            (World::NotSep56, UNSUPPORTED_INTERFACE),
            (World::TestnetEndpoint, NETWORK_MISMATCH),
            (World::Unreachable, RPC_UNAVAILABLE),
            (World::SimulationFails, MAINNET_SIMULATION_FAILED),
            (World::LocalSource, MAINNET_ADDRESS_REFUSED),
            (World::UnreadableIdentity, MAINNET_ADDRESS_REFUSED),
        ] {
            let (found, calls) = run_in(world, settings()).await;
            assert_eq!(found, code);
            for call in calls {
                assert_eq!(mainnet_policy(&call), Ok(()), "{call:?}");
                assert!(!net::is_testnet_class(&call), "{call:?}");
                for forbidden in ["deploy", "upload", "install", "tx", "generate", "fund", "secret", "sign", "--send=yes"] {
                    assert!(!call.iter().any(|a| a == forbidden), "{forbidden}: {call:?}");
                }
                assert!(!call.iter().any(|a| a.starts_with("--sign-with")), "{call:?}");
                if call.get(1).map(String::as_str) == Some("invoke") {
                    invokes += 1;
                    assert_eq!(call.iter().filter(|a| *a == "--send=no").count(), 1, "{call:?}");
                    let at = call.iter().position(|a| a == "--source-account").unwrap();
                    assert_eq!(call[at + 1], SOURCE, "{call:?}");
                }
            }
        }
        assert!(invokes >= 3, "the simulation was not reached: {invokes}");
    }

    #[tokio::test]
    async fn mainnet_without_rpc_url_is_refused_with_no_stellar_call() {
        let (code, calls) = run_in(World::Good, MainnetSettings { rpc_url: None, ..settings() }).await;
        assert_eq!(code, MAINNET_RPC_MISSING);
        assert!(calls.is_empty(), "{calls:?}");
    }

    #[test]
    fn rpc_url_flag_wins_over_the_variable() {
        let s = |v: &str| Some(v.to_string());
        assert_eq!(resolve_rpc_url(s("https://flag"), s("https://env")), s("https://flag"));
        assert_eq!(resolve_rpc_url(None, s("https://env")), s("https://env"));
        assert_eq!(resolve_rpc_url(s(" "), s("https://env")), s("https://env"));
        assert_eq!(resolve_rpc_url(None, s("")), None);
    }

    #[tokio::test]
    async fn another_passphrase_setting_is_network_mismatch_with_no_stellar_call() {
        let given = MainnetSettings { passphrase: Some(TESTNET_PASSPHRASE.to_string()), ..settings() };
        let (code, calls) = run_in(World::Good, given).await;
        assert_eq!(code, NETWORK_MISMATCH);
        assert!(calls.is_empty(), "{calls:?}");
        let given = MainnetSettings { passphrase: Some(MAINNET_PASSPHRASE.to_string()), ..settings() };
        assert_eq!(run_in(World::Good, given).await.0, PASSED);
    }

    #[tokio::test]
    async fn another_passphrase_from_the_rpc_is_network_mismatch() {
        let (code, calls) = run_in(World::TestnetEndpoint, settings()).await;
        assert_eq!(code, NETWORK_MISMATCH);
        // Nothing is asked about the vault after the mismatch.
        assert!(calls.iter().all(|c| c[0] != "contract"), "{calls:?}");
    }

    #[tokio::test]
    async fn source_address_that_is_not_a_public_key_is_refused() {
        for given in [None, Some("alice".to_string()), Some(VAULT.to_string())] {
            let (code, calls) = run_in(World::Good, MainnetSettings { source_address: given, ..settings() }).await;
            assert_eq!(code, MAINNET_ADDRESS_REFUSED);
            assert!(calls.is_empty(), "{calls:?}");
        }
    }

    #[tokio::test]
    async fn depositor_or_holder_that_is_not_a_public_key_is_refused() {
        for (flag, given) in [("depositor", "alice"), ("holder", "SBAD"), ("holder", VAULT)] {
            let mut s = settings();
            if flag == "depositor" { s.depositor = Some(given.to_string()) } else { s.holder = Some(given.to_string()) }
            let (code, calls) = run_in(World::Good, s).await;
            assert_eq!(code, MAINNET_ADDRESS_REFUSED, "{flag} {given}");
            assert!(calls.is_empty(), "{calls:?}");
        }
    }

    #[tokio::test]
    async fn a_holder_that_is_a_local_identity_is_refused_d6() {
        // `keys address <any>` answers LOCAL in the fake world.
        let s = MainnetSettings { holder: Some(LOCAL.to_string()), ..settings() };
        testing::install(|args| reply(World::Good, args));
        let outcome = run_mainnet(VAULT, &s).await;
        let calls = testing::take_calls();
        let Err(error) = outcome.result else { panic!("a local identity's address was accepted") };
        assert_eq!(error.code, MAINNET_ADDRESS_REFUSED);
        assert!(error.problem.starts_with("--holder is the address of the local identity"), "{}", error.problem);
        assert!(calls.iter().all(|c| c[0] == "keys" || c[0] == "--version"), "{calls:?}");
    }

    #[tokio::test]
    async fn source_address_of_a_local_identity_is_refused_before_any_network_call() {
        let (code, calls) = run_in(World::LocalSource, settings()).await;
        assert_eq!(code, MAINNET_ADDRESS_REFUSED);
        assert!(calls.iter().all(|c| c[0] == "keys" || c[0] == "--version"), "{calls:?}");
    }

    #[tokio::test]
    async fn testnet_endpoint_with_another_passphrase_is_network_mismatch() {
        testing::install(|_| Ok(format!(r#"{{"passphrase":"{MAINNET_PASSPHRASE}"}}"#)));
        let Err(error) = check_network(&net::testnet_flags(), TESTNET_PASSPHRASE, "testnet", VAULT).await else {
            panic!("a Mainnet passphrase passed the Testnet check")
        };
        assert_eq!(error.code, NETWORK_MISMATCH);
        assert_eq!(error.mode, "testnet");
        assert_eq!(testing::take_calls().len(), 1);
    }

    /// Runs the Testnet network and contract steps against a fake `stellar`
    /// whose `network info` and `contract info hash` give the replies set.
    async fn testnet_code(
        network_info: fn() -> Result<String, RpcError>,
        info_hash: fn() -> Result<String, RpcError>,
    ) -> &'static str {
        testing::install(move |args| match args.get(1).map(String::as_str) {
            Some("info") if args[0] == "network" => network_info(),
            Some("info") => info_hash(),
            _ => panic!("not expected here: {args:?}"),
        });
        let result = match check_network(&net::testnet_flags(), TESTNET_PASSPHRASE, "testnet", VAULT).await {
            Ok(()) => check_vault_is_a_contract(VAULT).await,
            Err(e) => Err(e),
        };
        testing::take_calls();
        match result {
            Ok(()) => "ok",
            Err(e) => {
                assert_eq!(e.mode, "testnet");
                if e.code == RPC_UNAVAILABLE {
                    assert_eq!(e.headline(), "RPC unavailable");
                    assert!(e.fix.contains("not a finding about the vault"), "{}", e.fix);
                }
                e.code
            }
        }
    }

    fn testnet_ok() -> Result<String, RpcError> {
        Ok(format!(r#"{{"passphrase":"{TESTNET_PASSPHRASE}"}}"#))
    }
    fn hash_ok() -> Result<String, RpcError> {
        Ok("ab".repeat(32))
    }
    fn silent() -> Result<String, RpcError> {
        Err(RpcError::CommandFailed { exit_code: Some(1), stderr: String::new() })
    }
    fn stopped() -> Result<String, RpcError> {
        Err(RpcError::Timeout { secs: 60 })
    }
    fn connect() -> Result<String, RpcError> {
        Err(failed())
    }
    fn rate_limited() -> Result<String, RpcError> {
        Err(RpcError::CommandFailed { exit_code: Some(1), stderr: "❌ error: Request rejected `429`".to_string() })
    }
    fn not_found() -> Result<String, RpcError> {
        Err(RpcError::CommandFailed { exit_code: Some(1), stderr: format!("❌ error: contract not found: {VAULT}") })
    }

    #[tokio::test]
    async fn an_unreachable_rpc_in_preflight_is_rpc_unavailable_not_the_vault() {
        // `network info` fails (silently, as with --quiet, or stopped by the limit).
        assert_eq!(testnet_code(silent, hash_ok).await, RPC_UNAVAILABLE);
        assert_eq!(testnet_code(stopped, hash_ok).await, RPC_UNAVAILABLE);
        // `network info` answers; the contract lookup then fails because of the RPC.
        assert_eq!(testnet_code(testnet_ok, connect).await, RPC_UNAVAILABLE);
        assert_eq!(testnet_code(testnet_ok, stopped).await, RPC_UNAVAILABLE);
        assert_eq!(testnet_code(testnet_ok, rate_limited).await, RPC_UNAVAILABLE);
    }

    #[tokio::test]
    async fn an_address_that_is_not_a_contract_is_still_vault_not_a_contract() {
        assert_eq!(testnet_code(testnet_ok, not_found).await, "vault_not_a_contract");
        // A failure with no text at all, also when repeated, stays as before.
        assert_eq!(testnet_code(testnet_ok, silent).await, "vault_not_a_contract");
        assert_eq!(testnet_code(testnet_ok, hash_ok).await, "ok");
    }

    #[test]
    fn rpc_unavailable_problems_name_the_cause() {
        assert!(problem_on("testnet", VAULT, ErrorClass::Timeout, None).contains("did not answer in time"));
        assert!(problem_on("testnet", VAULT, ErrorClass::RateLimited, None).contains("HTTP 429"));
        assert!(problem_on("testnet", VAULT, ErrorClass::Network, None).contains("could not be reached"));
    }

    #[tokio::test]
    async fn testnet_argument_lists_are_unchanged() {
        testing::install(|args| reply(World::Good, args));
        assert!(check_vault_is_a_contract(VAULT).await.is_ok());
        interface::probe(VAULT).await;
        let calls: Vec<String> = testing::take_calls().iter().map(|c| c.join(" ")).collect();
        assert_eq!(
            calls,
            [
                format!("contract info hash --contract-id {VAULT} --network testnet --quiet"),
                format!("contract info interface --contract-id {VAULT} --network testnet --output json --quiet"),
            ]
        );
    }
}
