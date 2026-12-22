use serde_json::Value;

use crate::interface::{Constructor, TokenArgNames, TokenArgs};
use crate::rpc::{
    deploy_contract, diagnose_deploy, diagnose_info_hash_on, diagnose_invoke, diagnose_simulation,
    fetch_current_ledger_sequence, fetch_wasm_hash, fetch_wasm_hash_on, invoke_contract, simulate_contract, Diagnosis,
    ErrorClass, RetryNote, RpcError,
};

/// Who makes a call to a contract, and how.
#[derive(Clone, Copy)]
pub enum Caller<'a> {
    /// A Testnet identity; the call goes out as it always has
    /// ([`invoke_contract`]), and a write is sent as a transaction.
    Send(&'a str),
    /// A simulation with `--send=no` ([`simulate_contract`]) on `network`, from
    /// `source` (a `G…` public key, or a Testnet identity name). Nothing is
    /// signed or sent.
    Simulate { source: &'a str, network: &'a [String] },
}

impl Caller<'_> {
    /// The account the call is made as: the identity name or the public key.
    fn address(&self) -> &str {
        match self {
            Caller::Send(account) => account,
            Caller::Simulate { source, .. } => source,
        }
    }
}

/// One call, sent or simulated as `caller` says.
async fn call_raw(caller: &Caller<'_>, contract_id: &str, function_name: &str, args: &[String]) -> Result<Value, RpcError> {
    match caller {
        Caller::Send(account) => invoke_contract(contract_id, function_name, args, account).await,
        Caller::Simulate { source, network } => {
            simulate_contract(contract_id, function_name, args, source, network).await
        }
    }
}

/// The functions the checks call only to read: SEP-56 and token getters. A call
/// that can move funds or change an allowance is never on this list.
const READ_FUNCTIONS: [&str; 16] = [
    "total_assets", "total_supply", "convert_to_shares", "convert_to_assets",
    "preview_deposit", "preview_mint", "preview_withdraw", "preview_redeem",
    "max_deposit", "max_mint", "max_withdraw", "max_redeem",
    "query_asset", "decimals", "balance", "allowance",
];

/// Pause before a single failed read is tried a second time.
const CALL_RETRY_PAUSE: std::time::Duration = std::time::Duration::from_millis(if cfg!(test) { 1 } else { 1000 });

/// [`call_raw`], but a read ([`READ_FUNCTIONS`]) that failed without any error
/// text is tried once more after a short pause; the second result stands.
///
/// The second try is always a simulation with `--send=no`, also for
/// `Caller::Send`. So it cannot send anything, even for a vault whose function
/// writes although its name says it reads. Every other call, a failure with
/// text, and a command stopped by the time limit come back as they are.
async fn call_read_twice(
    caller: &Caller<'_>,
    contract_id: &str,
    function_name: &str,
    args: &[String],
) -> Result<Value, RpcError> {
    match call_raw(caller, contract_id, function_name, args).await {
        Err(e) if READ_FUNCTIONS.contains(&function_name) && e.is_silent() => {
            tokio::time::sleep(CALL_RETRY_PAUSE).await;
            let testnet = crate::net::testnet_flags();
            let (source, network) = match caller {
                Caller::Send(account) => (*account, testnet.as_slice()),
                Caller::Simulate { source, network } => (*source, *network),
            };
            simulate_contract(contract_id, function_name, args, source, network).await
        }
        result => result,
    }
}

/// The diagnosis of a failed [`call_raw`]; a simulation is repeated as a
/// simulation on the same network.
async fn diagnose_call(
    caller: &Caller<'_>,
    contract_id: &str,
    function_name: &str,
    args: &[String],
    err: &RpcError,
) -> Diagnosis {
    match caller {
        Caller::Send(account) => diagnose_invoke(contract_id, function_name, args, account, err).await,
        Caller::Simulate { source, network } => {
            diagnose_simulation(contract_id, function_name, args, source, network, err).await
        }
    }
}

/// How a single check ended.
///
/// `Pass` and `Fail` are verdicts about the vault. `Inconclusive` means the
/// check could not reach a verdict (a prerequisite was not met), and
/// `NotApplicable` means the check does not fit this vault's design. No check
/// produces the last two yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckStatus {
    Pass,
    Fail,
    #[allow(dead_code)]
    Inconclusive,
    #[allow(dead_code)]
    NotApplicable,
}

impl CheckStatus {
    /// The string used in `--output json` and in the text output's prefix.
    pub fn as_report_str(self) -> &'static str {
        match self {
            CheckStatus::Pass => "PASS",
            CheckStatus::Fail => "FAIL",
            CheckStatus::Inconclusive => "INCONCLUSIVE",
            CheckStatus::NotApplicable => "NOT_APPLICABLE",
        }
    }

    /// The string used in the `--status-file` snapshots.
    pub fn as_status_file_str(self) -> &'static str {
        match self {
            CheckStatus::Pass => "pass",
            CheckStatus::Fail => "fail",
            CheckStatus::Inconclusive => "inconclusive",
            CheckStatus::NotApplicable => "not_applicable",
        }
    }
}

/// Outcome of a single conformance check.
pub struct CheckResult {
    pub name: String,
    pub status: CheckStatus,
    /// Machine-readable cause for an `Inconclusive` or `NotApplicable` result.
    /// `None` for `Pass` and `Fail`, and for every result produced today.
    pub reason_code: Option<&'static str>,
    pub detail: String,
    /// The `stellar` error text behind this result, when the tool captured
    /// one. `detail` is unchanged and may still quote it; this is the same text
    /// on its own, for a consumer that wants it apart.
    pub raw_error: Option<String>,
    /// For a FAIL only: set to `interface_missing` when the FAIL came from a
    /// SEP-56 function the vault does not declare (`Stop::CommandFail`).
    /// Read by `labels::reason_for`; never changes the status or the detail.
    pub fail_reason: Option<&'static str>,
}

impl CheckResult {
    /// A `Pass` result. The check bodies build every result through this and
    /// [`CheckResult::fail`], so adding a field never means touching each one.
    pub fn pass(name: String, detail: String) -> Self {
        CheckResult { name, status: CheckStatus::Pass, reason_code: None, detail, raw_error: None, fail_reason: None }
    }

    /// A `Fail` result.
    pub fn fail(name: String, detail: String) -> Self {
        CheckResult { name, status: CheckStatus::Fail, reason_code: None, detail, raw_error: None, fail_reason: None }
    }

    /// The same result with `raw_error` set.
    fn with_raw(mut self, raw: Option<String>) -> Self {
        self.raw_error = raw;
        self
    }
}

impl CheckResult {
    /// An `Inconclusive` result: the check could not reach a verdict about the
    /// vault. `reason_code` says why, in a form a program can read.
    #[allow(dead_code)]
    pub fn inconclusive(name: String, reason_code: &'static str, detail: String) -> Self {
        CheckResult { name, status: CheckStatus::Inconclusive, reason_code: Some(reason_code), detail, raw_error: None, fail_reason: None }
    }

    /// A `NotApplicable` result: the check does not fit this vault's design.
    #[allow(dead_code)]
    pub fn not_applicable(name: String, reason_code: &'static str, detail: String) -> Self {
        CheckResult { name, status: CheckStatus::NotApplicable, reason_code: Some(reason_code), detail, raw_error: None, fail_reason: None }
    }
}

/// Why a step of a check stopped it. `Fail` keeps the check's existing FAIL
/// text; `CommandFail` is a FAIL caused by a failed `stellar` command, with the
/// same text as before plus the raw error on its own; the other two carry the
/// new status, its reason code and its detail.
#[allow(dead_code)]
#[derive(Clone)]
pub enum Stop {
    Fail(String),
    CommandFail { message: String, raw: Option<String> },
    Inconclusive { reason: &'static str, detail: String, raw: Option<String> },
    NotApplicable { reason: &'static str, detail: String, raw: Option<String> },
}

impl std::fmt::Display for Stop {
    /// The message of a `Fail`, or the detail of the other two.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Stop::Fail(text) | Stop::CommandFail { message: text, .. } => f.write_str(text),
            Stop::Inconclusive { detail, .. } | Stop::NotApplicable { detail, .. } => f.write_str(detail),
        }
    }
}

impl Stop {
    /// Turns this into the check's result. `wrap` builds the existing FAIL text
    /// around the message of a `Fail`, and is not used for the other two.
    #[allow(dead_code)]
    pub(crate) fn finish(self, name: String, wrap: impl FnOnce(&str) -> String) -> CheckResult {
        match self {
            Stop::Fail(message) => CheckResult::fail(name, wrap(&message)),
            Stop::CommandFail { message, raw } => {
                let mut result = CheckResult::fail(name, wrap(&message)).with_raw(raw);
                result.fail_reason = Some(crate::labels::INTERFACE_MISSING);
                result
            }
            Stop::Inconclusive { reason, detail, raw } => {
                CheckResult::inconclusive(name, reason, detail).with_raw(raw)
            }
            Stop::NotApplicable { reason, detail, raw } => {
                CheckResult::not_applicable(name, reason, detail).with_raw(raw)
            }
        }
    }

    /// Rewrites the message of a `Fail`; the other two pass through unchanged.
    #[allow(dead_code)]
    fn wrap_fail(self, wrap: impl FnOnce(&str) -> String) -> Stop {
        match self {
            Stop::Fail(message) => Stop::Fail(wrap(&message)),
            Stop::CommandFail { message, raw } => Stop::CommandFail { message: wrap(&message), raw },
            other => other,
        }
    }

    /// The FAIL for a failed command that no rule remaps: the error's own text
    /// as before, and whatever raw text the diagnosis captured.
    fn command_fail(error: &crate::rpc::RpcError, diag: &Diagnosis) -> Stop {
        Stop::CommandFail { message: error.to_string(), raw: diag.raw.as_deref().map(truncate_raw) }
    }
}

/// What a failed command was doing, for [`verdict`].
#[allow(dead_code)]
enum Subject<'a> {
    /// A `stellar contract invoke` of `function`, started as test account
    /// `account`. `na_if_missing` is true only for a function that is not part
    /// of SEP-56 and that the tool calls anyway (`query_asset` on the vault,
    /// `decimals` on the underlying asset); a missing SEP-56 function stays a
    /// FAIL, as before.
    Call { function: &'a str, account: &'a str, na_if_missing: bool },
    /// Deploying the comparison copy of the vault.
    Deploy,
    /// Reading the target's Wasm hash.
    WasmHash,
}

/// Longest stretch of raw error text copied into a detail.
#[allow(dead_code)]
const RAW_ERROR_LIMIT: usize = 1500;

pub(crate) fn truncate_raw(raw: &str) -> String {
    match raw.char_indices().nth(RAW_ERROR_LIMIT) {
        Some((end, _)) => format!("{} [truncated]", &raw[..end]),
        None => raw.to_string(),
    }
}

/// What a balance read showed about an account whose token transfer was
/// rejected: it holds `held` and the call needed `needed`, in the token's
/// smallest unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Shortfall {
    pub held: i128,
    pub needed: i128,
}

/// `reason_code` when a call that only reads failed twice without a text.
pub(crate) const READ_FAILED: &str = "read_failed";

/// True for a read that failed and printed nothing, also when it was repeated
/// without `--quiet`.
fn failed_read(subject: &Subject<'_>, diag: &Diagnosis) -> bool {
    let read = match subject {
        Subject::Call { function, .. } => READ_FUNCTIONS.contains(function),
        Subject::WasmHash => true,
        Subject::Deploy => false,
    };
    read && diag.raw.is_none() && matches!(diag.retry, RetryNote::RetriedNoText | RetryNote::RetriedSucceeded)
}

/// Maps a diagnosis to a status, or `None` to leave the result a FAIL.
#[allow(dead_code)]
fn verdict(subject: &Subject<'_>, diag: &Diagnosis) -> Option<Stop> {
    verdict_with(subject, diag, None)
}

/// [`verdict`], with the balance read that confirmed a shortfall, when there was
/// one. Only an `InsufficientTokenBalance` result uses it, and only it gets the
/// extra sentence in its detail.
fn verdict_with(subject: &Subject<'_>, diag: &Diagnosis, shortfall: Option<Shortfall>) -> Option<Stop> {
    let phrase = match subject {
        Subject::Call { function, .. } => format!("the call to {function}()"),
        Subject::Deploy => "the deploy of the temporary copy".to_string(),
        Subject::WasmHash => "the lookup of the target's Wasm hash".to_string(),
    };

    let (reason, lead, not_applicable) = match (diag.class, subject) {
        (ErrorClass::InsufficientTokenBalance, Subject::Call { account, .. }) => (
            "insufficient_token_balance",
            format!(
                "the token transfer needed for this check was rejected, {} (this check started \
                 the call as test account '{account}'). Fund that account with the vault's \
                 underlying asset and run again. This is a precondition problem, not a \
                 finding about the vault.{}",
                if shortfall.is_some() {
                    "because the account paying for it holds less than the call needed"
                } else {
                    "which appears to be insufficient balance on the account paying for it"
                },
                shortfall.map_or(String::new(), |s| format!(
                    " The account holds {} of the underlying asset and needs {}.",
                    s.held, s.needed
                ))
            ),
            false,
        ),
        // Only reached when the target's spec could not be read in preflight;
        // otherwise `resolve_target_vault` stops before the deploy.
        (ErrorClass::ConstructorMismatch, Subject::Deploy) => (
            CONSTRUCTOR_MISMATCH,
            "this check deploys a temporary copy of the vault with the constructor arguments \
             --name, --symbol, --asset, --decimals_offset; the target vault's constructor does \
             not accept them, so the copy could not be deployed. No finding about the vault."
                .to_string(),
            false,
        ),
        (ErrorClass::NotAStandardVault, Subject::Call { function, na_if_missing: true, .. }) => (
            "not_a_standard_vault",
            format!(
                "the target does not expose the interface this check needs ({function}). No \
                 finding about the vault."
            ),
            true,
        ),
        (ErrorClass::NotAStandardVault, Subject::Call { .. }) => return None,
        (ErrorClass::NotAStandardVault, Subject::WasmHash) => (
            "not_a_standard_vault",
            "the target does not expose the interface this check needs (a contract with Wasm \
             code of its own, which a temporary copy is deployed from). No finding about the \
             vault."
                .to_string(),
            true,
        ),
        (ErrorClass::Network, _) => (
            "network_error",
            format!("{phrase} did not reach the RPC or network. Run again later."),
            false,
        ),
        (ErrorClass::Timeout, _) => (
            "rpc_timeout",
            format!(
                "{phrase} got no answer in time and was stopped. It was not sent again; a \
                 transaction may still have reached the network. Run again later."
            ),
            false,
        ),
        (ErrorClass::RateLimited, _) => (
            "rpc_rate_limited",
            format!(
                "{phrase} was refused by the RPC because of too many requests (HTTP 429). Run \
                 again later."
            ),
            false,
        ),
        // A read without any error text. It was tried a second time before this
        // became a result (`call_read_twice`, or `read_twice` for the target).
        (ErrorClass::Unclassified, _) if failed_read(subject, diag) => (
            READ_FAILED,
            format!(
                "{phrase}, which only reads, failed without an error text, also when it was tried \
                 once more after a short pause. Run again later. No finding about the vault."
            ),
            false,
        ),
        _ => (
            "unclassified_error",
            format!(
                "{phrase} failed for a reason the tool could not classify. No finding about the \
                 vault."
            ),
            false,
        ),
    };

    let tail = match (&diag.raw, diag.retry) {
        (Some(raw), _) => format!(" Raw error: {}", truncate_raw(raw)),
        (None, RetryNote::RetriedSucceeded) => " The call succeeded when repeated as a simulation, \
            so the first failure could not be reproduced and its cause is unknown."
            .to_string(),
        (None, RetryNote::RetriedNoText) => " The CLI printed no error text, also when the call \
            was repeated without --quiet."
            .to_string(),
        (None, _) => " No error text was available.".to_string(),
    };
    let detail = format!("{lead}{tail}");
    let raw = diag.raw.as_deref().map(truncate_raw);

    Some(if not_applicable {
        Stop::NotApplicable { reason, detail, raw }
    } else {
        Stop::Inconclusive { reason, detail, raw }
    })
}

/// The stop for a call that a check expects the vault to reject, when the call
/// was stopped by the per-command limit instead: INCONCLUSIVE `rpc_timeout`. A
/// timeout is no rejection, and the call may still have reached the network.
fn timed_out_stop(function: &str, account: &str) -> Stop {
    let diag = Diagnosis { class: ErrorClass::Timeout, raw: None, retry: RetryNote::NotRetried };
    verdict(&Subject::Call { function, account, na_if_missing: false }, &diag)
        .expect("a timeout always maps to INCONCLUSIVE")
}

