use std::fmt;
use std::process::Stdio;

use serde_json::Value;
use tokio::process::Command;

/// Errors that can occur while running a `stellar` CLI subprocess.
#[derive(Debug)]
pub enum RpcError {
    /// The `stellar` binary could not be spawned (e.g. not found on PATH).
    Spawn(std::io::Error),
    /// The process exited with a non-zero status.
    CommandFailed {
        exit_code: Option<i32>,
        stderr: String,
    },
    /// The process exited successfully (status 0) but still wrote to
    /// stderr. With `--quiet` this should only happen for genuine
    /// warnings, so it is treated as an error condition.
    UnexpectedStderr(String),
    /// Stdout was not valid JSON.
    InvalidJson {
        raw: String,
        source: serde_json::Error,
    },
    /// The read-only gate (`net::mainnet_policy`) refused the argument list.
    /// No process was started.
    Refused(String),
    /// The process did not finish within the per-command limit
    /// ([`command_timeout`]) and was stopped. If the command was a
    /// transaction, it may still have reached the network; it is never run a
    /// second time.
    Timeout { secs: u64 },
}

/// Environment variable with the per-command limit, in whole seconds.
pub const COMMAND_TIMEOUT_VAR: &str = "AEGIS_COMMAND_TIMEOUT_SECS";
/// Per-command limit when [`COMMAND_TIMEOUT_VAR`] is unset or not a positive
/// whole number. Stellar CLI 28.0.0 gives up on an RPC request that gets no
/// answer after about 60 s by itself ("Request timeout"); this limit also
/// covers a process that never ends for another reason.
pub const DEFAULT_COMMAND_TIMEOUT_SECS: u64 = 60;

/// Reads the per-command limit from a value of [`COMMAND_TIMEOUT_VAR`].
fn parse_command_timeout(value: Option<&str>) -> u64 {
    value
        .and_then(|v| v.trim().parse::<u64>().ok())
        .filter(|secs| *secs > 0)
        .unwrap_or(DEFAULT_COMMAND_TIMEOUT_SECS)
}

/// The per-command limit for this process, in seconds.
pub fn command_timeout_secs() -> u64 {
    parse_command_timeout(std::env::var(COMMAND_TIMEOUT_VAR).ok().as_deref())
}

/// Awaits `output` for at most `secs` seconds. When the limit passes, the
/// future is dropped; with `kill_on_drop` set on the command, that stops the
/// process.
async fn output_within<F>(output: F, secs: u64) -> Result<std::process::Output, RpcError>
where
    F: std::future::Future<Output = std::io::Result<std::process::Output>>,
{
    match tokio::time::timeout(std::time::Duration::from_secs(secs), output).await {
        Ok(result) => result.map_err(RpcError::Spawn),
        Err(_) => Err(RpcError::Timeout { secs }),
    }
}

impl fmt::Display for RpcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RpcError::Spawn(e) => write!(f, "failed to spawn `stellar` process: {e}"),
            RpcError::CommandFailed { exit_code, stderr } => write!(
                f,
                "`stellar` command failed (exit code {:?}): {}",
                exit_code,
                if stderr.is_empty() {
                    "<no stderr output>"
                } else {
                    stderr
                }
            ),
            RpcError::UnexpectedStderr(stderr) => write!(
                f,
                "`stellar` command exited successfully but wrote to stderr: {stderr}"
            ),
            RpcError::InvalidJson { raw, source } => write!(
                f,
                "failed to parse `stellar` command output as JSON: {source} (raw output: {raw:?})"
            ),
            RpcError::Refused(why) => f.write_str(why),
            RpcError::Timeout { secs } => write!(
                f,
                "`stellar` command did not finish within {secs} s and was stopped; it was not run again"
            ),
        }
    }
}

impl std::error::Error for RpcError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            RpcError::Spawn(e) => Some(e),
            RpcError::InvalidJson { source, .. } => Some(source),
            RpcError::CommandFailed { .. }
            | RpcError::UnexpectedStderr(_)
            | RpcError::Refused(_)
            | RpcError::Timeout { .. } => None,
        }
    }
}