/// Calls a contract function like [`invoke_contract`]. A failure is diagnosed
/// (see [`diagnose_invoke`]) and becomes a [`Stop`]; the success path is
/// exactly `invoke_contract`, with no extra call unless `--compare-simulation`
/// was given (see `compare.rs`).
#[allow(dead_code)]
pub(crate) async fn invoke_checked(
    contract_id: &str,
    function_name: &str,
    args: &[String],
    account: &str,
    na_if_missing: bool,
) -> Result<Value, Stop> {
    invoke_compared(crate::compare::active(), contract_id, function_name, args, account, na_if_missing).await
}

/// [`invoke_checked`] with the comparison given. The simulation is made right
/// before the real call and only written down: the real result is returned
/// as it is.
pub(crate) async fn invoke_compared(
    comparison: Option<&crate::compare::Comparison>,
    contract_id: &str,
    function_name: &str,
    args: &[String],
    account: &str,
    na_if_missing: bool,
) -> Result<Value, Stop> {
    let simulated = match comparison {
        Some(c) => c.simulate(contract_id, function_name, args, account).await,
        None => None,
    };
    let result = call_checked(&Caller::Send(account), contract_id, function_name, args, na_if_missing).await;
    if let (Some(c), Some(simulated)) = (comparison, simulated) {
        c.record(simulated, result.as_ref().ok()).await;
    }
    result
}

/// [`invoke_checked`] for any [`Caller`]: sent or simulated. For
/// `Caller::Send` it is exactly `invoke_checked`. A read that failed without
/// any text is tried once more (see [`call_read_twice`]).
pub(crate) async fn call_checked(
    caller: &Caller<'_>,
    contract_id: &str,
    function_name: &str,
    args: &[String],
    na_if_missing: bool,
) -> Result<Value, Stop> {
    let result = call_read_twice(caller, contract_id, function_name, args).await;
    checked(result, caller, contract_id, function_name, args, na_if_missing).await
}

/// [`call_checked`] without the second try, for the target reads that
/// [`read_twice`] repeats as a whole.
async fn call_checked_once(
    caller: &Caller<'_>,
    contract_id: &str,
    function_name: &str,
    args: &[String],
    na_if_missing: bool,
) -> Result<Value, Stop> {
    let result = call_raw(caller, contract_id, function_name, args).await;
    checked(result, caller, contract_id, function_name, args, na_if_missing).await
}

/// Diagnoses the failure in `result`, when there is one, and turns it into a
/// [`Stop`].
async fn checked(
    result: Result<Value, RpcError>,
    caller: &Caller<'_>,
    contract_id: &str,
    function_name: &str,
    args: &[String],
    na_if_missing: bool,
) -> Result<Value, Stop> {
    let account = caller.address();
    match result {
        Ok(value) => Ok(value),
        Err(e) => {
            let mut diag = diagnose_call(caller, contract_id, function_name, args, &e).await;
            // The CLI's one-line error says only `Error(Contract, #N)`, and a bare
            // number means different things in different contracts. For a call
            // that moves tokens, confirm with the account's real balance.
            let mut shortfall = None;
            if diag.class == ErrorClass::Unclassified {
                shortfall =
                    confirm_short_balance(caller, contract_id, function_name, args, diag.raw.as_deref()).await;
                if shortfall.is_some() {
                    diag.class = ErrorClass::InsufficientTokenBalance;
                }
            }
            let subject = Subject::Call { function: function_name, account, na_if_missing };
            Err(verdict_with(&subject, &diag, shortfall).unwrap_or_else(|| Stop::command_fail(&e, &diag)))
        }
    }
}

/// Where the amount a token-moving call needed comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NeededFrom {
    /// `deposit`: the `--assets` argument, in the vault's underlying asset.
    Assets(i128),
    /// `mint`: the underlying asset `preview_mint` says the shares cost.
    Shares(i128),
    /// `transfer` on the asset itself: the `--amount` argument.
    Amount(i128),
}

/// The value after `flag` in a `--flag value` argument list.
fn arg_value<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).map(String::as_str)
}

/// What a failed call would have needed and who pays, for the calls that move
/// the underlying asset out of an account: `deposit`, `mint`, and `transfer`.
/// Any other function, or arguments that cannot be read, give `None`, so the
/// failure keeps the classification it already had.
fn probe_plan(function: &str, args: &[String]) -> Option<(NeededFrom, String)> {
    let payer = arg_value(args, "--from")?.to_string();
    let number = |flag: &str| arg_value(args, flag)?.parse::<i128>().ok();
    let needed = match function {
        "deposit" => NeededFrom::Assets(number("--assets")?),
        "mint" => NeededFrom::Shares(number("--shares")?),
        "transfer" => NeededFrom::Amount(number("--amount")?),
        _ => return None,
    };
    Some((needed, payer))
}

/// `Some` only when `held` is below a positive `needed`.
fn short_by(held: i128, needed: i128) -> Option<Shortfall> {
    (needed > 0 && held < needed).then_some(Shortfall { held, needed })
}

/// Confirms a rejected token transfer with a read of the paying account's
/// balance of the underlying asset. Read-only. Returns `None` whenever the
/// confirmation cannot be made (the error was not a contract error, the call is
/// not one that moves tokens, a read failed, or the balance is enough), and the
/// failure then keeps its classification.
async fn confirm_short_balance(
    caller: &Caller<'_>,
    contract_id: &str,
    function_name: &str,
    args: &[String],
    raw: Option<&str>,
) -> Option<Shortfall> {
    if !raw?.contains("Error(Contract, #") {
        return None;
    }
    let (from, payer) = probe_plan(function_name, args)?;
    let (asset, needed) = match from {
        NeededFrom::Amount(n) => (contract_id.to_string(), n),
        NeededFrom::Assets(n) => (query_asset_of(contract_id, caller).await?, n),
        NeededFrom::Shares(shares) => {
            let asset = query_asset_of(contract_id, caller).await?;
            let preview = ["--shares".to_string(), shares.to_string()];
            let value = call_read_twice(caller, contract_id, "preview_mint", &preview).await.ok()?;
            (asset, parse_non_negative_i128(&value)?)
        }
    };
    short_by(token_balance(caller, &asset, &payer).await?, needed)
}

/// `balance(holder)` on a token contract (the underlying asset, or the vault
/// itself for its shares). The argument is `account` in stellar-tokens and
/// `id` in SEP-41; the CLI takes named arguments only, so both are tried.
/// `None` when neither read gives a non-negative number.
async fn token_balance(caller: &Caller<'_>, token: &str, holder: &str) -> Option<i128> {
    for name in ["--account", "--id"] {
        let read = [name.to_string(), holder.to_string()];
        if let Ok(value) = call_read_twice(caller, token, "balance", &read).await {
            return parse_non_negative_i128(&value);
        }
    }
    None
}

async fn query_asset_of(vault: &str, caller: &Caller<'_>) -> Option<String> {
    let value = call_read_twice(caller, vault, "query_asset", &[]).await.ok()?;
    value.as_str().map(str::to_string)
}

/// Deploys like [`deploy_contract`]. A failure is classified from the text it
/// already has and is never repeated; it never stays a FAIL. For a copy of a
/// Mainnet vault (`from_mainnet`) a failure that is not about the network means
/// that the copy could not be made: `copy_not_reproducible`.
///
/// `deployer` is the account that pays for all four copies when there is one;
/// otherwise `account`, the check's own, deploys. The four checks run at the
/// same time, so deploys from the shared account wait for each other: two
/// transactions of one account would race for its sequence number.
pub(crate) async fn deploy_checked(
    from_mainnet: bool,
    deployer: Option<&str>,
    wasm_hash: &str,
    account: &str,
    constructor_args: &[String],
) -> Result<String, Stop> {
    static ONE_AT_A_TIME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _turn = match deployer {
        Some(_) => Some(ONE_AT_A_TIME.lock().await),
        None => None,
    };
    match deploy_contract(wasm_hash, deployer.unwrap_or(account), constructor_args).await {
        Ok(id) => Ok(id),
        Err(e) => {
            let diag = diagnose_deploy(&e).await;
            let stop = verdict(&Subject::Deploy, &diag).unwrap_or_else(|| Stop::command_fail(&e, &diag));
            Err(match stop {
                Stop::Inconclusive { detail, raw, .. } if from_mainnet && !diag.class.is_network() => {
                    Stop::Inconclusive { reason: crate::mainnet_copy::COPY_NOT_REPRODUCIBLE, detail, raw }
                }
                other => other,
            })
        }
    }
}

/// Fetches the target's Wasm hash on `network` (see [`fetch_wasm_hash_on`]),
/// diagnosing a failure.
async fn wasm_hash_checked(target_vault: &str, network: &[String]) -> Result<String, Stop> {
    match fetch_wasm_hash_on(network, target_vault).await {
        Ok(hash) => Ok(hash),
        Err(e) => {
            let diag = diagnose_info_hash_on(network, target_vault, &e).await;
            Err(verdict(&Subject::WasmHash, &diag)
                .unwrap_or_else(|| Stop::command_fail(&e, &diag)))
        }
    }
}

/// Reads the current ledger sequence like [`fetch_current_ledger_sequence`].
/// That function only talks to Horizon, so a failed request is a network
/// problem; a reply that could not be read is not classified.
#[allow(dead_code)]
async fn ledger_checked() -> Result<u32, Stop> {
    match fetch_current_ledger_sequence().await {
        Ok(sequence) => Ok(sequence),
        Err(message) => {
            let (reason, lead) = if message.starts_with("Horizon request failed") {
                (
                    "network_error",
                    "the request for the current ledger sequence did not reach Horizon. Run \
                     again later.",
                )
            } else {
                (
                    "unclassified_error",
                    "the reply with the current ledger sequence could not be read, for a \
                     reason the tool could not classify. No finding about the vault.",
                )
            };
            Err(Stop::Inconclusive {
                reason,
                detail: format!("{lead} Raw error: {}", truncate_raw(&message)),
                raw: Some(truncate_raw(&message)),
            })
        }
    }
}

/// Checks that `total_assets()` can be called on the vault and returns a
/// valid non-negative amount.
///
/// This does not yet compare against a specific expected value — it only
/// validates that the call succeeds and the returned data is sane.
pub async fn check_total_assets(contract_id: &str, source_account: &str) -> CheckResult {
    check_total_assets_by(contract_id, &Caller::Send(source_account)).await
}

/// [`check_total_assets`] for any [`Caller`]. A read, so the read-only mode
/// runs it unchanged, as a simulation.
pub async fn check_total_assets_by(contract_id: &str, caller: &Caller<'_>) -> CheckResult {
    let name = "total_assets".to_string();

    match read_total_assets_by(contract_id, caller).await {
        Ok(amount) => CheckResult::pass(name, format!("total_assets = {amount}")),
        Err(stop) => stop.finish(name, |m| m.to_string()),
    }
}

/// Deposits a fixed amount into the vault (receiver = from = operator =
/// `source_account`) and checks that:
/// 1. The shares minted (the call's return value) match `preview_deposit()`
///    computed for the same amount just before executing — this correctly
///    accounts for vaults that are not at a clean 1:1 share:asset ratio
///    (which most real-world vaults, having accrued yield or donations,
///    will not be).
/// 2. `total_assets()` after the deposit equals `total_assets()` before
///    the deposit plus the deposited amount.
pub async fn check_deposit(contract_id: &str, source_account: &str) -> CheckResult {
    let name = "deposit".to_string();
    const DEPOSIT_AMOUNT: i128 = 5_000_000; // 0.5 XLM in stroops

    let before = match read_total_assets(contract_id, source_account).await {
        Ok(amount) => amount,
        Err(detail) => {
            return detail.finish(name, |detail| format!("could not read total_assets before deposit: {detail}"))
        }
    };

    let max_limit = match read_max(contract_id, source_account, "max_deposit", "receiver").await {
        Ok(amount) => amount,
        Err(detail) => {
            return detail.finish(name, |detail| format!("could not read max_deposit: {detail}"))
        }
    };

    let supply_before = match read_total_supply(contract_id, source_account).await {
        Ok(amount) => amount,
        Err(detail) => {
            return detail.finish(name, |detail| format!("could not read total_supply before deposit: {detail}"))
        }
    };

    let expected_shares = match call_preview(
        contract_id,
        source_account,
        "preview_deposit",
        "assets",
        DEPOSIT_AMOUNT,
    )
    .await
    {
        Ok(amount) => amount,
        Err(detail) => {
            return detail.finish(name, |detail| format!("could not compute preview_deposit: {detail}"))
        }
    };

    let args = vec![
        "--assets".to_string(),
        DEPOSIT_AMOUNT.to_string(),
        "--receiver".to_string(),
        source_account.to_string(),
        "--from".to_string(),
        source_account.to_string(),
        "--operator".to_string(),
        source_account.to_string(),
    ];

    let shares_minted = match invoke_checked(contract_id, "deposit", &args, source_account, false).await
    {
        Ok(value) => match parse_non_negative_i128(&value) {
            Some(amount) => amount,
            None => {
                return CheckResult::fail(name, format!("deposit returned a non-numeric or negative value: {value}"))
            }
        },
        Err(e) => {
            return e.finish(name, |e| format!("deposit invoke failed: {e}"))
        }
    };

    if shares_minted != expected_shares {
        return CheckResult::fail(name, format!(
                "shares minted ({shares_minted}) does not match preview_deposit({DEPOSIT_AMOUNT}) \
                 = {expected_shares}"
            ));
    }

    let after = match read_total_assets(contract_id, source_account).await {
        Ok(amount) => amount,
        Err(detail) => {
            return detail.finish(name, |detail| format!("could not read total_assets after deposit: {detail}"))
        }
    };

    let expected_after = before + DEPOSIT_AMOUNT;
    if after != expected_after {
        return CheckResult::fail(name, format!(
                "total_assets after deposit ({after}) != before ({before}) + deposited \
                 ({DEPOSIT_AMOUNT}) = {expected_after}"
            ));
    }

    if max_limit < DEPOSIT_AMOUNT {
        return CheckResult::fail(name, format!(
                "max_deposit({source_account}) ({max_limit} assets) is smaller than the amount this check just deposited ({DEPOSIT_AMOUNT} assets)"
            ));
    }

    let supply_after = match read_total_supply(contract_id, source_account).await {
        Ok(amount) => amount,
        Err(detail) => {
            return detail.finish(name, |detail| format!("could not read total_supply after deposit: {detail}"))
        }
    };

    let expected_supply = supply_before + shares_minted;
    if supply_after != expected_supply {
        return CheckResult::fail(name, format!(
                "total_supply after deposit ({supply_after}) != before ({supply_before}) + shares ({shares_minted}) = {expected_supply}"
            ));
    }

    CheckResult::pass(name, format!(
            "deposited {DEPOSIT_AMOUNT} units of the underlying asset, minted {shares_minted} shares matching \
             preview_deposit(), total_assets {before} -> {after}; max_deposit={max_limit}, total_supply {supply_before} -> {supply_after}"
        ))
}

/// Mints a fixed amount of vault shares (receiver = from = operator =
/// `source_account`) and checks that:
/// 1. The assets pulled (the call's return value) match `preview_mint()`
///    computed for the same amount just before executing — this correctly
///    accounts for vaults that are not at a clean 1:1 share:asset ratio.
/// 2. `total_assets()` after the mint equals `total_assets()` before the
///    mint plus the assets pulled in.
pub async fn check_mint(contract_id: &str, source_account: &str) -> CheckResult {
    let name = "mint".to_string();
    const MINT_SHARES: i128 = 3_000_000;

    let before = match read_total_assets(contract_id, source_account).await {
        Ok(amount) => amount,
        Err(detail) => {
            return detail.finish(name, |detail| format!("could not read total_assets before mint: {detail}"))
        }
    };

    let max_limit = match read_max(contract_id, source_account, "max_mint", "receiver").await {
        Ok(amount) => amount,
        Err(detail) => {
            return detail.finish(name, |detail| format!("could not read max_mint: {detail}"))
        }
    };

    let supply_before = match read_total_supply(contract_id, source_account).await {
        Ok(amount) => amount,
        Err(detail) => {
            return detail.finish(name, |detail| format!("could not read total_supply before mint: {detail}"))
        }
    };

    let expected_assets = match call_preview(
        contract_id,
        source_account,
        "preview_mint",
        "shares",
        MINT_SHARES,
    )
    .await
    {
        Ok(amount) => amount,
        Err(detail) => {
            return detail.finish(name, |detail| format!("could not compute preview_mint: {detail}"))
        }
    };

    let args = vec![
        "--shares".to_string(),
        MINT_SHARES.to_string(),
        "--receiver".to_string(),
        source_account.to_string(),
        "--from".to_string(),
        source_account.to_string(),
        "--operator".to_string(),
        source_account.to_string(),
    ];

    let assets_pulled = match invoke_checked(contract_id, "mint", &args, source_account, false).await {
        Ok(value) => match parse_non_negative_i128(&value) {
            Some(amount) => amount,
            None => {
                return CheckResult::fail(name, format!("mint returned a non-numeric or negative value: {value}"))
            }
        },
        Err(e) => {
            return e.finish(name, |e| format!("mint invoke failed: {e}"))
        }
    };

    if assets_pulled != expected_assets {
        return CheckResult::fail(name, format!(
                "assets pulled ({assets_pulled}) does not match preview_mint({MINT_SHARES}) = \
                 {expected_assets}"
            ));
    }

    let after = match read_total_assets(contract_id, source_account).await {
        Ok(amount) => amount,
        Err(detail) => {
            return detail.finish(name, |detail| format!("could not read total_assets after mint: {detail}"))
        }
    };

    let expected_after = before + assets_pulled;
    if after != expected_after {
        return CheckResult::fail(name, format!(
                "total_assets after mint ({after}) != before ({before}) + assets pulled \
                 ({assets_pulled}) = {expected_after}"
            ));
    }

    if max_limit < MINT_SHARES {
        return CheckResult::fail(name, format!(
                "max_mint({source_account}) ({max_limit} shares) is smaller than the amount this check just minted ({MINT_SHARES} shares)"
            ));
    }

    let supply_after = match read_total_supply(contract_id, source_account).await {
        Ok(amount) => amount,
        Err(detail) => {
            return detail.finish(name, |detail| format!("could not read total_supply after mint: {detail}"))
        }
    };

    let expected_supply = supply_before + MINT_SHARES;
    if supply_after != expected_supply {
        return CheckResult::fail(name, format!(
                "total_supply after mint ({supply_after}) != before ({supply_before}) + shares ({MINT_SHARES}) = {expected_supply}"
            ));
    }

    CheckResult::pass(name, format!(
            "minted {MINT_SHARES} shares, pulled {assets_pulled} assets matching \
             preview_mint(), total_assets {before} -> {after}; max_mint={max_limit}, total_supply {supply_before} -> {supply_after}"
        ))
}

/// Withdraws a fixed amount of underlying assets from the vault
/// (receiver = owner = operator = `source_account`) and checks that:
/// 1. The shares burned (the call's return value) match `preview_withdraw()`
///    computed for the same amount just before executing — this correctly
///    accounts for vaults that are not at a clean 1:1 share:asset ratio.
/// 2. `total_assets()` after the withdrawal equals `total_assets()`
///    before the withdrawal minus the withdrawn amount.
pub async fn check_withdraw(contract_id: &str, source_account: &str) -> CheckResult {
    let name = "withdraw".to_string();
    const WITHDRAW_AMOUNT: i128 = 2_000_000; // 0.2 XLM in stroops

    let before = match read_total_assets(contract_id, source_account).await {
        Ok(amount) => amount,
        Err(detail) => {
            return detail.finish(name, |detail| format!("could not read total_assets before withdraw: {detail}"))
        }
    };

    let max_limit = match read_max(contract_id, source_account, "max_withdraw", "owner").await {
        Ok(amount) => amount,
        Err(detail) => {
            return detail.finish(name, |detail| format!("could not read max_withdraw: {detail}"))
        }
    };

    let supply_before = match read_total_supply(contract_id, source_account).await {
        Ok(amount) => amount,
        Err(detail) => {
            return detail.finish(name, |detail| format!("could not read total_supply before withdraw: {detail}"))
        }
    };

    let expected_shares = match call_preview(
        contract_id,
        source_account,
        "preview_withdraw",
        "assets",
        WITHDRAW_AMOUNT,
    )
    .await
    {
        Ok(amount) => amount,
        Err(detail) => {
            return detail.finish(name, |detail| format!("could not compute preview_withdraw: {detail}"))
        }
    };

    let args = vec![
        "--assets".to_string(),
        WITHDRAW_AMOUNT.to_string(),
        "--receiver".to_string(),
        source_account.to_string(),
        "--owner".to_string(),
        source_account.to_string(),
        "--operator".to_string(),
        source_account.to_string(),
    ];

    let shares_burned = match invoke_checked(contract_id, "withdraw", &args, source_account, false).await
    {
        Ok(value) => match parse_non_negative_i128(&value) {
            Some(amount) => amount,
            None => {
                return CheckResult::fail(name, format!("withdraw returned a non-numeric or negative value: {value}"))
            }
        },
        Err(e) => {
            return e.finish(name, |e| format!("withdraw invoke failed: {e}"))
        }
    };

    if shares_burned != expected_shares {
        return CheckResult::fail(name, format!(
                "shares burned ({shares_burned}) does not match preview_withdraw({WITHDRAW_AMOUNT}) \
                 = {expected_shares}"
            ));
    }

    let after = match read_total_assets(contract_id, source_account).await {
        Ok(amount) => amount,
        Err(detail) => {
            return detail.finish(name, |detail| format!("could not read total_assets after withdraw: {detail}"))
        }
    };

    let expected_after = before - WITHDRAW_AMOUNT;
    if after != expected_after {
        return CheckResult::fail(name, format!(
                "total_assets after withdraw ({after}) != before ({before}) - withdrawn \
                 ({WITHDRAW_AMOUNT}) = {expected_after}"
            ));
    }

    if max_limit < WITHDRAW_AMOUNT {
        return CheckResult::fail(name, format!(
                "max_withdraw({source_account}) ({max_limit} assets) is smaller than the amount this check just withdrew ({WITHDRAW_AMOUNT} assets)"
            ));
    }

    let supply_after = match read_total_supply(contract_id, source_account).await {
        Ok(amount) => amount,
        Err(detail) => {
            return detail.finish(name, |detail| format!("could not read total_supply after withdraw: {detail}"))
        }
    };

    let expected_supply = supply_before - shares_burned;
    if supply_after != expected_supply {
        return CheckResult::fail(name, format!(
                "total_supply after withdraw ({supply_after}) != before ({supply_before}) - shares ({shares_burned}) = {expected_supply}"
            ));
    }

    CheckResult::pass(name, format!(
            "withdrew {WITHDRAW_AMOUNT} units of the underlying asset, burned {shares_burned} shares matching \
             preview_withdraw(), total_assets {before} -> {after}; max_withdraw={max_limit}, total_supply {supply_before} -> {supply_after}"
        ))
}

/// Redeems a fixed amount of vault shares (receiver = owner = operator =
/// `source_account`) and checks that:
/// 1. The assets received (the call's return value) match `preview_redeem()`
///    computed for the same amount just before executing — this correctly
///    accounts for vaults that are not at a clean 1:1 share:asset ratio.
/// 2. `total_assets()` after the redemption equals `total_assets()`
///    before the redemption minus the assets received.
pub async fn check_redeem(contract_id: &str, source_account: &str) -> CheckResult {
    let name = "redeem".to_string();
    const REDEEM_SHARES: i128 = 1_000_000;

    let before = match read_total_assets(contract_id, source_account).await {
        Ok(amount) => amount,
        Err(detail) => {
            return detail.finish(name, |detail| format!("could not read total_assets before redeem: {detail}"))
        }
    };

    let max_limit = match read_max(contract_id, source_account, "max_redeem", "owner").await {
        Ok(amount) => amount,
        Err(detail) => {
            return detail.finish(name, |detail| format!("could not read max_redeem: {detail}"))
        }
    };

    let supply_before = match read_total_supply(contract_id, source_account).await {
        Ok(amount) => amount,
        Err(detail) => {
            return detail.finish(name, |detail| format!("could not read total_supply before redeem: {detail}"))
        }
    };

    let expected_assets = match call_preview(
        contract_id,
        source_account,
        "preview_redeem",
        "shares",
        REDEEM_SHARES,
    )
    .await
    {
        Ok(amount) => amount,
        Err(detail) => {
            return detail.finish(name, |detail| format!("could not compute preview_redeem: {detail}"))
        }
    };

    let args = vec![
        "--shares".to_string(),
        REDEEM_SHARES.to_string(),
        "--receiver".to_string(),
        source_account.to_string(),
        "--owner".to_string(),
        source_account.to_string(),
        "--operator".to_string(),
        source_account.to_string(),
    ];

    let assets_received = match invoke_checked(contract_id, "redeem", &args, source_account, false).await
    {
        Ok(value) => match parse_non_negative_i128(&value) {
            Some(amount) => amount,
            None => {
                return CheckResult::fail(name, format!("redeem returned a non-numeric or negative value: {value}"))
            }
        },
        Err(e) => {
            return e.finish(name, |e| format!("redeem invoke failed: {e}"))
        }
    };

    if assets_received != expected_assets {
        return CheckResult::fail(name, format!(
                "assets received ({assets_received}) does not match preview_redeem({REDEEM_SHARES}) \
                 = {expected_assets}"
            ));
    }

    let after = match read_total_assets(contract_id, source_account).await {
        Ok(amount) => amount,
        Err(detail) => {
            return detail.finish(name, |detail| format!("could not read total_assets after redeem: {detail}"))
        }
    };

    let expected_after = before - assets_received;
    if after != expected_after {
        return CheckResult::fail(name, format!(
                "total_assets after redeem ({after}) != before ({before}) - assets received \
                 ({assets_received}) = {expected_after}"
            ));
    }

    if max_limit < REDEEM_SHARES {
        return CheckResult::fail(name, format!(
                "max_redeem({source_account}) ({max_limit} shares) is smaller than the amount this check just redeemed ({REDEEM_SHARES} shares)"
            ));
    }

    let supply_after = match read_total_supply(contract_id, source_account).await {
        Ok(amount) => amount,
        Err(detail) => {
            return detail.finish(name, |detail| format!("could not read total_supply after redeem: {detail}"))
        }
    };

    let expected_supply = supply_before - REDEEM_SHARES;
    if supply_after != expected_supply {
        return CheckResult::fail(name, format!(
                "total_supply after redeem ({supply_after}) != before ({supply_before}) - shares ({REDEEM_SHARES}) = {expected_supply}"
            ));
    }

    CheckResult::pass(name, format!(
            "redeemed {REDEEM_SHARES} shares, received {assets_received} assets matching \
             preview_redeem(), total_assets {before} -> {after}; max_redeem={max_limit}, total_supply {supply_before} -> {supply_after}"
        ))
}

/// `reason_code` when the read-only mode has no address to simulate a check
/// from (`--depositor` or `--holder` was not given on Mainnet).
pub const MISSING_INPUT: &str = "missing_input";
/// `reason_code` when the holder has fewer vault shares than a simulated
/// `withdraw` or `redeem` needs.
pub const INSUFFICIENT_SHARES: &str = "insufficient_shares";

/// Where the read-only mode simulates the four write functions, and from whom.
pub struct SimulationInputs<'a> {
    /// `--network testnet`, or the Mainnet RPC URL and passphrase.
    pub network: &'a [String],
    /// A public address that holds the underlying asset: the source of the
    /// simulated `deposit` and `mint`. `None` when none was given.
    pub depositor: Option<&'a str>,
    /// A public address that holds vault shares: the source of the simulated
    /// `withdraw` and `redeem`. `None` when none was given.
    pub holder: Option<&'a str>,
}

/// The INCONCLUSIVE row of a check that has no address to simulate from.
fn missing_input(name: String, flag: &str, holds: &str) -> CheckResult {
    CheckResult::inconclusive(
        name,
        MISSING_INPUT,
        format!(
            "this check needs a public address that holds {holds}, and none was given. Not a \
             finding about the vault. Pass {flag} <G…>."
        ),
    )
}

/// The sentence every simulated row ends with.
const SIMULATED_NOTE: &str = "Simulated with --send=no: nothing was signed or sent, and a \
    simulation does not check signatures. total_assets and total_supply are not compared, \
    because a simulation changes nothing.";

/// Read-only `deposit`: simulates `deposit(5_000_000)` from the depositor, as
/// receiver, from and operator, and checks that the shares it returns equal
/// `preview_deposit` and that `max_deposit` is not smaller than the amount.
/// The `total_assets` / `total_supply` changes of [`check_deposit`] are not
/// checked. Nothing is sent.
pub async fn check_deposit_simulated(contract_id: &str, inputs: &SimulationInputs<'_>) -> CheckResult {
    simulate_entry(contract_id, inputs, Entry::Deposit).await
}

/// Read-only `mint`: as [`check_deposit_simulated`], for `mint(3_000_000)`
/// shares against `preview_mint` and `max_mint`.
pub async fn check_mint_simulated(contract_id: &str, inputs: &SimulationInputs<'_>) -> CheckResult {
    simulate_entry(contract_id, inputs, Entry::Mint).await
}

/// Read-only `withdraw`: simulates `withdraw(2_000_000)` from the holder, as
/// receiver, owner and operator, and checks that the shares it would burn
/// equal `preview_withdraw` and that `max_withdraw` is not smaller. A holder
/// with fewer shares than that is INCONCLUSIVE `insufficient_shares`.
pub async fn check_withdraw_simulated(contract_id: &str, inputs: &SimulationInputs<'_>) -> CheckResult {
    simulate_exit(contract_id, inputs, Exit::Withdraw).await
}

/// Read-only `redeem`: as [`check_withdraw_simulated`], for `redeem(1_000_000)`
/// shares against `preview_redeem` and `max_redeem`.
pub async fn check_redeem_simulated(contract_id: &str, inputs: &SimulationInputs<'_>) -> CheckResult {
    simulate_exit(contract_id, inputs, Exit::Redeem).await
}

/// The two calls that bring the underlying asset into the vault.
#[derive(Clone, Copy)]
enum Entry {
    Deposit,
    Mint,
}

/// The two calls that take it out.
#[derive(Clone, Copy)]
enum Exit {
    Withdraw,
    Redeem,
}