/// Runs `stellar` with the given fully-formed argument list as a
/// subprocess, and returns trimmed stdout after verifying the process
/// exited successfully and wrote nothing to stderr.
///
/// Callers are responsible for placing `--quiet` correctly in `args`
/// (before any `--` subcommand-argument separator), since appending it
/// blindly at the end could land it past a `--` and be misinterpreted as
/// a positional argument to the invoked contract function instead of a
/// top-level CLI flag.
pub(crate) async fn run_stellar(args: &[String]) -> Result<String, RpcError> {
    // The one gate every `stellar` process passes (see `net.rs`). A list for
    // Testnet goes straight through; anything else must be on the read-only
    // allow-list, or no process is started.
    let verdict = crate::net::mainnet_policy(args);
    crate::command_log::record(args, verdict.as_ref().err());
    verdict.map_err(|refusal| RpcError::Refused(refusal.to_string()))?;

    #[cfg(test)]
    if let Some(reply) = testing::replay(args) {
        return reply;
    }

    let mut command = Command::new("stellar");
    command.args(args).stdin(Stdio::null()).kill_on_drop(true);
    for variable in crate::net::env_to_scrub() {
        command.env_remove(variable);
    }
    // A command that never ends would hold the whole run. Past the limit the
    // process is stopped and the call is reported as timed out; nothing here
    // or in the callers runs it again.
    let output = output_within(command.output(), command_timeout_secs()).await?;

    let mut stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    // An RPC URL can carry a key, and the CLI may quote it in an error.
    if !crate::net::is_testnet_class(args) {
        stderr = crate::net::redact_output(args, &stderr);
    }

    if !output.status.success() {
        return Err(RpcError::CommandFailed {
            exit_code: output.status.code(),
            stderr,
        });
    }

    if !stderr.is_empty() {
        return Err(RpcError::UnexpectedStderr(stderr));
    }

    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// The full argument list for `stellar contract invoke`.
///
/// `quiet` adds `--quiet` and `simulate_only` adds `--send=no`, which makes the
/// CLI simulate the call and never sign or submit a transaction. The normal
/// call ([`invoke_contract`]) is `quiet = true, simulate_only = false`; the
/// other combinations exist only for [`diagnose_invoke`].
fn invoke_args(
    contract_id: &str,
    function_name: &str,
    args: &[String],
    source_account: &str,
    quiet: bool,
    simulate_only: bool,
) -> Vec<String> {
    invoke_args_on(&crate::net::testnet_flags(), contract_id, function_name, args, source_account, quiet, simulate_only)
}

/// [`invoke_args`] on the network that `network` names (`--network testnet`,
/// or a Mainnet RPC URL and passphrase from `net::mainnet_flags`). With the
/// Testnet flags the list is exactly the one [`invoke_args`] has always built.
fn invoke_args_on(
    network: &[String],
    contract_id: &str,
    function_name: &str,
    args: &[String],
    source_account: &str,
    quiet: bool,
    simulate_only: bool,
) -> Vec<String> {
    let mut full_args: Vec<String> = vec![
        "contract".to_string(),
        "invoke".to_string(),
        "--id".to_string(),
        contract_id.to_string(),
        "--source-account".to_string(),
        source_account.to_string(),
    ];
    full_args.extend(network.iter().cloned());
    if quiet {
        full_args.push("--quiet".to_string());
    }
    if simulate_only {
        full_args.push("--send=no".to_string());
    }
    full_args.push("--".to_string());
    full_args.push(function_name.to_string());
    full_args.extend(args.iter().cloned());
    full_args
}

/// The full argument list for `stellar contract info hash`.
fn info_hash_args(contract_id: &str, quiet: bool) -> Vec<String> {
    info_hash_args_on(&crate::net::testnet_flags(), contract_id, quiet)
}

/// [`info_hash_args`] on the network that `network` names.
fn info_hash_args_on(network: &[String], contract_id: &str, quiet: bool) -> Vec<String> {
    let mut args = vec![
        "contract".to_string(),
        "info".to_string(),
        "hash".to_string(),
        "--contract-id".to_string(),
        contract_id.to_string(),
    ];
    args.extend(network.iter().cloned());
    if quiet {
        args.push("--quiet".to_string());
    }
    args
}

/// Invokes a function on a deployed Soroban contract by wrapping
/// `stellar contract invoke` as a subprocess (rather than talking to
/// RPC/XDR directly), and parses its stdout as JSON.
///
/// Runs:
/// `stellar contract invoke --id <contract_id> --source-account <source_account>
///  --network testnet --quiet -- <function_name> <args...>`
pub async fn invoke_contract(
    contract_id: &str,
    function_name: &str,
    args: &[String],
    source_account: &str,
) -> Result<Value, RpcError> {
    let full_args = invoke_args(contract_id, function_name, args, source_account, true, false);

    parse_invoke_output(run_stellar(&full_args).await?)
}

/// The JSON a `stellar contract invoke` printed; empty output is `null`.
fn parse_invoke_output(stdout: String) -> Result<Value, RpcError> {
    if stdout.is_empty() {
        return Ok(Value::Null);
    }

    serde_json::from_str(&stdout).map_err(|source| RpcError::InvalidJson {
        raw: stdout,
        source,
    })
}

/// Simulates a contract call: `stellar contract invoke` with `--quiet` and
/// `--send=no` on `network`, from `source` (a Testnet identity name or a `G…`
/// public key). The node runs the call against the current ledger and returns
/// its result; nothing is signed, sent or written. A simulation does not check
/// signatures, so a successful one does not show that a real signature would
/// be accepted.
///
/// Used by the read-only mode (`--read-only`, and every Mainnet run) for the
/// calls to the target vault, and meant to be reused by the comparison of
/// simulated and real results.
pub async fn simulate_contract(
    contract_id: &str,
    function_name: &str,
    args: &[String],
    source: &str,
    network: &[String],
) -> Result<Value, RpcError> {
    let full_args = invoke_args_on(network, contract_id, function_name, args, source, true, true);
    parse_invoke_output(run_stellar(&full_args).await?)
}

/// Deploys a new instance of an already-uploaded contract (identified by
/// its wasm hash, so no re-upload is needed) via `stellar contract
/// deploy`, and returns the newly deployed contract's address.
///
/// Runs:
/// `stellar contract deploy --wasm-hash <wasm_hash> --source-account <source_account>
///  --network testnet --quiet -- <constructor_args...>`
pub async fn deploy_contract(
    wasm_hash: &str,
    source_account: &str,
    constructor_args: &[String],
) -> Result<String, RpcError> {
    let mut full_args: Vec<String> = vec![
        "contract".to_string(),
        "deploy".to_string(),
        "--wasm-hash".to_string(),
        wasm_hash.to_string(),
        "--source-account".to_string(),
        source_account.to_string(),
        "--network".to_string(),
        "testnet".to_string(),
        "--quiet".to_string(),
        "--".to_string(),
    ];
    full_args.extend(constructor_args.iter().cloned());

    run_stellar(&full_args).await
}

/// The highest fee, in XLM, that uploading the Wasm in `file` to Testnet may
/// take right now, from a simulation of an unsigned transaction. `None` when it
/// cannot be found out. Nothing is signed or sent.
///
/// Code that is already on Testnet costs next to nothing; for new code the price
/// is nearly all rent and moves with the size of Testnet's state
/// (`docs/sow2/copy-upload-cost.md`).
pub async fn testnet_upload_fee(file: &str, account: &str) -> Option<f64> {
    let mut args: Vec<String> =
        ["contract", "upload", "--wasm", file, "--source-account", account].iter().map(|s| s.to_string()).collect();
    args.extend(crate::net::testnet_flags());
    args.extend(["--optimize=false", "--build-only", "--quiet"].iter().map(|s| s.to_string()));
    let transaction = run_stellar(&args).await.ok()?;

    // Under test with a recording runner there is no network: the reply to the
    // command above is the fee itself.
    #[cfg(test)]
    if testing::recording() {
        return transaction.parse().ok();
    }

    let request = serde_json::json!({
        "jsonrpc": "2.0", "id": 1, "method": "simulateTransaction",
        "params": { "transaction": transaction.trim() },
    });
    let answer: serde_json::Value = reqwest::Client::new()
        .post("https://soroban-testnet.stellar.org")
        .timeout(std::time::Duration::from_secs(20))
        .json(&request)
        .send()
        .await
        .ok()?
        .json()
        .await
        .ok()?;
    upload_fee_in(&answer)
}

/// `minResourceFee` (stroops, as text) of a simulation answer, in XLM.
fn upload_fee_in(answer: &serde_json::Value) -> Option<f64> {
    let result = answer.get("result")?;
    if result.get("error").is_some() {
        return None;
    }
    let stroops: f64 = result.get("minResourceFee")?.as_str()?.parse().ok()?;
    Some(stroops / 10_000_000.0)
}

/// Fetches the SHA-256 hash of a deployed contract's Wasm executable, by
/// its contract address, via `stellar contract info hash`.
///
/// Runs:
/// `stellar contract info hash --contract-id <contract_id> --network testnet --quiet`
///
/// Note: this fails for a Stellar Asset Contract (SAC), which has no Wasm
/// of its own — a useful signal that `contract_id` isn't actually a
/// Soroban vault contract if this errors unexpectedly.
pub async fn fetch_wasm_hash(contract_id: &str) -> Result<String, RpcError> {
    run_stellar(&info_hash_args(contract_id, true)).await
}

/// [`fetch_wasm_hash`] on the network that `network` names: a read.
pub async fn fetch_wasm_hash_on(network: &[String], contract_id: &str) -> Result<String, RpcError> {
    run_stellar(&info_hash_args_on(network, contract_id, true)).await
}

/// Fetches the current ledger sequence from Horizon testnet.
///
/// Used to compute a `live_until_ledger` value for `approve()` calls that
/// is sure not to be expired already at the time the transaction
/// executes — the vault's `FungibleTokenError::InvalidLiveUntilLedger`
/// check requires `live_until_ledger >= current ledger sequence`, so a
/// hardcoded constant would eventually go stale as the network progresses.
pub async fn fetch_current_ledger_sequence() -> Result<u32, String> {
    #[derive(serde::Deserialize)]
    struct HorizonRoot {
        history_latest_ledger: u32,
    }

    // Under test with a recording runner there is no network: a fixed ledger.
    #[cfg(test)]
    if testing::recording() {
        return Ok(1_000_000);
    }

    let response = reqwest::get("https://horizon-testnet.stellar.org/")
        .await
        .map_err(|e| format!("Horizon request failed: {e}"))?;

    let body: HorizonRoot = response
        .json()
        .await
        .map_err(|e| format!("failed to parse Horizon response: {e}"))?;

    Ok(body.history_latest_ledger)
}

/// A recording runner for tests: in place of starting `stellar`, `run_stellar`
/// writes the argument list down and takes the reply from a function the test
/// gives. The gate has already run by then, so a refused list never reaches
/// it. Per thread, so tests that run in parallel do not see each other.
#[cfg(test)]
pub(crate) mod testing {
    use super::RpcError;
    use std::cell::RefCell;

    type Reply = Box<dyn FnMut(&[String]) -> Result<String, RpcError>>;

    struct Recorder {
        calls: Vec<Vec<String>>,
        reply: Reply,
    }

    thread_local! {
        static RECORDER: RefCell<Option<Recorder>> = const { RefCell::new(None) };
    }

    /// Starts recording on this thread.
    pub(crate) fn install(reply: impl FnMut(&[String]) -> Result<String, RpcError> + 'static) {
        RECORDER.with(|r| *r.borrow_mut() = Some(Recorder { calls: Vec::new(), reply: Box::new(reply) }));
    }

    /// Stops recording and returns every argument list seen.
    pub(crate) fn take_calls() -> Vec<Vec<String>> {
        RECORDER.with(|r| r.borrow_mut().take().map(|rec| rec.calls).unwrap_or_default())
    }

    pub(crate) fn recording() -> bool {
        RECORDER.with(|r| r.borrow().is_some())
    }

    pub(super) fn replay(args: &[String]) -> Option<Result<String, RpcError>> {
        RECORDER.with(|r| {
            r.borrow_mut().as_mut().map(|rec| {
                rec.calls.push(args.to_vec());
                (rec.reply)(args)
            })
        })
    }
}

/// Which kind of `stellar` command an error text came from. The same words can
/// mean different things for different commands, so [`classify_error_text`]
/// is told which one it is looking at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum CommandKind {
    /// `stellar contract invoke`
    Invoke,
    /// `stellar contract deploy`
    Deploy,
    /// `stellar contract info ...`
    Info,
}