/// What the parts of one simulated check are called. `amount_flag` names the
/// amount the check passes (`assets` or `shares`); the result is in the other
/// unit.
struct Plan {
    function: &'static str,
    preview: &'static str,
    max: &'static str,
    max_arg: &'static str,
    amount_flag: &'static str,
    amount: i128,
    amount_unit: &'static str,
    result_unit: &'static str,
    account_flags: [&'static str; 3],
}

impl Entry {
    fn plan(self) -> Plan {
        match self {
            // The same amounts as the Testnet checks.
            Entry::Deposit => Plan {
                function: "deposit",
                preview: "preview_deposit",
                max: "max_deposit",
                max_arg: "receiver",
                amount_flag: "assets",
                amount: 5_000_000,
                amount_unit: "assets",
                result_unit: "shares",
                account_flags: ["--receiver", "--from", "--operator"],
            },
            Entry::Mint => Plan {
                function: "mint",
                preview: "preview_mint",
                max: "max_mint",
                max_arg: "receiver",
                amount_flag: "shares",
                amount: 3_000_000,
                amount_unit: "shares",
                result_unit: "assets",
                account_flags: ["--receiver", "--from", "--operator"],
            },
        }
    }
}

impl Exit {
    fn plan(self) -> Plan {
        match self {
            Exit::Withdraw => Plan {
                function: "withdraw",
                preview: "preview_withdraw",
                max: "max_withdraw",
                max_arg: "owner",
                amount_flag: "assets",
                amount: 2_000_000,
                amount_unit: "assets",
                result_unit: "shares",
                account_flags: ["--receiver", "--owner", "--operator"],
            },
            Exit::Redeem => Plan {
                function: "redeem",
                preview: "preview_redeem",
                max: "max_redeem",
                max_arg: "owner",
                amount_flag: "shares",
                amount: 1_000_000,
                amount_unit: "shares",
                result_unit: "assets",
                account_flags: ["--receiver", "--owner", "--operator"],
            },
        }
    }
}

async fn simulate_entry(contract_id: &str, inputs: &SimulationInputs<'_>, entry: Entry) -> CheckResult {
    let plan = entry.plan();
    let name = plan.function.to_string();
    let Some(depositor) = inputs.depositor else {
        return missing_input(name, "--depositor", "the vault's underlying asset");
    };
    let caller = Caller::Simulate { source: depositor, network: inputs.network };
    let expected = match call_preview_by(contract_id, &caller, plan.preview, plan.amount_flag, plan.amount).await {
        Ok(amount) => amount,
        Err(stop) => return stop.finish(name, |m| format!("could not compute {}: {m}", plan.preview)),
    };
    simulate_and_compare(contract_id, &caller, &plan, expected).await
}

async fn simulate_exit(contract_id: &str, inputs: &SimulationInputs<'_>, exit: Exit) -> CheckResult {
    let plan = exit.plan();
    let name = plan.function.to_string();
    let Some(holder) = inputs.holder else {
        return missing_input(name, "--holder", "shares of the vault");
    };
    let caller = Caller::Simulate { source: holder, network: inputs.network };
    let expected = match call_preview_by(contract_id, &caller, plan.preview, plan.amount_flag, plan.amount).await {
        Ok(amount) => amount,
        Err(stop) => return stop.finish(name, |m| format!("could not compute {}: {m}", plan.preview)),
    };
    // Shares the call would take from the holder: the preview's result for
    // `withdraw`, the amount itself for `redeem`.
    let shares_needed = if plan.amount_unit == "shares" { plan.amount } else { expected };
    // The vault is its own share token. Read the same way as the #62 balance
    // probe; an unreadable balance leaves the decision to the simulation.
    if let Some(held) = token_balance(&caller, contract_id, holder).await
        && held < shares_needed
    {
        return CheckResult::inconclusive(
            name,
            INSUFFICIENT_SHARES,
            format!(
                "the holder {holder} holds {held} shares of the vault, and this check needs \
                 {shares_needed} to simulate {}. Not a finding about the vault. Pass --holder \
                 with an address that holds more shares.",
                plan.function
            ),
        );
    }
    simulate_and_compare(contract_id, &caller, &plan, expected).await
}

/// The part every simulated check shares: the limit, the simulated call, and
/// the two comparisons.
async fn simulate_and_compare(contract_id: &str, caller: &Caller<'_>, plan: &Plan, expected: i128) -> CheckResult {
    let name = plan.function.to_string();
    let address = caller.address();
    let max_limit = match read_max_by(contract_id, caller, plan.max, plan.max_arg).await {
        Ok(amount) => amount,
        Err(stop) => return stop.finish(name, |m| format!("could not read {}: {m}", plan.max)),
    };

    let mut args = vec![format!("--{}", plan.amount_flag), plan.amount.to_string()];
    for flag in plan.account_flags {
        args.push(flag.to_string());
        args.push(address.to_string());
    }
    let returned = match call_checked(caller, contract_id, plan.function, &args, false).await {
        Ok(value) => match parse_non_negative_i128(&value) {
            Some(amount) => amount,
            None => {
                return CheckResult::fail(
                    name,
                    format!("simulated {} returned a non-numeric or negative value: {value}", plan.function),
                )
            }
        },
        Err(stop) => return stop.finish(name, |m| format!("simulated {} failed: {m}", plan.function)),
    };

    if returned != expected {
        return CheckResult::fail(
            name,
            format!(
                "simulated {}({}) returned {returned} {}, which does not match {}({}) = {expected}. {SIMULATED_NOTE}",
                plan.function, plan.amount, plan.result_unit, plan.preview, plan.amount
            ),
        );
    }
    if max_limit < plan.amount {
        return CheckResult::fail(
            name,
            format!(
                "{}({address}) ({max_limit} {}) is smaller than the amount this check simulated \
                 ({} {}). {SIMULATED_NOTE}",
                plan.max, plan.amount_unit, plan.amount, plan.amount_unit
            ),
        );
    }
    CheckResult::pass(
        name,
        format!(
            "simulated {}({}) from {address}: {returned} {} matching {}(); {}={max_limit}. {SIMULATED_NOTE}",
            plan.function, plan.amount, plan.result_unit, plan.preview, plan.max
        ),
    )
}

/// Calls `convert_to_shares(assets = 4_000_000)` (a read-only conversion,
/// no vault shares are actually minted) and checks that:
/// 1. Round-trip bound: `convert_to_assets(convert_to_shares(4_000_000))`
///    does not *exceed* `4_000_000`. This is compared via a round trip
///    rather than a hardcoded 1:1 expectation, since a vault's share:asset
///    ratio depends on its `decimals_offset` and accrued activity — a
///    hardcoded "shares == assets" assumption would only ever hold for a
///    fresh `decimals_offset = 0` vault.
///
///    The bound is `<=`, not `==`: SEP-56 requires both conversions to
///    round DOWN, and composing two floor divisions can only ever
///    lose precision, never gain it — `floor(floor(x·n/d)·d/n) <= x`
///    holds for any positive integers `x, n, d`. Exact equality only ever
///    holds by coincidence, at ratios that happen to divide evenly (e.g.
///    a fresh vault's 1:1 ratio, or an exact power-of-ten
///    `decimals_offset`); at any other ratio, two floor roundings can
///    legitimately lose a few units without indicating a bug. A result
///    that *exceeds* the original, however, would mean the vault created
///    value out of a round trip — that's the actual defect this check
///    exists to catch, and `<=` still catches it (as does a vault that
///    rounds UP instead of down, like `contracts/rounding-bug-vault`,
///    whose round-trip is provably `>= x` instead).
/// 2. `total_assets()` is unchanged before/after the calls, since pure
///    conversions must not have any side effects on vault state.
pub async fn check_convert_to_shares(contract_id: &str, source_account: &str) -> CheckResult {
    check_convert_to_shares_by(contract_id, &Caller::Send(source_account)).await
}

/// [`check_convert_to_shares`] for any [`Caller`]. Reads only; the read-only
/// mode runs it unchanged, as simulations.
pub async fn check_convert_to_shares_by(contract_id: &str, caller: &Caller<'_>) -> CheckResult {
    let name = "convert_to_shares".to_string();
    const CONVERT_ASSETS: i128 = 4_000_000;

    let before = match read_total_assets_by(contract_id, caller).await {
        Ok(amount) => amount,
        Err(detail) => {
            return detail.finish(name, |detail| format!(
                    "could not read total_assets before convert_to_shares: {detail}"
                ))
        }
    };

    let shares = match convert_to_shares(contract_id, caller, CONVERT_ASSETS).await {
        Ok(amount) => amount,
        Err(detail) => return detail.finish(name, |m| m.to_string()),
    };

    let roundtrip_assets = match convert_to_assets(contract_id, caller, shares).await {
        Ok(amount) => amount,
        Err(detail) => {
            return detail.finish(name, |detail| format!("round-trip convert_to_assets call failed: {detail}"))
        }
    };

    if roundtrip_assets > CONVERT_ASSETS {
        return CheckResult::fail(name, format!(
                "round-trip violation: convert_to_assets(convert_to_shares({CONVERT_ASSETS})) \
                 = convert_to_assets({shares}) = {roundtrip_assets}, which EXCEEDS \
                 {CONVERT_ASSETS} — floor/floor round-tripping must never gain value"
            ));
    }

    let after = match read_total_assets_by(contract_id, caller).await {
        Ok(amount) => amount,
        Err(detail) => {
            return detail.finish(name, |detail| format!("could not read total_assets after convert_to_shares: {detail}"))
        }
    };

    if after != before {
        return CheckResult::fail(name, format!(
                "convert_to_shares is not read-only: total_assets changed from {before} \
                 to {after}"
            ));
    }

    CheckResult::pass(name, format!(
            "convert_to_shares({CONVERT_ASSETS}) = {shares}, round-trip \
             convert_to_assets({shares}) = {roundtrip_assets} (<= {CONVERT_ASSETS}, \
             as required of floor/floor round-tripping), total_assets unchanged at {before}"
        ))
}

/// Calls `convert_to_assets(shares = 4_000_000)` (a read-only conversion)
/// and checks that:
/// 1. Round-trip bound: `convert_to_shares(convert_to_assets(4_000_000))`
///    does not *exceed* `4_000_000` — compared via round trip, not a
///    hardcoded 1:1 expectation, for the same reason as
///    [`check_convert_to_shares`] (ratio depends on `decimals_offset`); see
///    that function's doc comment for why the bound is `<=` rather than
///    exact equality.
/// 2. `total_assets()` is unchanged before/after the calls, since pure
///    conversions must not have any side effects on vault state.
pub async fn check_convert_to_assets(contract_id: &str, source_account: &str) -> CheckResult {
    check_convert_to_assets_by(contract_id, &Caller::Send(source_account)).await
}

/// [`check_convert_to_assets`] for any [`Caller`]. Reads only.
pub async fn check_convert_to_assets_by(contract_id: &str, caller: &Caller<'_>) -> CheckResult {
    let name = "convert_to_assets".to_string();
    const CONVERT_SHARES: i128 = 4_000_000;

    let before = match read_total_assets_by(contract_id, caller).await {
        Ok(amount) => amount,
        Err(detail) => {
            return detail.finish(name, |detail| format!(
                    "could not read total_assets before convert_to_assets: {detail}"
                ))
        }
    };

    let assets = match convert_to_assets(contract_id, caller, CONVERT_SHARES).await {
        Ok(amount) => amount,
        Err(detail) => return detail.finish(name, |m| m.to_string()),
    };

    let roundtrip_shares = match convert_to_shares(contract_id, caller, assets).await {
        Ok(amount) => amount,
        Err(detail) => {
            return detail.finish(name, |detail| format!("round-trip convert_to_shares call failed: {detail}"))
        }
    };

    if roundtrip_shares > CONVERT_SHARES {
        return CheckResult::fail(name, format!(
                "round-trip violation: convert_to_shares(convert_to_assets({CONVERT_SHARES})) \
                 = convert_to_shares({assets}) = {roundtrip_shares}, which EXCEEDS \
                 {CONVERT_SHARES} — floor/floor round-tripping must never gain value"
            ));
    }

    let after = match read_total_assets_by(contract_id, caller).await {
        Ok(amount) => amount,
        Err(detail) => {
            return detail.finish(name, |detail| format!("could not read total_assets after convert_to_assets: {detail}"))
        }
    };

    if after != before {
        return CheckResult::fail(name, format!(
                "convert_to_assets is not read-only: total_assets changed from {before} \
                 to {after}"
            ));
    }

    CheckResult::pass(name, format!(
            "convert_to_assets({CONVERT_SHARES}) = {assets}, round-trip \
             convert_to_shares({assets}) = {roundtrip_shares} (<= {CONVERT_SHARES}, \
             as required of floor/floor round-tripping), total_assets unchanged at {before}"
        ))
}

/// Calls `convert_to_shares(assets)` and parses the result as a
/// non-negative `i128`.
async fn convert_to_shares(
    contract_id: &str,
    caller: &Caller<'_>,
    assets: i128,
) -> Result<i128, Stop> {
    let args = vec!["--assets".to_string(), assets.to_string()];
    match call_checked(caller, contract_id, "convert_to_shares", &args, false).await {
        Ok(value) => parse_non_negative_i128(&value).ok_or_else(|| {
            Stop::Fail(format!("convert_to_shares returned a non-numeric or negative value: {value}"))
        }),
        Err(e) => Err(e.wrap_fail(|e| format!("convert_to_shares invoke failed: {e}"))),
    }
}

/// Calls `convert_to_assets(shares)` and parses the result as a
/// non-negative `i128`.
async fn convert_to_assets(
    contract_id: &str,
    caller: &Caller<'_>,
    shares: i128,
) -> Result<i128, Stop> {
    let args = vec!["--shares".to_string(), shares.to_string()];
    match call_checked(caller, contract_id, "convert_to_assets", &args, false).await {
        Ok(value) => parse_non_negative_i128(&value).ok_or_else(|| {
            Stop::Fail(format!("convert_to_assets returned a non-numeric or negative value: {value}"))
        }),
        Err(e) => Err(e.wrap_fail(|e| format!("convert_to_assets invoke failed: {e}"))),
    }
}

/// Simulates a donation/inflation attack against a **freshly deployed**
/// vault instance of the given `wasm_hash`, with `attacker_account` as the
/// attacker and `victim_account` as an unrelated victim depositor.
///
/// This check is self-contained: it deploys its own throwaway vault
/// instance rather than touching `target_vault` itself. The wasm hash,
/// underlying asset, and decimals_offset are all resolved from
/// the target vault first (via [`read_target`]), so the throwaway
/// instance matches whatever vault is actually being checked — not a
/// hardcoded reference — and this check can be re-run against any SEP-56
/// vault regardless of its configured decimals_offset.
///
/// Scenario:
/// 1. Resolve `target_vault`'s wasm hash, underlying asset, and
///    decimals_offset, then deploy a fresh vault from that same
///    configuration.
/// 2. Attacker deposits a dust amount (1 stroop) to become the sole,
///    near-worthless first shareholder.
/// 3. Attacker donates a large amount directly to the vault's contract
///    address via the underlying asset's `transfer()`, bypassing
///    `deposit()` entirely — inflating `total_assets()` without minting
///    any shares.
/// 4. Victim deposits a normal amount and receives however many shares
///    the (now heavily donation-inflated) exchange rate yields.
/// 5. Attacker's shares are redeemed to record a P&L figure, purely as
///    supplementary context.
///
/// # Pass/fail criteria
///
/// The verdict is driven **solely** by whether the victim received a
/// reasonably proportional number of shares — at least `SHARE_TOLERANCE_PCT`%
/// of what an undisturbed, fresh vault at this exact decimals_offset would
/// have minted for the same deposit (`assets * 10^decimals_offset`, the
/// vault's own genesis-state formula), not a hardcoded 1:1 assumption that
/// would only hold at `decimals_offset = 0`. Attacker profit/loss is
/// recorded in the detail string for context only — it does not affect
/// PASS/FAIL, because the victim is harmed by a donation attack regardless
/// of whether the attacker personally profits.
///
/// If `target_vault`'s wasm hash or underlying asset cannot be resolved
/// (e.g. it's a Stellar Asset Contract or otherwise not a valid Soroban
/// vault), the check fails with a clear error rather than panicking.
pub async fn check_donation_attack(
    target: &TargetRead,
    attacker_account: &str,
    victim_account: &str,
) -> CheckResult {
    let name = "donation_attack".to_string();
    const ATTACKER_DUST_DEPOSIT: i128 = 1;
    const DONATION_AMOUNT: i128 = 100_000_000;
    const VICTIM_DEPOSIT: i128 = 5_000_000;
    const SHARE_TOLERANCE_PCT: i128 = 90;

    let CopySource { wasm_hash, underlying_asset, decimals_offset, from_mainnet, deployer, .. } = match target {
        Ok(source) => source.clone(),
        Err(stop) => return stop.clone().finish(name, |m| m.to_string()),
    };

    let constructor_args = vec![
        "--name".to_string(),
        "Donation Attack Check Vault".to_string(),
        "--symbol".to_string(),
        "DACHK".to_string(),
        "--asset".to_string(),
        underlying_asset.clone(),
        "--decimals_offset".to_string(),
        decimals_offset.to_string(),
    ];

    let vault_id = match deploy_checked(from_mainnet, deployer.as_deref(), &wasm_hash, attacker_account, &constructor_args).await {
        Ok(id) => id,
        Err(e) => {
            return e.finish(name, |e| format!(
                    "could not deploy a fresh vault instance for the attack simulation: {e}"
                ))
        }
    };

    let attacker_deposit_args = vec![
        "--assets".to_string(),
        ATTACKER_DUST_DEPOSIT.to_string(),
        "--receiver".to_string(),
        attacker_account.to_string(),
        "--from".to_string(),
        attacker_account.to_string(),
        "--operator".to_string(),
        attacker_account.to_string(),
    ];
    let attacker_shares = match invoke_checked(
        &vault_id,
        "deposit",
        &attacker_deposit_args,
        attacker_account,
        false,
    )
    .await
    {
        Ok(value) => match parse_non_negative_i128(&value) {
            Some(amount) => amount,
            None => {
                return CheckResult::fail(name, format!(
                        "attacker dust deposit on {vault_id} returned an unexpected value: {value}"
                    ))
            }
        },
        Err(e) => {
            return e.finish(name, |e| format!("attacker dust deposit failed on {vault_id}: {e}"))
        }
    };

    let donation_args = vec![
        "--from".to_string(),
        attacker_account.to_string(),
        "--to".to_string(),
        vault_id.clone(),
        "--amount".to_string(),
        DONATION_AMOUNT.to_string(),
    ];
    if let Err(e) =
        invoke_checked(&underlying_asset, "transfer", &donation_args, attacker_account, false).await
    {
        return e.finish(name, |e| format!("attacker donation transfer to {vault_id} failed: {e}"));
    }

    let victim_deposit_args = vec![
        "--assets".to_string(),
        VICTIM_DEPOSIT.to_string(),
        "--receiver".to_string(),
        victim_account.to_string(),
        "--from".to_string(),
        victim_account.to_string(),
        "--operator".to_string(),
        victim_account.to_string(),
    ];
    let victim_shares =
        match invoke_checked(&vault_id, "deposit", &victim_deposit_args, victim_account, false).await {
            Ok(value) => match parse_non_negative_i128(&value) {
                Some(amount) => amount,
                None => {
                    return CheckResult::fail(name, format!(
                            "victim deposit on {vault_id} returned an unexpected value: {value}"
                        ))
                }
            },
            Err(e) => {
                return e.finish(name, |e| format!("victim deposit failed on {vault_id}: {e}"))
            }
        };

    // Attacker P&L is supplementary context only — failures here never
    // affect the pass/fail verdict, which is driven solely by the
    // victim's share of the expected proportional amount.
    let attacker_cost = ATTACKER_DUST_DEPOSIT + DONATION_AMOUNT;
    let attacker_pnl_detail = if attacker_shares > 0 {
        let redeem_args = vec![
            "--shares".to_string(),
            attacker_shares.to_string(),
            "--receiver".to_string(),
            attacker_account.to_string(),
            "--owner".to_string(),
            attacker_account.to_string(),
            "--operator".to_string(),
            attacker_account.to_string(),
        ];
        match invoke_contract(&vault_id, "redeem", &redeem_args, attacker_account).await {
            Ok(value) => match parse_non_negative_i128(&value) {
                Some(proceeds) => {
                    let net = proceeds - attacker_cost;
                    if net > 0 {
                        format!(
                            "attacker P&L: NET PROFIT of {net} stroops \
                             (spent {attacker_cost}, redeemed {proceeds})"
                        )
                    } else {
                        format!(
                            "attacker P&L: net loss of {} stroops \
                             (spent {attacker_cost}, redeemed {proceeds})",
                            -net
                        )
                    }
                }
                None => {
                    format!("attacker P&L: could not parse redeem result (spent {attacker_cost})")
                }
            },
            Err(e) => format!(
                "attacker P&L: could not redeem attacker shares to determine proceeds \
                 ({e}); spent {attacker_cost}"
            ),
        }
    } else {
        format!("attacker P&L: attacker holds 0 shares, nothing to redeem; spent {attacker_cost}")
    };

    // The "fair" baseline is whatever a completely undisturbed, fresh vault
    // of this exact decimals_offset would mint for a first deposit of
    // VICTIM_DEPOSIT: shares = assets * 10^offset / 1 (genesis formula,
    // totalSupply=0, totalAssets=0). Comparing against this instead of a
    // hardcoded 1:1 assumption keeps the check meaningful for any
    // decimals_offset, not just 0.
    let offset_scale = 10i128.checked_pow(decimals_offset).unwrap_or(i128::MAX);
    let expected_shares = VICTIM_DEPOSIT.checked_mul(offset_scale).unwrap_or(i128::MAX);
    let min_acceptable_shares = (expected_shares / 100).saturating_mul(SHARE_TOLERANCE_PCT);
    let victim_pct_of_expected = victim_shares.saturating_mul(100) / expected_shares.max(1);

    let verdict_detail = format!(
        "fresh vault {vault_id} (decimals_offset={decimals_offset}): attacker deposited \
         {ATTACKER_DUST_DEPOSIT} stroop(s) then donated {DONATION_AMOUNT} stroops directly \
         (bypassing deposit()); victim then deposited {VICTIM_DEPOSIT} stroops and received \
         {victim_shares} shares ({victim_pct_of_expected}% of the {expected_shares} expected \
         from an undisturbed deposit at this vault's decimals_offset); {attacker_pnl_detail}"
    );

    if victim_shares < min_acceptable_shares {
        CheckResult::fail(name, format!("Finding in the donation scenario — {verdict_detail}"))
    } else {
        CheckResult::pass(name, format!("In this scenario the vault held up — {verdict_detail}"))
    }
}

/// Simulates an extreme-input overflow scenario against a **freshly
/// deployed** vault instance (built from `target_vault`'s own resolved
/// wasm hash and underlying asset): calling `deposit()` with `assets =
/// i128::MAX`.
///
/// # What this check actually validates, and which layer actually fails
///
/// This check verifies that an extreme input fails **cleanly** — the call
/// returns an error and leaves no partial/corrupted vault state behind
/// (`total_assets()` stays `0`) — rather than silently succeeding with a
/// wrong result. *Which* layer rejects the call depends on
/// `decimals_offset`, and the detail string identifies the actual layer
/// rather than assuming one:
///
/// - **`decimals_offset >= 1`**: `preview_deposit()` computes
///   `assets * 10^decimals_offset` before any asset transfer is
///   attempted. For `assets = i128::MAX` this overflows `i128` regardless
///   of the underlying asset — `stellar-tokens`' `mul_div_with_rounding`
///   panics (`SorobanFixedPointError::Overflow`) rather than truncating.
///   This *does* exercise the vault's own checked-arithmetic overflow
///   protection.
/// - **`decimals_offset == 0`**: the share computation is `i128::MAX * 1`,
///   which fits in `i128` without overflowing, so the call proceeds to
///   actually attempt transferring `i128::MAX` of the underlying asset.
///   For a classic/native asset (a Stellar Asset Contract), that transfer
///   is rejected by the SAC's own `int64` amount ceiling — a limit
///   entirely outside the vault's control, so this case does **not**
///   confirm the vault's own overflow protection. For a genuine custom
///   Soroban token asset (confirmed by checking it has its own uploaded
///   Wasm, i.e. it isn't a SAC), the rejection is instead an ordinary
///   insufficient-balance error on the depositor's account — also not an
///   overflow demonstration.
///
/// An earlier version of this check's detail string unconditionally
/// claimed the SAC/native-XLM explanation regardless of `decimals_offset`
/// or the actual underlying asset — which is simply wrong for any vault
/// with `decimals_offset >= 1` (this was true even for the already-tested
/// Vault A, `decimals_offset = 6`) or one using a non-SAC custom asset.
/// This was caught by testing a vault combining both (`decimals_offset =
/// 3`, a custom Soroban token) as a deliberate blind generalization test.
pub async fn check_overflow_protection(target: &TargetRead, deployer_account: &str) -> CheckResult {
    let name = "overflow_protection".to_string();

    let CopySource { wasm_hash, underlying_asset, decimals_offset, from_mainnet, deployer, .. } = match target {
        Ok(source) => source.clone(),
        Err(stop) => return stop.clone().finish(name, |m| m.to_string()),
    };

    let constructor_args = vec![
        "--name".to_string(),
        "Overflow Test Vault".to_string(),
        "--symbol".to_string(),
        "OVFCHK".to_string(),
        "--asset".to_string(),
        underlying_asset.clone(),
        "--decimals_offset".to_string(),
        decimals_offset.to_string(),
    ];

    let vault_id = match deploy_checked(from_mainnet, deployer.as_deref(), &wasm_hash, deployer_account, &constructor_args).await {
        Ok(id) => id,
        Err(e) => {
            return e.finish(name, |e| format!(
                    "could not deploy a fresh vault instance for the overflow test: {e}"
                ))
        }
    };

    let extreme_deposit_args = vec![
        "--assets".to_string(),
        i128::MAX.to_string(),
        "--receiver".to_string(),
        deployer_account.to_string(),
        "--from".to_string(),
        deployer_account.to_string(),
        "--operator".to_string(),
        deployer_account.to_string(),
    ];

    let deposit_result =
        invoke_contract(&vault_id, "deposit", &extreme_deposit_args, deployer_account).await;
    // A deposit stopped by the per-command limit is not a rejection by the vault.
    if matches!(&deposit_result, Err(e) if e.is_timeout()) {
        return timed_out_stop("deposit", deployer_account).finish(name, |m| m.to_string());
    }

    // Regardless of what happened above, confirm the vault's state is
    // still sane — a clean rejection must leave no partial/corrupted
    // state behind.
    let total_assets_after = match read_total_assets(&vault_id, deployer_account).await {
        Ok(amount) => amount,
        Err(detail) => {
            let outcome = match &deposit_result {
                Ok(v) => format!("unexpectedly SUCCEEDED, returned {v}"),
                Err(e) => format!("failed as expected ({e})"),
            };
            return detail.finish(name, |detail| format!(
                    "deposit(assets=i128::MAX) {outcome}; additionally could not read \
                     total_assets afterwards to confirm clean state: {detail}"
                ));
        }
    };

    match deposit_result {
        Ok(shares) => CheckResult::fail(name, format!(
                "Finding: deposit(assets=i128::MAX) unexpectedly SUCCEEDED and minted \
                 {shares} shares on fresh vault {vault_id} (total_assets afterwards: \
                 {total_assets_after}) — an extreme input should be rejected cleanly, not \
                 accepted with an unexpected result"
            )),
        Err(e) if total_assets_after != 0 => CheckResult::fail(name, format!(
                "Finding: deposit(assets=i128::MAX) failed as expected ({e}), but \
                 total_assets on {vault_id} is {total_assets_after} instead of 0 — the failed \
                 transaction left behind corrupted/partial state"
            )),
        Err(e) => {
            let layer_detail = if decimals_offset >= 1 {
                format!(
                    "this vault's decimals_offset={decimals_offset} means preview_deposit() \
                     computes assets * 10^{decimals_offset}, which overflows i128 for \
                     assets=i128::MAX regardless of the underlying asset — so this IS the \
                     vault's own checked-arithmetic overflow protection (stellar-tokens' \
                     mul_div_with_rounding, which panics rather than truncating), confirmed \
                     before any asset transfer was even attempted"
                )
            } else {
                // decimals_offset == 0: assets * 10^0 = assets, so i128::MAX fits without
                // overflowing the vault's own math, and the call proceeds to actually attempt
                // transferring i128::MAX of the underlying asset. Whether that transfer itself
                // hits a ceiling depends on whether the asset is a classic Stellar Asset
                // Contract (has no Wasm of its own) or a genuine custom Soroban token.
                match fetch_wasm_hash(&underlying_asset).await {
                    Err(_) => "at decimals_offset=0, the vault's own share math does not \
                        overflow for i128::MAX (shares = assets exactly), so this failure is \
                        instead triggered by the classic Stellar Asset Contract's own int64 \
                        amount ceiling (\"spent amount is too large for an i64\") on the \
                        underlying asset transfer — a limit outside the vault's control, NOT a \
                        demonstration of the vault's own overflow protection"
                        .to_string(),
                    Ok(_) => "at decimals_offset=0, the vault's own share math does not \
                        overflow for i128::MAX (shares = assets exactly), and the underlying \
                        asset is a genuine custom Soroban token (confirmed to have its own \
                        uploaded Wasm, i.e. not a Stellar Asset Contract) rather than one with \
                        an int64 ceiling — so this failure is most likely an ordinary \
                        insufficient-balance rejection on the depositor's account, NOT an \
                        overflow demonstration of any kind"
                        .to_string(),
                }
            };

            // A bare "exit code Some(1): <no stderr output>" says nothing a reader can
            // use (rpc.rs runs `stellar` with --quiet), so say it plainly instead.
            let rejection = match e.error_text() {
                Some(text) if text.trim().is_empty() => {
                    "rejected by the network, with no error text".to_string()
                }
                _ => e.to_string(),
            };

            // At decimals_offset == 0 the PASS does not show the vault's own overflow
            // protection, so lead with that. Status and PASS/FAIL criteria are unchanged.
            let lead = if decimals_offset >= 1 {
                String::new()
            } else {
                "NOTE: this does not test the vault's own overflow protection. ".to_string()
            };

            CheckResult::pass(name, format!(
                    "{lead}deposit(assets=i128::MAX) on fresh vault {vault_id} failed cleanly \
                     ({rejection}), and total_assets remained 0 — no wrong result \
                     observed. {layer_detail}."
                ))
        }
    }
}

/// Simulates the two rounding-direction scenarios from the exploratory
/// analysis against a **freshly deployed** vault instance, at a
/// deliberately fractional share:asset ratio (so there is an actual
/// remainder to observe the rounding direction of).
///
/// Scenario:
/// 1. Deploy a fresh vault (`decimals_offset = 0`, given `underlying_asset`).
/// 2. Seed deposit (1000) to establish an initial 1:1 supply.
/// 3. Direct donation (500), breaking the ratio to `total_assets:total_supply
///    = 1500:1000` (2:3), so subsequent conversions have a real remainder.
/// 4. **Test A** (`deposit()` must round shares DOWN/floor, favoring the
///    vault): compare `preview_deposit(100)` against the shares actually
///    minted by `deposit(100)` — they must match, and both must reflect
///    floor division.
/// 5. **Test B** (`mint()` must round the assets charged UP/ceil,
///    favoring the vault, in contrast to the always-floor idealized rate):
///    compare `preview_mint(100)` and the assets actually pulled by
///    `mint(shares=100)` — they must match each other, AND must be
///    strictly greater than `convert_to_assets(100)` (the idealized,
///    always-floor conversion), proving the rounding directions are
///    deliberately different rather than accidentally identical.
///
/// # Pass/fail criteria
///
/// PASS only if both Test A and Test B hold exactly; FAIL with a specific
/// detail identifying which comparison broke.
pub async fn check_rounding_direction(target: &TargetRead, deployer_account: &str) -> CheckResult {
    let name = "rounding_direction".to_string();
    const SEED_DEPOSIT: i128 = 1000;
    const DONATION: i128 = 500;
    const DEPOSIT_TEST_ASSETS: i128 = 100;
    const MINT_TEST_SHARES: i128 = 100;

    let CopySource { wasm_hash, underlying_asset, decimals_offset, from_mainnet, deployer, .. } = match target {
        Ok(source) => source.clone(),
        Err(stop) => return stop.clone().finish(name, |m| m.to_string()),
    };

    let constructor_args = vec![
        "--name".to_string(),
        "Rounding Test Vault".to_string(),
        "--symbol".to_string(),
        "RNDCHK".to_string(),
        "--asset".to_string(),
        underlying_asset.clone(),
        "--decimals_offset".to_string(),
        decimals_offset.to_string(),
    ];

    let vault_id = match deploy_checked(from_mainnet, deployer.as_deref(), &wasm_hash, deployer_account, &constructor_args).await {
        Ok(id) => id,
        Err(e) => {
            return e.finish(name, |e| format!("could not deploy a fresh vault instance for the rounding test: {e}"))
        }
    };

    let seed_args = vec![
        "--assets".to_string(),
        SEED_DEPOSIT.to_string(),
        "--receiver".to_string(),
        deployer_account.to_string(),
        "--from".to_string(),
        deployer_account.to_string(),
        "--operator".to_string(),
        deployer_account.to_string(),
    ];
    if let Err(e) = invoke_checked(&vault_id, "deposit", &seed_args, deployer_account, false).await {
        return e.finish(name, |e| format!("seed deposit failed on {vault_id}: {e}"));
    }

    let donation_args = vec![
        "--from".to_string(),
        deployer_account.to_string(),
        "--to".to_string(),
        vault_id.clone(),
        "--amount".to_string(),
        DONATION.to_string(),
    ];
    if let Err(e) =
        invoke_checked(&underlying_asset, "transfer", &donation_args, deployer_account, false).await
    {
        return e.finish(name, |e| format!("donation transfer to {vault_id} failed: {e}"));
    }

    // --- Test A: deposit() must floor, matching preview_deposit() ---
    let preview_deposit_shares = match invoke_checked(
        &vault_id,
        "preview_deposit",
        &["--assets".to_string(), DEPOSIT_TEST_ASSETS.to_string()],
        deployer_account,
        false,
    )
    .await
    {
        Ok(value) => match parse_non_negative_i128(&value) {
            Some(amount) => amount,
            None => {
                return CheckResult::fail(name, format!(
                        "preview_deposit on {vault_id} returned an unexpected value: {value}"
                    ))
            }
        },
        Err(e) => {
            return e.finish(name, |e| format!("preview_deposit failed on {vault_id}: {e}"))
        }
    };

    let deposit_args = vec![
        "--assets".to_string(),
        DEPOSIT_TEST_ASSETS.to_string(),
        "--receiver".to_string(),
        deployer_account.to_string(),
        "--from".to_string(),
        deployer_account.to_string(),
        "--operator".to_string(),
        deployer_account.to_string(),
    ];
    let actual_deposit_shares =
        match invoke_checked(&vault_id, "deposit", &deposit_args, deployer_account, false).await {
            Ok(value) => match parse_non_negative_i128(&value) {
                Some(amount) => amount,
                None => {
                    return CheckResult::fail(name, format!(
                            "deposit on {vault_id} returned an unexpected value: {value}"
                        ))
                }
            },
            Err(e) => {
                return e.finish(name, |e| format!("deposit failed on {vault_id}: {e}"))
            }
        };

    if actual_deposit_shares != preview_deposit_shares {
        return CheckResult::fail(name, format!(
                "Test A failed: actual deposit() shares ({actual_deposit_shares}) does not \
                 match preview_deposit() ({preview_deposit_shares}) on {vault_id}"
            ));
    }

    // --- Test B: mint() must ceil, matching preview_mint() and strictly
    //     exceeding the always-floor convert_to_assets() ---
    let preview_mint_assets = match invoke_checked(
        &vault_id,
        "preview_mint",
        &["--shares".to_string(), MINT_TEST_SHARES.to_string()],
        deployer_account,
        false,
    )
    .await
    {
        Ok(value) => match parse_non_negative_i128(&value) {
            Some(amount) => amount,
            None => {
                return CheckResult::fail(name, format!(
                        "preview_mint on {vault_id} returned an unexpected value: {value}"
                    ))
            }
        },
        Err(e) => {
            return e.finish(name, |e| format!("preview_mint failed on {vault_id}: {e}"))
        }
    };

    let idealized_assets = match invoke_checked(
        &vault_id,
        "convert_to_assets",
        &["--shares".to_string(), MINT_TEST_SHARES.to_string()],
        deployer_account,
        false,
    )
    .await
    {
        Ok(value) => match parse_non_negative_i128(&value) {
            Some(amount) => amount,
            None => {
                return CheckResult::fail(name, format!(
                        "convert_to_assets on {vault_id} returned an unexpected value: {value}"
                    ))
            }
        },
        Err(e) => {
            return e.finish(name, |e| format!("convert_to_assets failed on {vault_id}: {e}"))
        }
    };

    let mint_args = vec![
        "--shares".to_string(),
        MINT_TEST_SHARES.to_string(),
        "--receiver".to_string(),
        deployer_account.to_string(),
        "--from".to_string(),
        deployer_account.to_string(),
        "--operator".to_string(),
        deployer_account.to_string(),
    ];
    let actual_mint_assets =
        match invoke_checked(&vault_id, "mint", &mint_args, deployer_account, false).await {
            Ok(value) => match parse_non_negative_i128(&value) {
                Some(amount) => amount,
                None => {
                    return CheckResult::fail(name, format!("mint on {vault_id} returned an unexpected value: {value}"))
                }
            },
            Err(e) => {
                return e.finish(name, |e| format!("mint failed on {vault_id}: {e}"))
            }
        };

    if actual_mint_assets != preview_mint_assets {
        return CheckResult::fail(name, format!(
                "Test B failed: actual mint() assets pulled ({actual_mint_assets}) does not \
                 match preview_mint() ({preview_mint_assets}) on {vault_id}"
            ));
    }

    if actual_mint_assets <= idealized_assets {
        return CheckResult::fail(name, format!(
                "Test B failed: mint() assets pulled ({actual_mint_assets}) is not strictly \
                 greater than the idealized convert_to_assets() ({idealized_assets}) on \
                 {vault_id} at a fractional ratio — mint() should round UP (ceil), charging the \
                 user strictly more, distinct from the always-floor idealized rate"
            ));
    }

    CheckResult::pass(name, format!(
            "fresh vault {vault_id} at fractional ratio (seed {SEED_DEPOSIT} + donation \
             {DONATION}): Test A — deposit({DEPOSIT_TEST_ASSETS}) minted \
             {actual_deposit_shares} shares matching preview_deposit() (floor, favors vault); \
             Test B — mint({MINT_TEST_SHARES} shares) pulled {actual_mint_assets} assets \
             matching preview_mint() (ceil) and strictly greater than the idealized \
             convert_to_assets() ({idealized_assets}) — at this ratio, rounding favored the vault \
             in both directions tested"
        ))
}

/// Probes the vault's access-control (allowance) enforcement on
/// operator-initiated `withdraw()` calls against a **freshly deployed**
/// vault instance (built from `target_vault`'s own resolved wasm hash,
/// underlying asset, and decimals_offset), replicating the exploratory
/// experiment:
///
/// 1. Deploy a fresh vault and have `owner_account` seed-deposit shares.
/// 2. `operator_account` attempts `withdraw()` on the owner's behalf
///    **without any prior `approve()`** — must fail (insufficient
///    allowance).
/// 3. Owner `approve()`s the operator for a limited share allowance,
///    sized from `preview_withdraw()` rather than a hardcoded share
///    count, so it stays sensible at any decimals_offset.
/// 4. Operator withdraws WITHIN that allowance — must succeed, and the
///    allowance must decrease by exactly the shares spent (not reset to
///    `0`, not left unchanged).
/// 5. Operator attempts to withdraw MORE than the remaining allowance —
///    must fail, and the allowance must remain untouched (a failed
///    transaction must not partially spend allowance).
///
/// # Pass/fail criteria
///
/// PASS only if all steps behave exactly as above; FAIL with a specific
/// detail identifying which step diverged. An unauthorized withdrawal
/// succeeding (step 2 or step 5) is the most severe possible finding.
pub async fn check_access_control_probing(
    target: &TargetRead,
    owner_account: &str,
    operator_account: &str,
    token_args: &TokenArgs,
) -> CheckResult {
    let name = "access_control_probing".to_string();
    const SEED_DEPOSIT: i128 = 10_000_000;
    const UNAUTHORIZED_WITHDRAW: i128 = 500_000;
    const WITHDRAW_WITHIN_ALLOWANCE: i128 = 500_000;
    // Multiplier (not a fixed share count) for the second withdraw attempt,
    // so its required shares clearly exceed the remaining allowance
    // regardless of the vault's decimals_offset / share:asset scale.
    const EXCEEDING_ASSET_MULTIPLIER: i128 = 3;
    const LIVE_UNTIL_LEDGER_HORIZON: u32 = 500_000;

    let CopySource { wasm_hash, underlying_asset, decimals_offset, from_mainnet, deployer, .. } = match target {
        Ok(source) => source.clone(),
        Err(stop) => return stop.clone().finish(name, |m| m.to_string()),
    };

    // The clone runs the target's Wasm, so approve/allowance take the names
    // the target's spec declares (read once in preflight). Checked before
    // anything is deployed, and after the shared target reads, so a vault this
    // check does not cover for another reason keeps that reason.
    let token_names = match token_args {
        Ok(names) => names,
        Err(why) => return token_interface_mismatch(name, why),
    };

    let constructor_args = vec![
        "--name".to_string(),
        "Access Control Test Vault".to_string(),
        "--symbol".to_string(),
        "ACLCHK".to_string(),
        "--asset".to_string(),
        underlying_asset,
        "--decimals_offset".to_string(),
        decimals_offset.to_string(),
    ];

    let vault_id = match deploy_checked(from_mainnet, deployer.as_deref(), &wasm_hash, owner_account, &constructor_args).await {
        Ok(id) => id,
        Err(e) => {
            return e.finish(name, |e| format!(
                    "could not deploy a fresh vault instance for the access-control probe: {e}"
                ))
        }
    };

    let seed_args = vec![
        "--assets".to_string(),
        SEED_DEPOSIT.to_string(),
        "--receiver".to_string(),
        owner_account.to_string(),
        "--from".to_string(),
        owner_account.to_string(),
        "--operator".to_string(),
        owner_account.to_string(),
    ];
    if let Err(e) = invoke_checked(&vault_id, "deposit", &seed_args, owner_account, false).await {
        return e.finish(name, |e| format!("owner seed deposit failed on {vault_id}: {e}"));
    }

    // --- Step 1: unauthorized withdraw (0 allowance) must fail ---
    let unauthorized_args = vec![
        "--assets".to_string(),
        UNAUTHORIZED_WITHDRAW.to_string(),
        "--receiver".to_string(),
        operator_account.to_string(),
        "--owner".to_string(),
        owner_account.to_string(),
        "--operator".to_string(),
        operator_account.to_string(),
    ];
    let unauthorized = invoke_contract(&vault_id, "withdraw", &unauthorized_args, operator_account).await;
    // A withdraw stopped by the per-command limit is not a rejection by the vault.
    if matches!(&unauthorized, Err(e) if e.is_timeout()) {
        return timed_out_stop("withdraw", operator_account).finish(name, |m| m.to_string());
    }
    if let Ok(shares) = unauthorized {
        return CheckResult::fail(name, format!(
                "Finding: operator withdrew {shares} shares from owner on {vault_id} \
                 WITHOUT any prior approve() — access control was not enforced"
            ));
    }

    // Determine how many shares WITHDRAW_WITHIN_ALLOWANCE actually requires
    // at this vault's current ratio/decimals_offset, so the approved
    // allowance is set in proportion rather than a hardcoded share count
    // that would only make sense at decimals_offset=0.
    let shares_needed_for_within = match call_preview(
        &vault_id,
        owner_account,
        "preview_withdraw",
        "assets",
        WITHDRAW_WITHIN_ALLOWANCE,
    )
    .await
    {
        Ok(amount) => amount,
        Err(detail) => {
            return detail.finish(name, |detail| format!(
                    "could not compute preview_withdraw on {vault_id} to size the allowance: \
                     {detail}"
                ))
        }
    };
    let approved_allowance = shares_needed_for_within.saturating_mul(2);

    // --- Step 2: owner approves operator for a limited allowance ---
    let current_ledger = match ledger_checked().await {
        Ok(seq) => seq,
        Err(e) => {
            return e.finish(name, |e| format!(
                    "could not fetch current ledger sequence to compute a valid \
                     live_until_ledger for approve() on {vault_id}: {e}"
                ))
        }
    };
    let live_until_ledger = current_ledger + LIVE_UNTIL_LEDGER_HORIZON;

    let approve_args =
        approve_args(token_names, owner_account, operator_account, approved_allowance, live_until_ledger);
    if let Err(e) = invoke_checked(&vault_id, "approve", &approve_args, owner_account, false).await {
        return e.finish(name, |e| format!("owner approve() failed on {vault_id}: {e}"));
    }

    // --- Step 3: withdraw within the allowance must succeed, decrementing
    //     the allowance by exactly the shares spent ---
    let within_args = vec![
        "--assets".to_string(),
        WITHDRAW_WITHIN_ALLOWANCE.to_string(),
        "--receiver".to_string(),
        operator_account.to_string(),
        "--owner".to_string(),
        owner_account.to_string(),
        "--operator".to_string(),
        operator_account.to_string(),
    ];
    let shares_spent =
        match invoke_checked(&vault_id, "withdraw", &within_args, operator_account, false).await {
            Ok(value) => match parse_non_negative_i128(&value) {
                Some(amount) => amount,
                None => {
                    return CheckResult::fail(name, format!(
                            "authorized withdraw on {vault_id} returned an unexpected value: \
                             {value}"
                        ))
                }
            },
            Err(e) => {
                return e.finish(name, |e| format!(
                        "authorized withdraw within allowance unexpectedly failed on \
                         {vault_id}: {e}"
                    ))
            }
        };

    let allowance_args = allowance_args(token_names, owner_account, operator_account);
    let allowance_after_spend =
        match invoke_checked(&vault_id, "allowance", &allowance_args, owner_account, false).await {
            Ok(value) => match parse_non_negative_i128(&value) {
                Some(amount) => amount,
                None => {
                    return CheckResult::fail(name, format!(
                            "allowance query on {vault_id} returned an unexpected value: {value}"
                        ))
                }
            },
            Err(e) => {
                return e.finish(name, |e| format!("allowance query failed on {vault_id}: {e}"))
            }
        };

    let expected_remaining = approved_allowance - shares_spent;
    if allowance_after_spend != expected_remaining {
        return CheckResult::fail(name, format!(
                "Finding: after operator spent {shares_spent} shares of a \
                 {approved_allowance}-share allowance on {vault_id}, remaining allowance is \
                 {allowance_after_spend}, expected {expected_remaining} — allowance was not \
                 decremented correctly (reset to 0, left unchanged, or otherwise wrong)"
            ));
    }

    // --- Step 4: withdraw exceeding the remaining allowance must fail,
    //     leaving the allowance untouched ---
    let withdraw_exceeding_assets = WITHDRAW_WITHIN_ALLOWANCE.saturating_mul(EXCEEDING_ASSET_MULTIPLIER);
    let exceeding_args = vec![
        "--assets".to_string(),
        withdraw_exceeding_assets.to_string(),
        "--receiver".to_string(),
        operator_account.to_string(),
        "--owner".to_string(),
        owner_account.to_string(),
        "--operator".to_string(),
        operator_account.to_string(),
    ];
    let exceeding = invoke_contract(&vault_id, "withdraw", &exceeding_args, operator_account).await;
    // A withdraw stopped by the per-command limit is not a rejection by the vault.
    if matches!(&exceeding, Err(e) if e.is_timeout()) {
        return timed_out_stop("withdraw", operator_account).finish(name, |m| m.to_string());
    }
    if let Ok(shares) = exceeding {
        return CheckResult::fail(name, format!(
                "Finding: operator withdrew {shares} shares on {vault_id} exceeding the \
                 remaining allowance of {allowance_after_spend} — allowance limit was not \
                 enforced"
            ));
    }

    let allowance_final =
        match invoke_checked(&vault_id, "allowance", &allowance_args, owner_account, false).await {
            Ok(value) => match parse_non_negative_i128(&value) {
                Some(amount) => amount,
                None => {
                    return CheckResult::fail(name, format!(
                            "final allowance query on {vault_id} returned an unexpected value: \
                             {value}"
                        ))
                }
            },
            Err(e) => {
                return e.finish(name, |e| format!("final allowance query failed on {vault_id}: {e}"))
            }
        };

    if allowance_final != allowance_after_spend {
        return CheckResult::fail(name, format!(
                "Finding: allowance on {vault_id} changed from {allowance_after_spend} to \
                 {allowance_final} after a REJECTED over-allowance withdraw attempt — a failed \
                 transaction must not partially spend allowance"
            ));
    }

    CheckResult::pass(name, format!(
            "fresh vault {vault_id} (decimals_offset={decimals_offset}): unauthorized withdraw \
             (no approval) correctly rejected; after owner approved operator for \
             {approved_allowance} shares, operator withdrew {shares_spent} shares (allowance \
             {approved_allowance} -> {allowance_after_spend}, decremented exactly); operator's \
             over-allowance withdraw attempt of {withdraw_exceeding_assets} assets (requiring \
             more shares than the remaining {allowance_after_spend}-share allowance) correctly \
             rejected with allowance left untouched at {allowance_final}"
        ))
}

/// `reason_code` when the target's `approve`/`allowance` cannot be called the
/// way `access_control_probing` needs.
const TOKEN_INTERFACE_MISMATCH: &str = "token_interface_mismatch";

/// The NOT_APPLICABLE result when `approve`/`allowance` do not fit, or the
/// spec they would be read from could not be read. `why` says which.
fn token_interface_mismatch(name: String, why: &str) -> CheckResult {
    CheckResult::not_applicable(
        name,
        TOKEN_INTERFACE_MISMATCH,
        format!(
            "this check calls approve(owner, spender, amount, expiry) and allowance(owner, \
             spender) on its copy of the vault, using the parameter names the target declares \
             (the Stellar CLI takes named arguments only). {why} No finding about the vault."
        ),
    )
}

/// `approve` arguments under the target's own names, by position: owner,
/// spender, amount, expiry. With OpenZeppelin's names this is exactly the
/// list the check has always passed.
fn approve_args(
    names: &TokenArgNames,
    owner: &str,
    spender: &str,
    amount: i128,
    expiry_ledger: u32,
) -> Vec<String> {
    let values = [owner.to_string(), spender.to_string(), amount.to_string(), expiry_ledger.to_string()];
    names.approve.iter().zip(values).flat_map(|(n, v)| [format!("--{n}"), v]).collect()
}

/// `allowance` arguments under the target's own names: owner, spender.
fn allowance_args(names: &TokenArgNames, owner: &str, spender: &str) -> Vec<String> {
    let values = [owner.to_string(), spender.to_string()];
    names.allowance.iter().zip(values).flat_map(|(n, v)| [format!("--{n}"), v]).collect()
}

/// Calls `total_assets()` and parses it as a non-negative `i128`. A failed
/// call becomes a [`Stop`] (see [`invoke_checked`]); a reply that is not a
/// non-negative number is a `Stop::Fail`.
async fn read_total_assets(contract_id: &str, source_account: &str) -> Result<i128, Stop> {
    read_total_assets_by(contract_id, &Caller::Send(source_account)).await
}

/// [`read_total_assets`] for any [`Caller`].
async fn read_total_assets_by(contract_id: &str, caller: &Caller<'_>) -> Result<i128, Stop> {
    match call_checked(caller, contract_id, "total_assets", &[], false).await {
        Ok(value) => parse_non_negative_i128(&value).ok_or_else(|| {
            Stop::Fail(format!("total_assets returned a non-numeric or negative value: {value}"))
        }),
        Err(e) => Err(e.wrap_fail(|e| format!("invoke_contract failed: {e}"))),
    }
}

/// Calls `total_supply()` and parses it as a non-negative `i128` (vault shares).
async fn read_total_supply(contract_id: &str, source_account: &str) -> Result<i128, Stop> {
    match invoke_checked(contract_id, "total_supply", &[], source_account, false).await {
        Ok(value) => parse_non_negative_i128(&value).ok_or_else(|| {
            Stop::Fail(format!("total_supply returned a non-numeric or negative value: {value}"))
        }),
        Err(e) => Err(e.wrap_fail(|e| format!("total_supply invoke failed: {e}"))),
    }
}

/// Calls a SEP-56 limit function (`max_deposit`, `max_mint` with `--receiver`;
/// `max_withdraw`, `max_redeem` with `--owner`) for `account` and parses the
/// result as a non-negative `i128`. Assets for deposit/withdraw, shares for
/// mint/redeem.
async fn read_max(
    contract_id: &str,
    account: &str,
    function_name: &str,
    arg_name: &str,
) -> Result<i128, Stop> {
    read_max_by(contract_id, &Caller::Send(account), function_name, arg_name).await
}

/// [`read_max`] for any [`Caller`]; the limit is asked for the caller's own
/// address.
async fn read_max_by(
    contract_id: &str,
    caller: &Caller<'_>,
    function_name: &str,
    arg_name: &str,
) -> Result<i128, Stop> {
    let args = vec![format!("--{arg_name}"), caller.address().to_string()];
    match call_checked(caller, contract_id, function_name, &args, false).await {
        Ok(value) => parse_non_negative_i128(&value).ok_or_else(|| {
            Stop::Fail(format!("{function_name} returned a non-numeric or negative value: {value}"))
        }),
        Err(e) => Err(e.wrap_fail(|e| format!("{function_name} invoke failed: {e}"))),
    }
}

/// What a temporary copy of the target is deployed from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopySource {
    pub wasm_hash: String,
    pub underlying_asset: String,
    /// `decimals()` of the target's own underlying asset.
    pub asset_decimals: u32,
    pub decimals_offset: u32,
    /// The code came from a Mainnet vault (see `mainnet_copy.rs`).
    pub from_mainnet: bool,
    /// The account that deploys all four copies; `None`: each check's own.
    pub deployer: Option<String>,
}

/// The target reads shared by the 4 security checks. An `Err` is why no copy
/// can be deployed, and becomes the result of each of the four.
pub type TargetRead = Result<CopySource, Stop>;

/// Pause before the target reads are tried a second time.
const READ_RETRY_PAUSE: std::time::Duration = std::time::Duration::from_millis(if cfg!(test) { 1 } else { 3000 });

/// [`resolve_target_vault`] for the 4 security checks together: made once per
/// run, before they start, and its result is handed to each of them.
///
/// When it ends for a reason that is likely to pass (see [`is_transient`]) it
/// is tried once more after a short pause; the second result stands. Every step
/// is a read, so repeating it changes nothing.
pub async fn read_target(
    target_vault: &str,
    caller_account: &str,
    simulate_target_reads: bool,
    constructor: &Constructor,
) -> TargetRead {
    let testnet = crate::net::testnet_flags();
    let caller = if simulate_target_reads {
        Caller::Simulate { source: caller_account, network: &testnet }
    } else {
        Caller::Send(caller_account)
    };
    read_twice(target_vault, &caller, &testnet, constructor).await
}

/// [`read_target`] for a vault on Mainnet: the same reads as simulations with
/// `--send=no` from the public key `source`. The constructor was compared
/// before (`mainnet_copy::prepare`). The asset in the result is the Mainnet
/// one; nothing can be deployed from it as it is.
pub async fn read_mainnet_target(target_vault: &str, source: &str, network: &[String]) -> TargetRead {
    read_twice(target_vault, &Caller::Simulate { source, network }, network, &Constructor::Unknown).await
}