/// What an error from `stellar` is known to be about. `Unclassified` is the
/// answer whenever the text does not match a rule that was checked against a
/// real error; it is never a guess.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum ErrorClass {
    /// A token transfer failed because the paying account holds too little.
    InsufficientTokenBalance,
    /// A vault's constructor does not take the arguments the checker passes.
    ConstructorMismatch,
    /// The contract has no function the checker needs, or has no Wasm code of
    /// its own (a Stellar Asset Contract), or does not exist.
    NotAStandardVault,
    /// The RPC endpoint could not be reached.
    Network,
    /// The command did not finish in time: stopped by the per-command limit,
    /// or Stellar CLI's own RPC request timed out.
    Timeout,
    /// The RPC endpoint answered HTTP 429 (too many requests).
    RateLimited,
    /// Anything else, including an empty text.
    Unclassified,
}

impl ErrorClass {
    /// The machine-readable reason code for this class.
    #[allow(dead_code)]
    pub fn reason_code(self) -> &'static str {
        match self {
            ErrorClass::InsufficientTokenBalance => "insufficient_token_balance",
            ErrorClass::ConstructorMismatch => "constructor_mismatch",
            ErrorClass::NotAStandardVault => "not_a_standard_vault",
            ErrorClass::Network => "network_error",
            ErrorClass::Timeout => "rpc_timeout",
            ErrorClass::RateLimited => "rpc_rate_limited",
            ErrorClass::Unclassified => "unclassified_error",
        }
    }

    /// True for the classes that are about the RPC or the network, not about
    /// the vault or the test accounts.
    pub fn is_network(self) -> bool {
        matches!(self, ErrorClass::Network | ErrorClass::Timeout | ErrorClass::RateLimited)
    }
}

impl RpcError {
    /// The text `stellar` wrote about the failure, when there is any.
    #[allow(dead_code)]
    pub fn error_text(&self) -> Option<&str> {
        match self {
            RpcError::CommandFailed { stderr, .. } => Some(stderr),
            RpcError::UnexpectedStderr(stderr) => Some(stderr),
            RpcError::Spawn(_) | RpcError::InvalidJson { .. } | RpcError::Refused(_) | RpcError::Timeout { .. } => {
                None
            }
        }
    }

    /// Classifies this error. A process that could not be started, or output
    /// that was not JSON, says nothing about the vault and is `Unclassified`.
    /// A process stopped by the per-command limit is `Timeout`.
    #[allow(dead_code)]
    pub fn classify(&self, kind: CommandKind) -> ErrorClass {
        if self.is_timeout() {
            return ErrorClass::Timeout;
        }
        self.error_text()
            .map_or(ErrorClass::Unclassified, |text| classify_error_text(kind, text))
    }

    /// True when the command ran, failed and printed nothing about the cause.
    pub fn is_silent(&self) -> bool {
        matches!(first_look(self), FirstLook::Silent)
    }

    /// True when the process was stopped by the per-command limit.
    pub fn is_timeout(&self) -> bool {
        matches!(self, RpcError::Timeout { .. })
    }
}

/// Classifies the text `stellar` wrote for a failed command.
///
/// Every rule below was written from error text collected from the real
/// `stellar` 28.0.0 on testnet (the cases are kept as test fixtures in this
/// file), and says which case it comes from and how far it has been checked.
/// A bare contract error number is never enough on its own: a number means
/// different things in different contracts, so a rule that uses one also
/// requires text showing which call failed.
///
/// Important: the checker runs `stellar` with `--quiet`, and with `--quiet`
/// the CLI prints NOTHING for a simulation failure or an unreachable RPC (it
/// still prints argument-parsing errors). Texts from such runs are empty, so
/// they classify as `Unclassified` until the cause is captured some other way.
#[allow(dead_code)]
pub fn classify_error_text(kind: CommandKind, text: &str) -> ErrorClass {
    // Unreachable RPC. Seen with a refused connection (127.0.0.1:9) and with an
    // unresolvable host; both print the same line. Not checked: timeouts, TLS
    // failures and HTTP error statuses, which may read differently.
    if text.contains("client error (Connect)") {
        return ErrorClass::Network;
    }
    // Stellar CLI 28.0.0 against a local server that answered HTTP 429 to every
    // request: "❌ error: Request rejected `429`", the same line for `network
    // info`, `contract info hash` and `contract invoke --send=no` (captured on
    // 21 Dec 2026). Not checked against a real RPC provider's rate limit.
    if text.contains("Request rejected `429`") {
        return ErrorClass::RateLimited;
    }
    // Stellar CLI 28.0.0 against a local server that accepted the connection and
    // never answered: "❌ error: Request timeout" after about 60 s (`network
    // info`, captured on 21 Dec 2026).
    if text.contains("error: Request timeout") {
        return ErrorClass::Timeout;
    }

    match kind {
        // Seen deploying a clone of a vault whose constructor takes only
        // --name, --symbol and --asset, with --decimals_offset added. Both
        // markers are required, so an unknown flag anywhere else does not
        // match. Not checked: a constructor that wants an argument the
        // checker does not pass (a "required arguments" error).
        CommandKind::Deploy => {
            if text.contains("unexpected argument '--") && text.contains("Usage: __constructor") {
                return ErrorClass::ConstructorMismatch;
            }
        }
        CommandKind::Invoke => {
            // Seen invoking `query_asset` on a token contract, which has no
            // such function. Says only that the function is missing; whether
            // that makes the contract "not a standard vault" depends on which
            // function the caller needed.
            if text.contains("error: unrecognized subcommand '") {
                return ErrorClass::NotAStandardVault;
            }
            if text.contains("transaction simulation failed") && failed_transfer(text) {
                // stellar-tokens 0.7.2 (a custom token built from this
                // repository's `blind-asset`): the failed `transfer` carries
                // Error(Contract, #100), which that library defines as
                // InsufficientBalance (stellar-tokens-0.7.2,
                // src/fungible/mod.rs). Seen with a zero-balance account.
                // Another token library may use #100 for something else and
                // has not been tried.
                if text.contains("Error(Contract, #100)") {
                    return ErrorClass::InsufficientTokenBalance;
                }
                // The native asset's Stellar Asset Contract: the failed
                // `transfer` logs "resulting balance is not within the allowed
                // range" followed by three numbers whose second is the balance
                // the transfer would leave. A negative one means the account
                // holds less than the amount. Seen with a deposit of 10^18
                // stroops (the second number was balance - amount). A
                // non-negative one (an upper limit) is not claimed.
                if resulting_balance_is_negative(text) {
                    return ErrorClass::InsufficientTokenBalance;
                }
            }
        }
        // Seen with `contract info hash` on the native asset's contract
        // ("network built-in asset contract") and on an address with no
        // contract ("contract not found"). Other `info` failures not checked.
        CommandKind::Info => {
            if text.contains("does not have a downloadable code binary")
                || text.contains("error: contract not found:")
            {
                return ErrorClass::NotAStandardVault;
            }
        }
    }

    ErrorClass::Unclassified
}