async fn read_twice(target_vault: &str, caller: &Caller<'_>, network: &[String], constructor: &Constructor) -> TargetRead {
    match resolve_target_vault(target_vault, caller, network, constructor).await {
        Err(stop) if is_transient(&stop) => {
            tokio::time::sleep(READ_RETRY_PAUSE).await;
            resolve_target_vault(target_vault, caller, network, constructor).await
        }
        other => other,
    }
}

/// True for a read that failed because the RPC was not reached or answered
/// HTTP 429, and for one that failed without any error text (seen on Testnet
/// for single reads that worked when repeated). A command stopped by the time
/// limit is not repeated.
fn is_transient(stop: &Stop) -> bool {
    match stop {
        Stop::Inconclusive { reason: "network_error" | "rpc_rate_limited" | READ_FAILED, .. } => true,
        Stop::Inconclusive { reason: "unclassified_error", raw, .. } => raw.is_none(),
        _ => false,
    }
}

/// Resolves the wasm hash, underlying asset, and actual `decimals_offset`
/// of `target_vault`, so the self-contained adversarial checks can deploy
/// their own throwaway instances that match the *exact* configuration of
/// whatever vault is actually being checked, instead of a hardcoded
/// reference (`decimals_offset = 0`).
///
/// The vault contract doesn't expose its decimals offset directly, so it's
/// derived as `vault.decimals() - underlying_asset.decimals()` — this
/// holds because the vault's `decimals()` is defined as the underlying
/// asset's decimals plus the offset.
///
/// Returns a [`Stop`] on failure, so callers end the check cleanly rather than
/// panicking. Which status it carries depends on why: a missing `query_asset`
/// or asset `decimals()`, an offset that cannot be derived, or a target with
/// no Wasm of its own is `NotApplicable`; an unreachable network or an
/// unclassified failure is `Inconclusive`; the other failures stay `Fail`.
///
/// In a read-only mode `caller` simulates with `--send=no`, so no `invoke`
/// reaches the target without it. `network` is the one the hash is read on.
///
/// Last, `constructor` (from the preflight spec read) is compared with the
/// arguments the checks can pass. A copy that could not be constructed is
/// `Inconclusive` `constructor_mismatch` here, before anything is deployed.
async fn resolve_target_vault(
    target_vault: &str,
    caller: &Caller<'_>,
    network: &[String],
    constructor: &Constructor,
) -> TargetRead {
    let wasm_hash = wasm_hash_checked(target_vault, network).await?;

    // `query_asset` is not part of SEP-56; a vault without it is a design this
    // check does not cover, not a vault that failed.
    let underlying_asset =
        match call_checked_once(caller, target_vault, "query_asset", &[], true).await {
            Ok(value) => match value.as_str() {
                Some(s) => s.to_string(),
                None => {
                    return Err(Stop::Fail(format!(
                        "query_asset on {target_vault} returned an unexpected value: {value}"
                    )))
                }
            },
            Err(e) => {
                return Err(e.wrap_fail(|e| {
                    format!("could not query underlying asset from target vault {target_vault}: {e}")
                }))
            }
        };

    let vault_decimals =
        match call_checked_once(caller, target_vault, "decimals", &[], false).await {
            Ok(value) => parse_u32(&value).ok_or_else(|| {
                Stop::Fail(format!(
                    "decimals() on {target_vault} returned an unexpected value: {value}"
                ))
            })?,
            Err(e) => {
                return Err(e.wrap_fail(|e| {
                    format!("could not query decimals() from target vault {target_vault}: {e}")
                }))
            }
        };

    // `decimals` on the underlying asset is a token function the tool calls, not
    // part of SEP-56; an asset without it is treated like a missing `query_asset`.
    let asset_decimals =
        match call_checked_once(caller, &underlying_asset, "decimals", &[], true).await {
            Ok(value) => parse_u32(&value).ok_or_else(|| {
                Stop::Fail(format!(
                    "decimals() on underlying asset {underlying_asset} returned an unexpected \
                     value: {value}"
                ))
            })?,
            Err(e) => {
                return Err(e.wrap_fail(|e| {
                    format!(
                        "could not query decimals() from underlying asset {underlying_asset}: {e}"
                    )
                }))
            }
        };

    let decimals_offset = vault_decimals.checked_sub(asset_decimals).ok_or_else(|| {
        Stop::NotApplicable {
            reason: "not_a_standard_vault",
            detail: format!(
                "the target vault's decimals() ({vault_decimals}) is smaller than its underlying \
                 asset's decimals() ({asset_decimals}), so the decimals offset this check needs \
                 cannot be derived. No finding about the vault."
            ),
            raw: None,
        }
    })?;

    if let Some(why) = constructor.mismatch() {
        return Err(constructor_stop(&why));
    }

    Ok(CopySource { wasm_hash, underlying_asset, asset_decimals, decimals_offset, from_mainnet: false, deployer: None })
}

/// `reason_code` when a temporary copy cannot be constructed with the
/// arguments the tool can pass.
const CONSTRUCTOR_MISMATCH: &str = "constructor_mismatch";

/// The stop for a constructor that does not fit, known from the target's spec.
/// Nothing was deployed. `why` names what the target needs and what the tool
/// can pass.
fn constructor_stop(why: &str) -> Stop {
    Stop::Inconclusive {
        reason: CONSTRUCTOR_MISMATCH,
        detail: format!(
            "this check needs a temporary copy of the vault, and the tool cannot construct one. \
             {why} No copy was deployed. This is a limit of the tool, not a finding about the \
             vault."
        ),
        raw: None,
    }
}

/// Calls a single-argument preview function (`preview_deposit`,
/// `preview_mint`, `preview_withdraw`, or `preview_redeem`) and parses the
/// result as a non-negative `i128`. `arg_name` is the CLI flag name for
/// that function's sole argument (`"assets"` or `"shares"`).
async fn call_preview(
    contract_id: &str,
    source_account: &str,
    function_name: &str,
    arg_name: &str,
    amount: i128,
) -> Result<i128, Stop> {
    call_preview_by(contract_id, &Caller::Send(source_account), function_name, arg_name, amount).await
}

/// [`call_preview`] for any [`Caller`].
async fn call_preview_by(
    contract_id: &str,
    caller: &Caller<'_>,
    function_name: &str,
    arg_name: &str,
    amount: i128,
) -> Result<i128, Stop> {
    let args = vec![format!("--{arg_name}"), amount.to_string()];
    match call_checked(caller, contract_id, function_name, &args, false).await {
        Ok(value) => parse_non_negative_i128(&value).ok_or_else(|| {
            Stop::Fail(format!("{function_name} returned a non-numeric or negative value: {value}"))
        }),
        Err(e) => Err(e.wrap_fail(|e| format!("{function_name} invoke failed: {e}"))),
    }
}

/// The stellar CLI encodes i128 results as JSON strings (e.g. `"100000000"`)
/// to avoid precision loss, but also accept a plain JSON number as a
/// fallback in case that encoding ever changes for values that fit.
fn parse_non_negative_i128(value: &Value) -> Option<i128> {
    let amount = match value {
        Value::String(s) => s.parse::<i128>().ok()?,
        Value::Number(n) => i128::from(n.as_i64()?),
        _ => return None,
    };

    (amount >= 0).then_some(amount)
}