/// True when the diagnostics show a cross-contract `transfer` call that failed.
fn failed_transfer(text: &str) -> bool {
    text.contains(r#"["contract call failed", transfer,"#)
}

/// Reads the numbers after "resulting balance is not within the allowed
/// range" and reports whether the second one (the balance the transfer would
/// leave) is negative.
fn resulting_balance_is_negative(text: &str) -> bool {
    const MARKER: &str = r#""resulting balance is not within the allowed range","#;
    let Some(start) = text.find(MARKER) else { return false };
    let rest = &text[start + MARKER.len()..];
    let list = rest.split(']').next().unwrap_or("");
    let numbers: Vec<i128> = list.split(',').filter_map(|n| n.trim().parse().ok()).collect();
    numbers.len() == 3 && numbers[1] < 0
}

/// What is known about a failed `stellar` command after [`diagnose_invoke`],
/// [`diagnose_info_hash`] or [`diagnose_deploy`].
#[derive(Debug, PartialEq, Eq)]
pub struct Diagnosis {
    pub class: ErrorClass,
    /// The error text the class was read from, when there was any.
    pub raw: Option<String>,
    pub retry: RetryNote,
}

/// Whether the command was run a second time to find out why it failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetryNote {
    /// The first failure already carried text, or the command is never repeated.
    NotRetried,
    /// Repeated without `--quiet`, and the repeat printed the cause.
    RetriedFoundText,
    /// Repeated without `--quiet`; the CLI still printed nothing about the cause.
    RetriedNoText,
    /// Repeated without `--quiet` and the repeat succeeded, so the failure
    /// could not be reproduced and the cause is unknown.
    RetriedSucceeded,
}

/// Whether a failure printed anything about its cause.
enum FirstLook<'a> {
    /// Text is there: classify it.
    Text(&'a str),
    /// The command failed and printed nothing (what `--quiet` does to
    /// simulation and connection failures): worth one repeat.
    Silent,
    /// No text and nothing to repeat (the process did not start, or its output
    /// was not JSON).
    Nothing,
    /// Stopped by the per-command limit. Never repeated: a transaction that
    /// timed out may already be on the network.
    TimedOut,
}

fn first_look(err: &RpcError) -> FirstLook<'_> {
    match err {
        RpcError::Timeout { .. } => FirstLook::TimedOut,
        RpcError::CommandFailed { stderr, .. } if stderr.trim().is_empty() => FirstLook::Silent,
        RpcError::CommandFailed { stderr, .. } => FirstLook::Text(stderr),
        RpcError::UnexpectedStderr(text) if !text.trim().is_empty() => FirstLook::Text(text),
        RpcError::UnexpectedStderr(_)
        | RpcError::Spawn(_)
        | RpcError::InvalidJson { .. }
        | RpcError::Refused(_) => {
            FirstLook::Nothing
        }
    }
}
/// Works out why `err` happened, repeating the command at most once.
///
/// Text already in `err` is classified as it is. Only when the command failed
/// and printed nothing is `repeat` awaited, once, and its failure text
/// classified. A repeat that succeeds, or that again prints nothing, gives
/// `Unclassified`: it is never read as success. A `Deploy` is never repeated
/// (`repeat` is not even called), so no second contract can be created.
async fn diagnose_with<F, Fut>(kind: CommandKind, err: &RpcError, repeat: F) -> Diagnosis
where
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = Result<String, RpcError>>,
{
    let unknown = |retry| Diagnosis { class: ErrorClass::Unclassified, raw: None, retry };
    match first_look(err) {
        FirstLook::Text(text) => Diagnosis {
            class: classify_error_text(kind, text),
            raw: Some(text.trim().to_string()),
            retry: RetryNote::NotRetried,
        },
        FirstLook::Nothing => unknown(RetryNote::NotRetried),
        FirstLook::TimedOut => Diagnosis { class: ErrorClass::Timeout, raw: None, retry: RetryNote::NotRetried },
        FirstLook::Silent if kind == CommandKind::Deploy => unknown(RetryNote::NotRetried),
        FirstLook::Silent => match repeat().await {
            Err(RpcError::CommandFailed { stderr, .. }) if !stderr.trim().is_empty() => Diagnosis {
                class: classify_error_text(kind, &stderr),
                raw: Some(stderr.trim().to_string()),
                retry: RetryNote::RetriedFoundText,
            },
            Err(RpcError::Timeout { .. }) => {
                Diagnosis { class: ErrorClass::Timeout, raw: None, retry: RetryNote::RetriedNoText }
            }
            Err(_) => unknown(RetryNote::RetriedNoText),
            Ok(_) => unknown(RetryNote::RetriedSucceeded),
        },
    }
}

/// [`diagnose_with`] for a failed `stellar contract invoke`. The repeat runs
/// the same call without `--quiet` and with `--send=no`, so it only simulates
/// and can never submit a transaction.
#[allow(dead_code)]
pub async fn diagnose_invoke(
    contract_id: &str,
    function_name: &str,
    args: &[String],
    source_account: &str,
    err: &RpcError,
) -> Diagnosis {
    diagnose_with(CommandKind::Invoke, err, || {
        run_stellar_owned(invoke_args(contract_id, function_name, args, source_account, false, true))
    })
    .await
}

/// [`diagnose_invoke`] for a failed [`simulate_contract`]: the repeat is the
/// same simulation on the same network, without `--quiet`.
pub async fn diagnose_simulation(
    contract_id: &str,
    function_name: &str,
    args: &[String],
    source: &str,
    network: &[String],
    err: &RpcError,
) -> Diagnosis {
    diagnose_with(CommandKind::Invoke, err, || {
        run_stellar_owned(invoke_args_on(network, contract_id, function_name, args, source, false, true))
    })
    .await
}

/// [`diagnose_with`] for a failed `stellar contract info hash`; the repeat
/// runs it without `--quiet`.
#[allow(dead_code)]
pub async fn diagnose_info_hash(contract_id: &str, err: &RpcError) -> Diagnosis {
    diagnose_info_hash_on(&crate::net::testnet_flags(), contract_id, err).await
}

/// [`diagnose_info_hash`] on the network that `network` names.
pub async fn diagnose_info_hash_on(network: &[String], contract_id: &str, err: &RpcError) -> Diagnosis {
    diagnose_with(CommandKind::Info, err, || run_stellar_owned(info_hash_args_on(network, contract_id, false))).await
}

/// Classifies a failed `stellar contract deploy` from the text it already has.
/// Nothing is run: a deploy is never repeated, and empty text is
/// `Unclassified`.
#[allow(dead_code)]
pub async fn diagnose_deploy(err: &RpcError) -> Diagnosis {
    // The closure is never called for a deploy; it only has to type-check.
    diagnose_with(CommandKind::Deploy, err, || async { Err(RpcError::UnexpectedStderr(String::new())) })
        .await
}

/// Like [`diagnose_info_hash`], for a read whose network is not Testnet: `args`
/// is the failed `contract info` command without `--quiet`, run once more.
pub async fn diagnose_info(err: &RpcError, args: Vec<String>) -> Diagnosis {
    diagnose_with(CommandKind::Info, err, || run_stellar_owned(args)).await
}

async fn run_stellar_owned(args: Vec<String>) -> Result<String, RpcError> {
    run_stellar(&args).await
}

#[cfg(test)]
mod tests {
    use super::*;