/// Parses a `u32` (e.g. `decimals()`'s return value) from a JSON value,
/// which the stellar CLI encodes as a plain JSON number for types small
/// enough not to risk precision loss.
fn parse_u32(value: &Value) -> Option<u32> {
    match value {
        Value::Number(n) => u32::try_from(n.as_u64()?).ok(),
        Value::String(s) => s.parse::<u32>().ok(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Raw text from the real `stellar` 28.0.0 on testnet (see `rpc.rs`).
    const BALANCE_TEXT: &str = r####"❌ error: transaction simulation failed: HostError: Error(Contract, #100)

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
    const CONSTRUCTOR_TEXT: &str = r####"ℹ️  Deploying contract using wasm hash 67e44a6286e46ab0b0438e3e32fba05fdd5a618412b53086cfa587beb273a0ac
error: unexpected argument '--decimals_offset' found

Usage: __constructor --name <String> --symbol <String> --asset <Address>

For more information, try '--help'."####;
    const MISSING_FUNCTION_TEXT: &str = r####"error: unrecognized subcommand 'query_asset'

Usage: C:\Program Files (x86)\Stellar CLI\stellar.exe contract invoke --id CBLFFTLYJB2YA3DEO4WR7LR33QAAUAVIH5DZQC7Y2GKZ2HW27F652CB7 --source-account carol --network testnet -- [COMMAND]

For more information, try '--help'."####;
    const CONNECT_TEXT: &str = r####"❌ error: client error (Connect)"####;

    fn diag(class: ErrorClass, raw: Option<&str>, retry: RetryNote) -> Diagnosis {
        Diagnosis { class, raw: raw.map(str::to_string), retry }
    }

    fn call(function: &'static str, na_if_missing: bool) -> Subject<'static> {
        Subject::Call { function, account: "alice", na_if_missing }
    }

    fn result_of(stop: Stop, wrap: &'static str) -> CheckResult {
        stop.finish("deposit".to_string(), move |m| format!("{wrap}: {m}"))
    }

    // P1: a proven vault defect, and every failure the tool does not remap, stays a FAIL
    // with its existing text.
    #[test]
    fn p1_a_fail_keeps_its_text_and_has_no_reason_code() {
        let r = result_of(Stop::Fail("shares differ".to_string()), "deposit invoke failed");
        assert_eq!(r.status, CheckStatus::Fail);
        assert_eq!(r.reason_code, None);
        assert_eq!(r.detail, "deposit invoke failed: shares differ");
    }

    // P2
    #[test]
    fn p2_insufficient_balance_is_inconclusive_with_the_raw_error() {
        let d = diag(ErrorClass::InsufficientTokenBalance, Some(BALANCE_TEXT), RetryNote::RetriedFoundText);
        let r = result_of(verdict(&call("deposit", false), &d).unwrap(), "unused");
        assert_eq!(r.status, CheckStatus::Inconclusive);
        assert_eq!(r.reason_code, Some("insufficient_token_balance"));
        assert!(r.detail.contains("test account 'alice'"));
        assert!(r.detail.contains("not a finding about the vault"));
        assert!(r.detail.ends_with(BALANCE_TEXT.trim()) || r.detail.contains("Raw error: "));
        assert!(r.detail.contains("Error(Contract, #100)"));
        // no balance figure is claimed
        assert!(!r.detail.contains("holds"));
        assert!(r.detail.contains("which appears to be insufficient balance"));
    }

    // P3
    #[test]
    fn p3_a_constructor_mismatch_is_inconclusive() {
        let d = diag(ErrorClass::ConstructorMismatch, Some(CONSTRUCTOR_TEXT), RetryNote::NotRetried);
        let r = result_of(verdict(&Subject::Deploy, &d).unwrap(), "unused");
        assert_eq!(r.status, CheckStatus::Inconclusive);
        assert_eq!(r.reason_code, Some("constructor_mismatch"));
        assert!(r.detail.contains("--name, --symbol, --asset, --decimals_offset"));
        assert!(r.detail.contains("No finding about the vault"));
        assert!(r.detail.contains("unexpected argument '--decimals_offset' found"));
    }

    #[test]
    fn p3_other_deploy_failures_are_inconclusive() {
        let net = diag(ErrorClass::Network, Some(CONNECT_TEXT), RetryNote::NotRetried);
        let r = result_of(verdict(&Subject::Deploy, &net).unwrap(), "unused");
        assert_eq!((r.status, r.reason_code), (CheckStatus::Inconclusive, Some("network_error")));

        let silent = diag(ErrorClass::Unclassified, None, RetryNote::NotRetried);
        let r = result_of(verdict(&Subject::Deploy, &silent).unwrap(), "unused");
        assert_eq!((r.status, r.reason_code), (CheckStatus::Inconclusive, Some("unclassified_error")));
        assert!(r.detail.contains("No error text was available."));
    }

    // P4
    #[test]
    fn p4_a_missing_non_sep56_function_is_not_applicable() {
        let d = diag(ErrorClass::NotAStandardVault, Some(MISSING_FUNCTION_TEXT), RetryNote::NotRetried);
        let r = result_of(verdict(&call("query_asset", true), &d).unwrap(), "unused");
        assert_eq!(r.status, CheckStatus::NotApplicable);
        assert_eq!(r.reason_code, Some("not_a_standard_vault"));
        assert!(r.detail.contains("(query_asset)"));
        assert!(r.detail.contains("unrecognized subcommand 'query_asset'"));
    }

    #[test]
    fn p4_no_wasm_of_its_own_is_not_applicable_and_a_network_error_is_inconclusive() {
        let d = diag(ErrorClass::NotAStandardVault, Some("error: cannot fetch wasm"), RetryNote::NotRetried);
        let r = result_of(verdict(&Subject::WasmHash, &d).unwrap(), "unused");
        assert_eq!((r.status, r.reason_code), (CheckStatus::NotApplicable, Some("not_a_standard_vault")));
        let n = diag(ErrorClass::Network, Some(CONNECT_TEXT), RetryNote::RetriedFoundText);
        let r = result_of(verdict(&Subject::WasmHash, &n).unwrap(), "unused");
        assert_eq!((r.status, r.reason_code), (CheckStatus::Inconclusive, Some("network_error")));
    }

    // P5
    #[test]
    fn p5_a_network_error_anywhere_is_inconclusive() {
        let d = diag(ErrorClass::Network, Some(CONNECT_TEXT), RetryNote::RetriedFoundText);
        for function in ["deposit", "total_assets", "preview_mint", "allowance"] {
            let r = result_of(verdict(&call(function, false), &d).unwrap(), "unused");
            assert_eq!((r.status, r.reason_code), (CheckStatus::Inconclusive, Some("network_error")));
            assert!(r.detail.contains(&format!("the call to {function}()")));
            assert!(r.detail.contains("Run again later."));
        }
    }

    // P5b: a timeout or an HTTP 429 from the RPC is never a FAIL.
    #[test]
    fn p5b_a_timeout_or_a_rate_limit_is_inconclusive_everywhere() {
        let t = diag(ErrorClass::Timeout, None, RetryNote::NotRetried);
        let l = diag(ErrorClass::RateLimited, Some("❌ error: Request rejected `429`"), RetryNote::RetriedFoundText);
        for subject in [call("deposit", false), call("query_asset", true), Subject::Deploy, Subject::WasmHash] {
            let r = result_of(verdict(&subject, &t).unwrap(), "unused");
            assert_eq!((r.status, r.reason_code), (CheckStatus::Inconclusive, Some("rpc_timeout")));
            assert!(r.detail.contains("was not sent again"), "{}", r.detail);
            let r = result_of(verdict(&subject, &l).unwrap(), "unused");
            assert_eq!((r.status, r.reason_code), (CheckStatus::Inconclusive, Some("rpc_rate_limited")));
            assert_eq!(r.raw_error.as_deref(), Some("❌ error: Request rejected `429`"));
        }
    }

    #[test]
    fn an_expected_rejection_that_timed_out_is_inconclusive_not_a_pass() {
        let r = timed_out_stop("withdraw", "frank").finish("access_control_probing".to_string(), |m| m.to_string());
        assert_eq!((r.status, r.reason_code), (CheckStatus::Inconclusive, Some("rpc_timeout")));
        assert!(r.detail.contains("the call to withdraw()"));
    }

    // P6
    #[test]
    fn p6_an_unknown_error_is_inconclusive_and_says_what_the_repeat_showed() {
        let cases = [
            (None, RetryNote::RetriedSucceeded, "could not be reproduced"),
            (None, RetryNote::RetriedNoText, "also when the call was repeated without --quiet"),
            (Some("error: something new"), RetryNote::RetriedFoundText, "Raw error: error: something new"),
        ];
        for (raw, retry, expected) in cases {
            let d = diag(ErrorClass::Unclassified, raw, retry);
            let r = result_of(verdict(&call("mint", false), &d).unwrap(), "unused");
            assert_eq!((r.status, r.reason_code), (CheckStatus::Inconclusive, Some("unclassified_error")));
            assert!(r.detail.contains(expected), "{}", r.detail);
        }
    }

    fn silent() -> RpcError {
        RpcError::CommandFailed { exit_code: Some(1), stderr: String::new() }
    }

    fn simulates(call: &[String]) -> bool {
        call.iter().any(|a| a == "--send=no")
    }

    /// Calls `function` once through `call_checked` while the first `failures`
    /// commands fail with `error`; returns the result and the commands run.
    async fn call_with_failures(
        caller: &Caller<'_>,
        function: &str,
        failures: usize,
        error: fn() -> RpcError,
    ) -> (Result<Value, Stop>, Vec<Vec<String>>) {
        use crate::rpc::testing;
        let mut left = failures;
        testing::install(move |_| {
            if left > 0 {
                left -= 1;
                return Err(error());
            }
            Ok("\"42\"".to_string())
        });
        let args = ["--owner".to_string(), "GOWNER".to_string()];
        let result = call_checked(caller, "CVAULT", function, &args, false).await;
        (result, testing::take_calls())
    }

    #[tokio::test]
    async fn a_read_that_fails_once_without_text_is_tried_once_more_as_a_simulation() {
        for function in READ_FUNCTIONS {
            let (result, calls) = call_with_failures(&Caller::Send("alice"), function, 1, silent).await;
            assert_eq!(result.unwrap_or_else(|stop| panic!("{function}: {stop}")), Value::from("42"));
            assert_eq!(calls.len(), 2, "{function}");
            assert!(!simulates(&calls[0]) && simulates(&calls[1]), "{function}");
            // The same call, but for --send=no.
            let second: Vec<String> = calls[1].iter().filter(|a| *a != "--send=no").cloned().collect();
            assert_eq!(second, calls[0], "{function}");
        }
    }

    #[tokio::test]
    async fn a_read_that_fails_twice_without_text_is_inconclusive_read_failed() {
        for failures in [2, usize::MAX] {
            let (result, calls) = call_with_failures(&Caller::Send("alice"), "total_assets", failures, silent).await;
            let r = result.unwrap_err().finish("total_assets".to_string(), |m| m.to_string());
            assert_eq!((r.status, r.reason_code), (CheckStatus::Inconclusive, Some(READ_FAILED)));
            assert!(r.detail.contains("the call to total_assets(), which only reads, failed"), "{}", r.detail);
            assert_eq!(r.raw_error, None);
            // The call, its second try, and the repeat that looks for a text.
            assert_eq!(calls.len(), 3);
            assert!(calls[1..].iter().all(|c| simulates(c)));
        }
    }

    #[tokio::test]
    async fn a_call_that_is_not_a_read_is_sent_exactly_once() {
        for function in ["deposit", "mint", "withdraw", "redeem", "approve", "transfer"] {
            let (result, calls) = call_with_failures(&Caller::Send("alice"), function, 1, silent).await;
            let r = result.unwrap_err().finish(function.to_string(), |m| m.to_string());
            assert_eq!((r.status, r.reason_code), (CheckStatus::Inconclusive, Some("unclassified_error")), "{function}");
            assert_eq!(calls.iter().filter(|c| !simulates(c)).count(), 1, "{function}");
        }
    }

    #[tokio::test]
    async fn a_read_with_an_error_text_or_a_timeout_is_not_tried_again() {
        fn text() -> RpcError {
            RpcError::CommandFailed { exit_code: Some(1), stderr: "❌ error: client error (Connect)".to_string() }
        }
        fn timeout() -> RpcError {
            RpcError::Timeout { secs: 60 }
        }
        for (error, reason) in [(text as fn() -> RpcError, "network_error"), (timeout, "rpc_timeout")] {
            let (result, calls) = call_with_failures(&Caller::Send("alice"), "total_assets", 1, error).await;
            let r = result.unwrap_err().finish("total_assets".to_string(), |m| m.to_string());
            assert_eq!(r.reason_code, Some(reason));
            assert_eq!(calls.len(), 1);
        }
    }

    #[tokio::test]
    async fn the_second_try_of_a_simulated_read_stays_on_its_network() {
        let network = crate::net::mainnet_flags("https://rpc.example/");
        let source = "GAAYTSOWQNT6ZHGMQGYVWIRKPF5VMZ4LGYDGYE4YFJ3NAWJU23NL3F3L";
        let caller = Caller::Simulate { source, network: &network };
        let (result, calls) = call_with_failures(&caller, "total_assets", 1, silent).await;
        assert!(result.is_ok());
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0], calls[1]);
        assert!(simulates(&calls[1]));
    }

    // P7: a missing SEP-56 function is left exactly as it is today (a FAIL).
    #[test]
    fn p7_a_missing_required_function_stays_a_fail() {
        let d = diag(ErrorClass::NotAStandardVault, Some(MISSING_FUNCTION_TEXT), RetryNote::NotRetried);
        for function in [
            "total_assets", "deposit", "mint", "withdraw", "redeem", "convert_to_shares",
            "convert_to_assets", "preview_deposit", "max_withdraw", "decimals",
        ] {
            assert!(verdict(&call(function, false), &d).is_none(), "{function}");
        }
    }

    #[test]
    fn a_new_status_carries_a_reason_code_and_a_fail_does_not() {
        assert_eq!(CheckResult::fail("x".into(), "d".into()).reason_code, None);
        assert_eq!(CheckResult::pass("x".into(), "d".into()).reason_code, None);
        assert_eq!(CheckResult::inconclusive("x".into(), "network_error", "d".into()).reason_code, Some("network_error"));
        assert_eq!(CheckResult::not_applicable("x".into(), "not_a_standard_vault", "d".into()).reason_code, Some("not_a_standard_vault"));
    }

    #[test]
    fn raw_error_is_set_apart_and_detail_is_unchanged() {
        // INCONCLUSIVE / NOT_APPLICABLE: detail still quotes the raw text, and
        // raw_error holds it on its own.
        let d = diag(ErrorClass::Unclassified, Some("error: something new"), RetryNote::RetriedFoundText);
        let r = result_of(verdict(&call("mint", false), &d).unwrap(), "unused");
        assert!(r.detail.contains("Raw error: error: something new"));
        assert_eq!(r.raw_error.as_deref(), Some("error: something new"));

        // A FAIL from a failed command keeps exactly its old text.
        let stop = Stop::CommandFail {
            message: "stellar command failed".to_string(),
            raw: Some("error: unrecognized subcommand 'total_assets'".to_string()),
        };
        let r = result_of(stop, "could not read total_assets");
        assert_eq!(r.status, CheckStatus::Fail);
        assert_eq!(r.detail, "could not read total_assets: stellar command failed");
        assert_eq!(r.raw_error.as_deref(), Some("error: unrecognized subcommand 'total_assets'"));

        // A plain FAIL, a PASS, and a result without captured text have none.
        assert_eq!(result_of(Stop::Fail("shares differ".to_string()), "x").raw_error, None);
        assert_eq!(CheckResult::pass("x".into(), "d".into()).raw_error, None);
        let silent = diag(ErrorClass::Unclassified, None, RetryNote::RetriedNoText);
        assert_eq!(result_of(verdict(&call("mint", false), &silent).unwrap(), "x").raw_error, None);
    }

    fn names(approve: [&str; 4], allowance: [&str; 2]) -> TokenArgNames {
        TokenArgNames { approve: approve.map(str::to_string), allowance: allowance.map(str::to_string) }
    }

    #[test]
    fn openzeppelin_names_give_exactly_the_old_argument_lists() {
        let oz = names(["owner", "spender", "amount", "live_until_ledger"], ["owner", "spender"]);
        let old_approve: Vec<String> = [
            "--owner", "GOWNER", "--spender", "GOPERATOR", "--amount", "123", "--live_until_ledger", "456",
        ]
        .map(str::to_string)
        .to_vec();
        assert_eq!(approve_args(&oz, "GOWNER", "GOPERATOR", 123, 456), old_approve);
        let old_allowance: Vec<String> =
            ["--owner", "GOWNER", "--spender", "GOPERATOR"].map(str::to_string).to_vec();
        assert_eq!(allowance_args(&oz, "GOWNER", "GOPERATOR"), old_allowance);
    }

    #[test]
    fn sep41_names_are_passed_by_position() {
        let sep41 = names(["from", "spender", "amount", "expiration_ledger"], ["from", "spender"]);
        assert_eq!(
            approve_args(&sep41, "GOWNER", "GOPERATOR", 7, 9),
            ["--from", "GOWNER", "--spender", "GOPERATOR", "--amount", "7", "--expiration_ledger", "9"]
                .map(str::to_string)
                .to_vec()
        );
        assert_eq!(
            allowance_args(&sep41, "GOWNER", "GOPERATOR"),
            ["--from", "GOWNER", "--spender", "GOPERATOR"].map(str::to_string).to_vec()
        );
    }

    #[test]
    fn a_token_interface_mismatch_is_not_applicable_with_its_reason() {
        let r = token_interface_mismatch(
            "access_control_probing".to_string(),
            "The target declares approve(spender: address, from: address, amount: i128, x: u32).",
        );
        assert_eq!(r.status, CheckStatus::NotApplicable);
        assert_eq!(r.reason_code, Some("token_interface_mismatch"));
        assert!(r.detail.contains("named arguments only"));
        assert!(r.detail.contains("approve(spender: address, from: address"));
        assert!(r.detail.ends_with("No finding about the vault."));
        assert_eq!(r.raw_error, None);
    }

    #[test]
    fn a_command_fail_records_interface_missing_and_a_plain_fail_does_not() {
        let stop = Stop::CommandFail { message: "m".to_string(), raw: None };
        let r = result_of(stop, "x");
        assert_eq!((r.status, r.fail_reason), (CheckStatus::Fail, Some("interface_missing")));
        assert_eq!(r.reason_code, None, "a FAIL still has no reason_code");
        assert_eq!(result_of(Stop::Fail("shares differ".to_string()), "x").fail_reason, None);
    }

    #[test]
    fn wrapping_a_command_fail_keeps_its_raw_error() {
        let stop = Stop::CommandFail { message: "m".to_string(), raw: Some("r".to_string()) };
        match stop.wrap_fail(|m| format!("outer: {m}")) {
            Stop::CommandFail { message, raw } => {
                assert_eq!(message, "outer: m");
                assert_eq!(raw.as_deref(), Some("r"));
            }
            _ => panic!("not a CommandFail"),
        }
    }

    #[test]
    fn raw_error_text_is_cut_at_the_limit() {
        let long = "x".repeat(RAW_ERROR_LIMIT + 50);
        let cut = truncate_raw(&long);
        assert!(cut.ends_with(" [truncated]"));
        assert_eq!(cut.chars().count(), RAW_ERROR_LIMIT + " [truncated]".chars().count());
        assert_eq!(truncate_raw("short"), "short");
    }

    // C1: a short balance confirmed by a balance read.
    #[test]
    fn c1_a_confirmed_shortfall_is_insufficient_balance_with_its_figures() {
        let one_line = "error: transaction simulation failed: HostError: Error(Contract, #100)";
        let d = diag(ErrorClass::InsufficientTokenBalance, Some(one_line), RetryNote::RetriedFoundText);
        let s = Shortfall { held: 0, needed: 10_000_000 };
        let r = result_of(verdict_with(&call("deposit", false), &d, Some(s)).unwrap(), "unused");
        assert_eq!((r.status, r.reason_code), (CheckStatus::Inconclusive, Some("insufficient_token_balance")));
        assert!(r.detail.contains("The account holds 0 of the underlying asset and needs 10000000."));
        assert!(r.detail.contains("because the account paying for it holds less than the call needed"));
        assert!(!r.detail.contains("appears to be"));
        assert!(r.detail.contains("Raw error: "));
        assert_eq!(r.raw_error.as_deref(), Some(one_line));
    }

    #[test]
    fn c1_without_a_shortfall_the_detail_is_exactly_what_it_was() {
        let d = diag(ErrorClass::InsufficientTokenBalance, Some(BALANCE_TEXT), RetryNote::RetriedFoundText);
        let with_none = result_of(verdict_with(&call("deposit", false), &d, None).unwrap(), "x");
        let plain = result_of(verdict(&call("deposit", false), &d).unwrap(), "x");
        assert_eq!(with_none.detail, plain.detail);
        let u = diag(ErrorClass::Unclassified, Some("error: x"), RetryNote::RetriedFoundText);
        let a = result_of(verdict_with(&call("mint", false), &u, None).unwrap(), "x");
        let b = result_of(verdict(&call("mint", false), &u).unwrap(), "x");
        assert_eq!((a.detail, a.reason_code), (b.detail, b.reason_code));
    }

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn c1_only_token_moving_calls_have_a_probe_plan() {
        let dep = args(&["--assets", "5000000", "--receiver", "erin", "--from", "erin", "--operator", "erin"]);
        assert_eq!(probe_plan("deposit", &dep), Some((NeededFrom::Assets(5_000_000), "erin".to_string())));
        let mint = args(&["--shares", "3000000", "--receiver", "alice", "--from", "alice"]);
        assert_eq!(probe_plan("mint", &mint), Some((NeededFrom::Shares(3_000_000), "alice".to_string())));
        let tr = args(&["--from", "grace", "--to", "CVAULT", "--amount", "100000000"]);
        assert_eq!(probe_plan("transfer", &tr), Some((NeededFrom::Amount(100_000_000), "grace".to_string())));
        // not token-moving, or arguments that cannot be read
        for f in ["withdraw", "redeem", "max_deposit", "total_assets", "approve", "allowance"] {
            assert_eq!(probe_plan(f, &dep), None, "{f}");
        }
        assert_eq!(probe_plan("deposit", &args(&["--assets", "x", "--from", "a"])), None);
        assert_eq!(probe_plan("deposit", &args(&["--assets", "5"])), None);
    }

    #[test]
    fn c1_short_by_needs_a_positive_amount_above_the_balance() {
        assert_eq!(short_by(0, 10), Some(Shortfall { held: 0, needed: 10 }));
        assert_eq!(short_by(9, 10), Some(Shortfall { held: 9, needed: 10 }));
        assert_eq!(short_by(10, 10), None);
        assert_eq!(short_by(50, 10), None);
        assert_eq!(short_by(0, 0), None);
    }

    #[test]
    fn c1_arg_value_reads_the_value_after_a_flag() {
        let a = args(&["--assets", "5", "--from", "erin"]);
        assert_eq!(arg_value(&a, "--from"), Some("erin"));
        assert_eq!(arg_value(&a, "--receiver"), None);
        assert_eq!(arg_value(&args(&["--from"]), "--from"), None);
    }
}