    // Raw text from the real `stellar` 28.0.0 on testnet, run without --quiet
    // (stderr, trimmed). Cases a, b, g and h were run with `--send=no`, so
    // nothing was submitted. Addresses are public.
    const A_TOKEN_BALANCE_ZERO: &str = r####"❌ error: transaction simulation failed: HostError: Error(Contract, #100)

Event log (newest first):
   0: [Diagnostic Event] contract:CD6DPWCY6LLSNQIGYGTFLJPXT46SEZZQWUKTSVD5B5TX4H7ZWXK22WTM, topics:[error, Error(Contract, #100)], data:"escalating error to VM trap from failed host function call: call"
   1: [Diagnostic Event] contract:CD6DPWCY6LLSNQIGYGTFLJPXT46SEZZQWUKTSVD5B5TX4H7ZWXK22WTM, topics:[error, Error(Contract, #100)], data:["contract call failed", transfer, [GAAYTSOWQNT6ZHGMQGYVWIRKPF5VMZ4LGYDGYE4YFJ3NAWJU23NL3F3L, CD6DPWCY6LLSNQIGYGTFLJPXT46SEZZQWUKTSVD5B5TX4H7ZWXK22WTM, 1000]]
   2: [Failed Diagnostic Event (not emitted)] contract:CBLFFTLYJB2YA3DEO4WR7LR33QAAUAVIH5DZQC7Y2GKZ2HW27F652CB7, topics:[log], data:["VM call trapped with HostError", transfer, Error(Contract, #100)]
   3: [Failed Diagnostic Event (not emitted)] contract:CBLFFTLYJB2YA3DEO4WR7LR33QAAUAVIH5DZQC7Y2GKZ2HW27F652CB7, topics:[error, Error(Contract, #100)], data:"escalating error to VM trap from failed host function call: fail_with_error"
   4: [Failed Diagnostic Event (not emitted)] contract:CBLFFTLYJB2YA3DEO4WR7LR33QAAUAVIH5DZQC7Y2GKZ2HW27F652CB7, topics:[error, Error(Contract, #100)], data:["failing with contract error", 100]
   5: [Diagnostic Event] contract:CD6DPWCY6LLSNQIGYGTFLJPXT46SEZZQWUKTSVD5B5TX4H7ZWXK22WTM, topics:[fn_call, CBLFFTLYJB2YA3DEO4WR7LR33QAAUAVIH5DZQC7Y2GKZ2HW27F652CB7, transfer], data:[GAAYTSOWQNT6ZHGMQGYVWIRKPF5VMZ4LGYDGYE4YFJ3NAWJU23NL3F3L, CD6DPWCY6LLSNQIGYGTFLJPXT46SEZZQWUKTSVD5B5TX4H7ZWXK22WTM, 1000]
   6: [Diagnostic Event] contract:CBLFFTLYJB2YA3DEO4WR7LR33QAAUAVIH5DZQC7Y2GKZ2HW27F652CB7, topics:[fn_return, balance], data:6004000
   7: [Diagnostic Event] contract:CD6DPWCY6LLSNQIGYGTFLJPXT46SEZZQWUKTSVD5B5TX4H7ZWXK22WTM, topics:[fn_call, CBLFFTLYJB2YA3DEO4WR7LR33QAAUAVIH5DZQC7Y2GKZ2HW27F652CB7, balance], data:CD6DPWCY6LLSNQIGYGTFLJPXT46SEZZQWUKTSVD5B5TX4H7ZWXK22WTM
   8: [Diagnostic Event] topics:[fn_call, CD6DPWCY6LLSNQIGYGTFLJPXT46SEZZQWUKTSVD5B5TX4H7ZWXK22WTM, deposit], data:[1000, GAAYTSOWQNT6ZHGMQGYVWIRKPF5VMZ4LGYDGYE4YFJ3NAWJU23NL3F3L, GAAYTSOWQNT6ZHGMQGYVWIRKPF5VMZ4LGYDGYE4YFJ3NAWJU23NL3F3L, GAAYTSOWQNT6ZHGMQGYVWIRKPF5VMZ4LGYDGYE4YFJ3NAWJU23NL3F3L]"####;

    const B_NATIVE_OVER_BALANCE: &str = r####"❌ error: transaction simulation failed: HostError: Error(Contract, #10)

Event log (newest first):
   0: [Diagnostic Event] contract:CAMDXP2QABDOUMU6F6WPQ5HVKVXCD4MOWPLBZF4KHIBXAD7NT3AGYTNF, topics:[error, Error(Contract, #10)], data:"escalating error to VM trap from failed host function call: call"
   1: [Diagnostic Event] contract:CAMDXP2QABDOUMU6F6WPQ5HVKVXCD4MOWPLBZF4KHIBXAD7NT3AGYTNF, topics:[error, Error(Contract, #10)], data:["contract call failed", transfer, [GCPIX7OU7CQERHI67K6LITRGNA5BVFYYUWABSG4RG3CGSLTJMIJG2554, CAMDXP2QABDOUMU6F6WPQ5HVKVXCD4MOWPLBZF4KHIBXAD7NT3AGYTNF, 1000000000000000000]]
   2: [Failed Diagnostic Event (not emitted)] contract:CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC, topics:[error, Error(Contract, #10)], data:["resulting balance is not within the allowed range", 10000000, -999999902309115978, 9223372036854775807]
   3: [Diagnostic Event] contract:CAMDXP2QABDOUMU6F6WPQ5HVKVXCD4MOWPLBZF4KHIBXAD7NT3AGYTNF, topics:[fn_call, CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC, transfer], data:[GCPIX7OU7CQERHI67K6LITRGNA5BVFYYUWABSG4RG3CGSLTJMIJG2554, CAMDXP2QABDOUMU6F6WPQ5HVKVXCD4MOWPLBZF4KHIBXAD7NT3AGYTNF, 1000000000000000000]
   4: [Diagnostic Event] contract:CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC, topics:[fn_return, balance], data:342501000
   5: [Diagnostic Event] contract:CAMDXP2QABDOUMU6F6WPQ5HVKVXCD4MOWPLBZF4KHIBXAD7NT3AGYTNF, topics:[fn_call, CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC, balance], data:CAMDXP2QABDOUMU6F6WPQ5HVKVXCD4MOWPLBZF4KHIBXAD7NT3AGYTNF
   6: [Diagnostic Event] topics:[fn_call, CAMDXP2QABDOUMU6F6WPQ5HVKVXCD4MOWPLBZF4KHIBXAD7NT3AGYTNF, deposit], data:[1000000000000000000, GCPIX7OU7CQERHI67K6LITRGNA5BVFYYUWABSG4RG3CGSLTJMIJG2554, GCPIX7OU7CQERHI67K6LITRGNA5BVFYYUWABSG4RG3CGSLTJMIJG2554, GCPIX7OU7CQERHI67K6LITRGNA5BVFYYUWABSG4RG3CGSLTJMIJG2554]"####;

    const C_UNKNOWN_CONSTRUCTOR_ARG: &str = r####"ℹ️  Deploying contract using wasm hash 67e44a6286e46ab0b0438e3e32fba05fdd5a618412b53086cfa587beb273a0ac
error: unexpected argument '--decimals_offset' found

Usage: __constructor --name <String> --symbol <String> --asset <Address>

For more information, try '--help'."####;

    const D_NO_SUCH_FUNCTION: &str = r####"error: unrecognized subcommand 'query_asset'

Usage: C:\Program Files (x86)\Stellar CLI\stellar.exe contract invoke --id CBLFFTLYJB2YA3DEO4WR7LR33QAAUAVIH5DZQC7Y2GKZ2HW27F652CB7 --source-account carol --network testnet -- [COMMAND]

For more information, try '--help'."####;

    const E_RPC_REFUSED: &str = r####"❌ error: client error (Connect)"####;

    const F_RPC_UNRESOLVABLE: &str = r####"❌ error: client error (Connect)"####;

    const G_I128_MAX_VAULT_OVERFLOW: &str = r####"❌ error: transaction simulation failed: HostError: Error(Contract, #1500)

Event log (newest first):
   0: [Diagnostic Event] contract:CD6DPWCY6LLSNQIGYGTFLJPXT46SEZZQWUKTSVD5B5TX4H7ZWXK22WTM, topics:[error, Error(Contract, #1500)], data:"escalating error to VM trap from failed host function call: fail_with_error"
   1: [Diagnostic Event] contract:CD6DPWCY6LLSNQIGYGTFLJPXT46SEZZQWUKTSVD5B5TX4H7ZWXK22WTM, topics:[error, Error(Contract, #1500)], data:["failing with contract error", 1500]
   2: [Diagnostic Event] contract:CBLFFTLYJB2YA3DEO4WR7LR33QAAUAVIH5DZQC7Y2GKZ2HW27F652CB7, topics:[fn_return, balance], data:6004000
   3: [Diagnostic Event] contract:CD6DPWCY6LLSNQIGYGTFLJPXT46SEZZQWUKTSVD5B5TX4H7ZWXK22WTM, topics:[fn_call, CBLFFTLYJB2YA3DEO4WR7LR33QAAUAVIH5DZQC7Y2GKZ2HW27F652CB7, balance], data:CD6DPWCY6LLSNQIGYGTFLJPXT46SEZZQWUKTSVD5B5TX4H7ZWXK22WTM
   4: [Diagnostic Event] topics:[fn_call, CD6DPWCY6LLSNQIGYGTFLJPXT46SEZZQWUKTSVD5B5TX4H7ZWXK22WTM, deposit], data:[170141183460469231731687303715884105727, GAAYTSOWQNT6ZHGMQGYVWIRKPF5VMZ4LGYDGYE4YFJ3NAWJU23NL3F3L, GAAYTSOWQNT6ZHGMQGYVWIRKPF5VMZ4LGYDGYE4YFJ3NAWJU23NL3F3L, GAAYTSOWQNT6ZHGMQGYVWIRKPF5VMZ4LGYDGYE4YFJ3NAWJU23NL3F3L]"####;

    const H_I128_MAX_NATIVE_INT64: &str = r####"❌ error: transaction simulation failed: HostError: Error(Contract, #12)

Event log (newest first):
   0: [Diagnostic Event] contract:CAMDXP2QABDOUMU6F6WPQ5HVKVXCD4MOWPLBZF4KHIBXAD7NT3AGYTNF, topics:[error, Error(Contract, #12)], data:"escalating error to VM trap from failed host function call: call"
   1: [Diagnostic Event] contract:CAMDXP2QABDOUMU6F6WPQ5HVKVXCD4MOWPLBZF4KHIBXAD7NT3AGYTNF, topics:[error, Error(Contract, #12)], data:["contract call failed", transfer, [GCPIX7OU7CQERHI67K6LITRGNA5BVFYYUWABSG4RG3CGSLTJMIJG2554, CAMDXP2QABDOUMU6F6WPQ5HVKVXCD4MOWPLBZF4KHIBXAD7NT3AGYTNF, 170141183460469231731687303715884105727]]
   2: [Failed Diagnostic Event (not emitted)] contract:CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC, topics:[error, Error(Contract, #12)], data:"spent amount is too large for an i64"
   3: [Diagnostic Event] contract:CAMDXP2QABDOUMU6F6WPQ5HVKVXCD4MOWPLBZF4KHIBXAD7NT3AGYTNF, topics:[fn_call, CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC, transfer], data:[GCPIX7OU7CQERHI67K6LITRGNA5BVFYYUWABSG4RG3CGSLTJMIJG2554, CAMDXP2QABDOUMU6F6WPQ5HVKVXCD4MOWPLBZF4KHIBXAD7NT3AGYTNF, 170141183460469231731687303715884105727]
   4: [Diagnostic Event] contract:CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC, topics:[fn_return, balance], data:342501000
   5: [Diagnostic Event] contract:CAMDXP2QABDOUMU6F6WPQ5HVKVXCD4MOWPLBZF4KHIBXAD7NT3AGYTNF, topics:[fn_call, CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC, balance], data:CAMDXP2QABDOUMU6F6WPQ5HVKVXCD4MOWPLBZF4KHIBXAD7NT3AGYTNF
   6: [Diagnostic Event] topics:[fn_call, CAMDXP2QABDOUMU6F6WPQ5HVKVXCD4MOWPLBZF4KHIBXAD7NT3AGYTNF, deposit], data:[170141183460469231731687303715884105727, GCPIX7OU7CQERHI67K6LITRGNA5BVFYYUWABSG4RG3CGSLTJMIJG2554, GCPIX7OU7CQERHI67K6LITRGNA5BVFYYUWABSG4RG3CGSLTJMIJG2554, GCPIX7OU7CQERHI67K6LITRGNA5BVFYYUWABSG4RG3CGSLTJMIJG2554]"####;

    const I_INFO_HASH_OF_BUILT_IN_ASSET: &str = r####"❌ error: cannot fetch wasm for contract because the contract is a network built-in asset contract that does not have a downloadable code binary"####;

    const J_INFO_HASH_OF_MISSING_CONTRACT: &str = r####"❌ error: contract not found: CAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"####;

    const EMPTY_STDERR_PLACEHOLDER: &str = "<no stderr output>";

    #[test]
    fn the_upload_fee_is_read_from_a_simulation_answer() {
        let fee = |text: &str| upload_fee_in(&serde_json::from_str(text).unwrap());
        assert_eq!(fee(r#"{"result":{"minResourceFee":"87218243516","transactionData":"x"}}"#), Some(8721.8243516));
        assert_eq!(fee(r#"{"result":{"error":"HostError","minResourceFee":"1"}}"#), None);
        assert_eq!(fee(r#"{"error":{"code":-32602}}"#), None);
        assert_eq!(fee(r#"{"result":{}}"#), None);
    }

    #[test]
    fn zero_balance_on_a_custom_token_is_insufficient_balance() {
        assert_eq!(
            classify_error_text(CommandKind::Invoke, A_TOKEN_BALANCE_ZERO),
            ErrorClass::InsufficientTokenBalance
        );
    }

    #[test]
    fn deposit_over_the_native_balance_is_insufficient_balance() {
        assert_eq!(
            classify_error_text(CommandKind::Invoke, B_NATIVE_OVER_BALANCE),
            ErrorClass::InsufficientTokenBalance
        );
    }

    #[test]
    fn unknown_constructor_argument_is_a_constructor_mismatch() {
        assert_eq!(
            classify_error_text(CommandKind::Deploy, C_UNKNOWN_CONSTRUCTOR_ARG),
            ErrorClass::ConstructorMismatch
        );
    }

    #[test]
    fn missing_function_is_not_a_standard_vault() {
        assert_eq!(
            classify_error_text(CommandKind::Invoke, D_NO_SUCH_FUNCTION),
            ErrorClass::NotAStandardVault
        );
    }

    #[test]
    fn unreachable_rpc_is_a_network_error() {
        for text in [E_RPC_REFUSED, F_RPC_UNRESOLVABLE] {
            for kind in [CommandKind::Invoke, CommandKind::Deploy, CommandKind::Info] {
                assert_eq!(classify_error_text(kind, text), ErrorClass::Network);
            }
        }
    }

    #[test]
    fn built_in_asset_and_missing_contract_are_not_a_standard_vault() {
        assert_eq!(
            classify_error_text(CommandKind::Info, I_INFO_HASH_OF_BUILT_IN_ASSET),
            ErrorClass::NotAStandardVault
        );
        assert_eq!(
            classify_error_text(CommandKind::Info, J_INFO_HASH_OF_MISSING_CONTRACT),
            ErrorClass::NotAStandardVault
        );
    }

    #[test]
    fn overflow_and_asset_limit_errors_are_not_taken_for_a_balance_problem() {
        // Error(Contract, #1500) is the math library's Overflow, and the
        // native asset's "spent amount is too large for an i64" is a limit on
        // the amount. Neither is a balance problem, and #1500 has no failed
        // transfer around it.
        assert_eq!(
            classify_error_text(CommandKind::Invoke, G_I128_MAX_VAULT_OVERFLOW),
            ErrorClass::Unclassified
        );
        assert_eq!(
            classify_error_text(CommandKind::Invoke, H_I128_MAX_NATIVE_INT64),
            ErrorClass::Unclassified
        );
    }

    #[test]
    fn empty_random_and_placeholder_text_is_unclassified() {
        for text in ["", "   ", EMPTY_STDERR_PLACEHOLDER, "something unrelated went wrong", "error"] {
            for kind in [CommandKind::Invoke, CommandKind::Deploy, CommandKind::Info] {
                assert_eq!(classify_error_text(kind, text), ErrorClass::Unclassified, "{text:?}");
            }
        }
    }

    #[test]
    fn a_bare_contract_error_number_is_not_enough() {
        // #100 and "simulation failed" without a failed transfer around it. The text
        // alone stays Unclassified on purpose; `checks::confirm_short_balance` settles
        // it with a read of the account's balance (see docs/sow2/design-custom-token.md).
        let text = "error: transaction simulation failed: HostError: Error(Contract, #100)";
        assert_eq!(classify_error_text(CommandKind::Invoke, text), ErrorClass::Unclassified);
        // A failed transfer whose error number is not one the rules know.
        let text = r#"error: transaction simulation failed: HostError: Error(Contract, #7)
 0: [Diagnostic Event] data:["contract call failed", transfer, [A, B, 1]]"#;
        assert_eq!(classify_error_text(CommandKind::Invoke, text), ErrorClass::Unclassified);
    }

    #[test]
    fn a_native_range_message_with_a_non_negative_balance_is_not_claimed() {
        let text = r#"error: transaction simulation failed: HostError: Error(Contract, #10)
 0: [Diagnostic Event] data:["contract call failed", transfer, [A, B, 1]]
 1: data:["resulting balance is not within the allowed range", 10000000, 9223372036854775808, 9223372036854775807]"#;
        assert_eq!(classify_error_text(CommandKind::Invoke, text), ErrorClass::Unclassified);
    }

    #[test]
    fn the_command_kind_matters() {
        // The unknown-argument text means a constructor mismatch only for deploy.
        assert_eq!(
            classify_error_text(CommandKind::Invoke, C_UNKNOWN_CONSTRUCTOR_ARG),
            ErrorClass::Unclassified
        );
        assert_eq!(
            classify_error_text(CommandKind::Deploy, A_TOKEN_BALANCE_ZERO),
            ErrorClass::Unclassified
        );
    }

    #[test]
    fn rpc_error_classification_uses_its_text() {
        let failed = RpcError::CommandFailed {
            exit_code: Some(1),
            stderr: E_RPC_REFUSED.to_string(),
        };
        assert_eq!(failed.classify(CommandKind::Invoke), ErrorClass::Network);

        let quiet = RpcError::CommandFailed { exit_code: Some(1), stderr: String::new() };
        assert_eq!(quiet.classify(CommandKind::Invoke), ErrorClass::Unclassified);

        let spawn = RpcError::Spawn(std::io::Error::other("no such file"));
        assert_eq!(spawn.classify(CommandKind::Invoke), ErrorClass::Unclassified);
    }

    // Stellar CLI 28.0.0 against local servers (no real network), without
    // --quiet; with --quiet it printed nothing in both cases.
    const K_RPC_429: &str = "❌ error: Request rejected `429`";
    const L_RPC_NO_ANSWER: &str = "❌ error: Request timeout";
    const M_RPC_503: &str = "❌ error: Request rejected `503`";

    #[test]
    fn http_429_is_rate_limited_and_no_answer_is_a_timeout() {
        for kind in [CommandKind::Invoke, CommandKind::Deploy, CommandKind::Info] {
            assert_eq!(classify_error_text(kind, K_RPC_429), ErrorClass::RateLimited);
            assert_eq!(classify_error_text(kind, L_RPC_NO_ANSWER), ErrorClass::Timeout);
            // Another HTTP status is not claimed.
            assert_eq!(classify_error_text(kind, M_RPC_503), ErrorClass::Unclassified);
        }
        assert!(ErrorClass::RateLimited.is_network() && ErrorClass::Timeout.is_network());
        assert!(ErrorClass::Network.is_network());
        assert!(!ErrorClass::Unclassified.is_network() && !ErrorClass::InsufficientTokenBalance.is_network());
    }

    #[test]
    fn a_stopped_process_classifies_as_a_timeout() {
        let err = RpcError::Timeout { secs: 60 };
        assert!(err.is_timeout());
        assert_eq!(err.error_text(), None);
        for kind in [CommandKind::Invoke, CommandKind::Deploy, CommandKind::Info] {
            assert_eq!(err.classify(kind), ErrorClass::Timeout);
        }
        assert!(err.to_string().contains("60 s") && err.to_string().contains("not run again"));
    }

    #[test]
    fn the_command_limit_is_read_from_its_variable() {
        assert_eq!(parse_command_timeout(None), DEFAULT_COMMAND_TIMEOUT_SECS);
        assert_eq!(DEFAULT_COMMAND_TIMEOUT_SECS, 60);
        assert_eq!(parse_command_timeout(Some("5")), 5);
        assert_eq!(parse_command_timeout(Some(" 120 ")), 120);
        for bad in ["", "0", "-3", "1.5", "soon"] {
            assert_eq!(parse_command_timeout(Some(bad)), DEFAULT_COMMAND_TIMEOUT_SECS, "{bad:?}");
        }
    }

    #[tokio::test]
    async fn a_command_past_its_limit_is_stopped_as_a_timeout() {
        let never = std::future::pending::<std::io::Result<std::process::Output>>();
        let started = std::time::Instant::now();
        let result = tokio::time::timeout(std::time::Duration::from_secs(5), output_within(never, 1)).await;
        let Ok(Err(RpcError::Timeout { secs: 1 })) = result else {
            panic!("expected a timeout after 1 s, got {result:?}")
        };
        assert!(started.elapsed() < std::time::Duration::from_secs(4));
    }

    #[tokio::test]
    async fn a_command_within_its_limit_is_unchanged() {
        let done = async { Ok(std::process::Output { status: Default::default(), stdout: b"7".to_vec(), stderr: vec![] }) };
        let output = output_within(done, 1).await.expect("finished in time");
        assert_eq!(output.stdout, b"7");
    }

    #[tokio::test]
    async fn a_timed_out_command_is_never_repeated() {
        let repeats = AtomicUsize::new(0);
        for kind in [CommandKind::Invoke, CommandKind::Deploy, CommandKind::Info] {
            let diag = diagnose_with(kind, &RpcError::Timeout { secs: 60 }, || {
                repeats.fetch_add(1, Ordering::SeqCst);
                async { Ok(String::new()) }
            })
            .await;
            assert_eq!(diag.class, ErrorClass::Timeout);
            assert_eq!(diag.retry, RetryNote::NotRetried);
            assert_eq!(diag.raw, None);
        }
        assert_eq!(repeats.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn a_simulation_repeat_that_times_out_is_a_timeout() {
        let diag = diagnose_with(CommandKind::Invoke, &silent_failure(), || async {
            Err(RpcError::Timeout { secs: 60 })
        })
        .await;
        assert_eq!((diag.class, diag.retry), (ErrorClass::Timeout, RetryNote::RetriedNoText));
        // A silent failure whose simulation repeat prints the 429 line.
        let diag = diagnose_with(CommandKind::Invoke, &silent_failure(), || async {
            Err(RpcError::CommandFailed { exit_code: Some(1), stderr: K_RPC_429.to_string() })
        })
        .await;
        assert_eq!((diag.class, diag.retry), (ErrorClass::RateLimited, RetryNote::RetriedFoundText));
    }

    #[test]
    fn reason_codes() {
        assert_eq!(ErrorClass::Timeout.reason_code(), "rpc_timeout");
        assert_eq!(ErrorClass::RateLimited.reason_code(), "rpc_rate_limited");
        assert_eq!(ErrorClass::InsufficientTokenBalance.reason_code(), "insufficient_token_balance");
        assert_eq!(ErrorClass::ConstructorMismatch.reason_code(), "constructor_mismatch");
        assert_eq!(ErrorClass::NotAStandardVault.reason_code(), "not_a_standard_vault");
        assert_eq!(ErrorClass::Network.reason_code(), "network_error");
        assert_eq!(ErrorClass::Unclassified.reason_code(), "unclassified_error");
    }

    // ---- argument lists ---------------------------------------------------

    #[test]
    fn the_normal_invoke_arguments_are_exactly_what_they_were() {
        let args = vec!["--assets".to_string(), "5".to_string()];
        assert_eq!(
            invoke_args("CID", "deposit", &args, "alice", true, false),
            vec![
                "contract", "invoke", "--id", "CID", "--source-account", "alice", "--network",
                "testnet", "--quiet", "--", "deposit", "--assets", "5",
            ]
        );
        assert_eq!(
            info_hash_args("CID", true),
            vec![
                "contract", "info", "hash", "--contract-id", "CID", "--network", "testnet",
                "--quiet",
            ]
        );
    }

    #[test]
    fn the_diagnostic_invoke_drops_quiet_and_only_simulates() {
        let args = vec!["--assets".to_string(), "5".to_string()];
        let full = invoke_args("CID", "deposit", &args, "alice", false, true);
        assert!(!full.contains(&"--quiet".to_string()));
        let send = full.iter().position(|a| a == "--send=no").expect("--send=no is present");
        let separator = full.iter().position(|a| a == "--").unwrap();
        assert!(send < separator, "--send=no must come before the `--` separator");
        assert_eq!(info_hash_args("CID", false).last().unwrap(), "testnet");
    }

    #[test]
    fn a_simulation_always_carries_send_no_and_the_given_network() {
        let args = vec!["--assets".to_string(), "5".to_string()];
        let source = "GADM7IRJPB5WVSD5CGLEMMWHWUP7TPCX63F75FWXOYU3UWVYHA4LNNF6";
        let testnet = invoke_args_on(&crate::net::testnet_flags(), "CID", "deposit", &args, source, true, true);
        assert_eq!(
            testnet,
            vec![
                "contract", "invoke", "--id", "CID", "--source-account", source, "--network",
                "testnet", "--quiet", "--send=no", "--", "deposit", "--assets", "5",
            ]
        );
        let mainnet = invoke_args_on(&crate::net::mainnet_flags("https://rpc.example.org"), "CID", "deposit", &args, source, true, true);
        assert_eq!(crate::net::mainnet_policy(&mainnet), Ok(()));
        assert!(!mainnet.contains(&"testnet".to_string()));
    }

    #[tokio::test]
    async fn simulate_contract_sends_only_a_simulation() {
        testing::install(|_| Ok("\"42\"".to_string()));
        let source = "GADM7IRJPB5WVSD5CGLEMMWHWUP7TPCX63F75FWXOYU3UWVYHA4LNNF6";
        let value = simulate_contract("CID", "total_assets", &[], source, &crate::net::mainnet_flags("https://rpc.example.org")).await;
        assert_eq!(value.unwrap(), Value::String("42".to_string()));
        let calls = testing::take_calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].iter().filter(|a| *a == "--send=no").count(), 1);
    }

    // ---- diagnosis ----------------------------------------------------------

    use std::sync::atomic::{AtomicUsize, Ordering};

    fn silent_failure() -> RpcError {
        RpcError::CommandFailed { exit_code: Some(1), stderr: String::new() }
    }

    #[tokio::test]
    async fn text_that_is_already_there_is_classified_without_a_repeat() {
        let repeats = AtomicUsize::new(0);
        let err = RpcError::CommandFailed { exit_code: Some(2), stderr: D_NO_SUCH_FUNCTION.to_string() };
        let diag = diagnose_with(CommandKind::Invoke, &err, || {
            repeats.fetch_add(1, Ordering::SeqCst);
            async { Ok(String::new()) }
        })
        .await;
        assert_eq!(diag.class, ErrorClass::NotAStandardVault);
        assert_eq!(diag.retry, RetryNote::NotRetried);
        assert_eq!(repeats.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn a_silent_failure_is_repeated_once_and_the_new_text_classified() {
        let repeats = AtomicUsize::new(0);
        let diag = diagnose_with(CommandKind::Invoke, &silent_failure(), || {
            repeats.fetch_add(1, Ordering::SeqCst);
            async {
                Err(RpcError::CommandFailed {
                    exit_code: Some(1),
                    stderr: A_TOKEN_BALANCE_ZERO.to_string(),
                })
            }
        })
        .await;
        assert_eq!(diag.class, ErrorClass::InsufficientTokenBalance);
        assert_eq!(diag.retry, RetryNote::RetriedFoundText);
        assert_eq!(diag.raw.as_deref(), Some(A_TOKEN_BALANCE_ZERO));
        assert_eq!(repeats.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn a_repeat_that_succeeds_is_unclassified_not_success() {
        let diag = diagnose_with(CommandKind::Invoke, &silent_failure(), || async {
            Ok("\"42\"".to_string())
        })
        .await;
        assert_eq!(diag.class, ErrorClass::Unclassified);
        assert_eq!(diag.retry, RetryNote::RetriedSucceeded);
        assert_eq!(diag.raw, None);
    }

    #[tokio::test]
    async fn a_repeat_that_prints_nothing_is_unclassified() {
        let diag = diagnose_with(CommandKind::Info, &silent_failure(), || async {
            Err(RpcError::CommandFailed { exit_code: Some(1), stderr: String::new() })
        })
        .await;
        assert_eq!(diag.class, ErrorClass::Unclassified);
        assert_eq!(diag.retry, RetryNote::RetriedNoText);
    }

    #[tokio::test]
    async fn a_deploy_is_never_repeated() {
        let repeats = AtomicUsize::new(0);
        // Empty text: Unclassified, and the repeat is not awaited.
        let diag = diagnose_with(CommandKind::Deploy, &silent_failure(), || {
            repeats.fetch_add(1, Ordering::SeqCst);
            async { Ok(String::new()) }
        })
        .await;
        assert_eq!(diag.class, ErrorClass::Unclassified);
        assert_eq!(diag.retry, RetryNote::NotRetried);
        // Text present: classified from it.
        let err = RpcError::CommandFailed {
            exit_code: Some(2),
            stderr: C_UNKNOWN_CONSTRUCTOR_ARG.to_string(),
        };
        let diag = diagnose_with(CommandKind::Deploy, &err, || {
            repeats.fetch_add(1, Ordering::SeqCst);
            async { Ok(String::new()) }
        })
        .await;
        assert_eq!(diag.class, ErrorClass::ConstructorMismatch);
        assert_eq!(repeats.load(Ordering::SeqCst), 0);
        // The public entry point takes no way to run anything at all.
        assert_eq!(diagnose_deploy(&silent_failure()).await.class, ErrorClass::Unclassified);
    }

    #[tokio::test]
    async fn a_process_that_did_not_start_is_not_repeated() {
        let repeats = AtomicUsize::new(0);
        let err = RpcError::Spawn(std::io::Error::other("no such file"));
        let diag = diagnose_with(CommandKind::Invoke, &err, || {
            repeats.fetch_add(1, Ordering::SeqCst);
            async { Ok(String::new()) }
        })
        .await;
        assert_eq!(diag.class, ErrorClass::Unclassified);
        assert_eq!(repeats.load(Ordering::SeqCst), 0);
    }
}
