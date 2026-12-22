//! `--compare-simulation --compare-file <file>` (hidden, Testnet only): right
//! before each real `deposit`, `mint`, `withdraw` and `redeem` transaction to
//! the target vault, the same call is simulated with `--send=no`, and one JSON
//! line with both results is written.
//!
//! It is a measurement next to the checks. It never changes a status, a reason
//! or the exit code, and without the flag [`active`] is `None` and no extra
//! call is made. A simulation does not check signatures, and fees and resources
//! are not compared.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

use crate::rpc::{fetch_current_ledger_sequence, simulate_contract};

/// The functions whose real transactions are compared: checks 2 to 5.
const COMPARED: [&str; 4] = ["deposit", "mint", "withdraw", "redeem"];
/// The ledger numbers are extra information, so a slow Horizon is not waited for.
const LEDGER_TIMEOUT: Duration = Duration::from_secs(15);

static ACTIVE: OnceLock<Comparison> = OnceLock::new();

/// The comparison of this run, when `--compare-simulation` was given.
pub fn active() -> Option<&'static Comparison> {
    ACTIVE.get()
}

/// Starts the comparison for `vault`. The file is appended to, never truncated.
pub fn open(path: &Path, vault: &str) -> std::io::Result<()> {
    let comparison = Comparison::create(path, vault)?;
    let _ = ACTIVE.set(comparison);
    Ok(())
}

pub struct Comparison {
    vault: String,
    file: Mutex<File>,
}

/// `total_assets` and `total_supply` of the vault; `None` for a failed read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct State {
    total_assets: Option<Value>,
    total_supply: Option<Value>,
}

impl State {
    fn complete(&self) -> bool {
        self.total_assets.is_some() && self.total_supply.is_some()
    }
}

/// The two state reads around the simulation. The second one is the last call
/// before the real transaction.
#[derive(Debug, Serialize)]
struct StateGuard {
    before_sim: State,
    after_sim: State,
    /// `null` when one of the reads failed.
    unchanged: Option<bool>,
}

impl StateGuard {
    fn new(before_sim: State, after_sim: State) -> Self {
        let unchanged = (before_sim.complete() && after_sim.complete()).then(|| before_sim == after_sim);
        StateGuard { before_sim, after_sim, unchanged }
    }
}

/// What was read before the real transaction.
pub struct Simulated {
    function: String,
    value: Option<Value>,
    ledger: Option<u32>,
    guard: StateGuard,
}

/// One line of the file.
#[derive(Serialize)]
struct Row<'a> {
    vault: &'a str,
    check: &'a str,
    function: &'a str,
    /// `null` when the simulation failed.
    sim_value: Option<&'a Value>,
    /// `null` when the real transaction failed.
    real_value: Option<&'a Value>,
    /// True only when both calls returned a value and the values are equal.
    #[serde(rename = "match")]
    matches: bool,
    reason: &'static str,
    ledger_before_sim: Option<u32>,
    ledger_after_tx: Option<u32>,
    ledger_note: &'static str,
    state_guard: &'a StateGuard,
}

/// Equality of the parsed values: the CLI prints an i128 as a JSON string, so
/// `"7"` and `7` are the same number.
fn same_value(a: &Value, b: &Value) -> bool {
    let number = |v: &Value| match v {
        Value::String(s) => s.parse::<i128>().ok(),
        Value::Number(n) => n.to_string().parse::<i128>().ok(),
        _ => None,
    };
    match (number(a), number(b)) {
        (Some(a), Some(b)) => a == b,
        _ => a == b,
    }
}

/// `state_moved` comes first: when the vault changed around the simulation, the
/// two results do not describe the same state, whatever they are.
fn reason(sim: Option<&Value>, real: Option<&Value>, unchanged: Option<bool>) -> &'static str {
    if unchanged == Some(false) {
        return "state_moved";
    }
    match (sim, real) {
        (Some(s), Some(r)) if same_value(s, r) => "same",
        (Some(_), Some(_)) => "value_differs",
        (None, Some(_)) => "sim_failed_real_ok",
        (Some(_), None) => "real_failed_sim_ok",
        (None, None) => "both_failed",
    }
}

async fn ledger() -> Option<u32> {
    tokio::time::timeout(LEDGER_TIMEOUT, fetch_current_ledger_sequence()).await.ok()?.ok()
}

impl Comparison {
    fn create(path: &Path, vault: &str) -> std::io::Result<Self> {
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        Ok(Comparison { vault: vault.to_string(), file: Mutex::new(file) })
    }

    async fn state(&self, account: &str) -> State {
        let network = crate::net::testnet_flags();
        State {
            total_assets: simulate_contract(&self.vault, "total_assets", &[], account, &network).await.ok(),
            total_supply: simulate_contract(&self.vault, "total_supply", &[], account, &network).await.ok(),
        }
    }

    /// The simulation of a transaction that is about to be sent, or `None` when
    /// the call is not one that is compared (a read, or a call to a temporary
    /// copy or a token). Simulations only.
    pub async fn simulate(&self, contract_id: &str, function: &str, args: &[String], account: &str) -> Option<Simulated> {
        if contract_id != self.vault || !COMPARED.contains(&function) {
            return None;
        }
        let ledger = ledger().await;
        let before = self.state(account).await;
        let value = simulate_contract(contract_id, function, args, account, &crate::net::testnet_flags()).await.ok();
        let after = self.state(account).await;
        Some(Simulated { function: function.to_string(), value, ledger, guard: StateGuard::new(before, after) })
    }

    /// Writes the line, once the real transaction has returned `real` (`None`
    /// when it failed). A write error is a warning.
    pub async fn record(&self, sim: Simulated, real: Option<&Value>) {
        let ledger_after_tx = ledger().await;
        let why = reason(sim.value.as_ref(), real, sim.guard.unchanged);
        let row = Row {
            vault: &self.vault,
            // Checks 2 to 5 have the name of the function they send.
            check: &sim.function,
            function: &sim.function,
            sim_value: sim.value.as_ref(),
            real_value: real,
            matches: matches!((&sim.value, real), (Some(s), Some(r)) if same_value(s, r)),
            reason: why,
            ledger_before_sim: sim.ledger,
            ledger_after_tx,
            ledger_note: "approximate",
            state_guard: &sim.guard,
        };
        let line = serde_json::to_string(&row).expect("the comparison row is serializable");
        let mut file = self.file.lock().unwrap_or_else(|e| e.into_inner());
        if let Err(e) = writeln!(file, "{line}") {
            eprintln!("[WARN] the comparison file could not be written: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::{check_deposit, invoke_compared};
    use crate::rpc::{testing, RpcError};

    const VAULT: &str = "CAMDXP2QABDOUMU6F6WPQ5HVKVXCD4MOWPLBZF4KHIBXAD7NT3AGYTNF";

    fn function_of(args: &[String]) -> &str {
        let split = args.iter().position(|a| a == "--").unwrap();
        &args[split + 1]
    }

    fn simulated(args: &[String]) -> bool {
        args.iter().take_while(|a| *a != "--").any(|a| a == "--send=no")
    }

    fn failed() -> Result<String, RpcError> {
        Err(RpcError::CommandFailed { exit_code: Some(1), stderr: "error: something".to_string() })
    }

    /// Sends one `withdraw` with the comparison on. `sim` and `real` are the
    /// replies (`None`: the call fails), `supplies` the replies of
    /// `total_supply`, in order. Returns the written line, the result the check
    /// gets, and every call.
    async fn compare(
        name: &str,
        sim: Option<&'static str>,
        real: Option<&'static str>,
        supplies: [Option<&'static str>; 2],
    ) -> (Value, bool, Vec<Vec<String>>) {
        let path = std::env::temp_dir().join(format!("aegis-compare-{}-{name}.jsonl", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let comparison = Comparison::create(&path, VAULT).unwrap();
        let mut supplies = supplies.into_iter();
        testing::install(move |args| {
            let reply = |r: Option<&str>| r.map_or_else(failed, |v| Ok(v.to_string()));
            match function_of(args) {
                "total_assets" => Ok("\"100\"".to_string()),
                "total_supply" => reply(supplies.next().unwrap()),
                _ if simulated(args) => reply(sim),
                _ => reply(real),
            }
        });
        let args = ["--assets".to_string(), "5".to_string()];
        let result = invoke_compared(Some(&comparison), VAULT, "withdraw", &args, "alice", false).await;
        let calls = testing::take_calls();
        let text = std::fs::read_to_string(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(text.lines().count(), 1, "{text}");
        (serde_json::from_str(&text).unwrap(), result.is_ok(), calls)
    }

    const STILL: [Option<&str>; 2] = [Some("\"9\""), Some("\"9\"")];

    #[tokio::test]
    async fn the_same_value_matches_also_when_one_is_a_string_and_one_a_number() {
        let (row, ok, calls) = compare("same", Some("\"7\""), Some("7"), STILL).await;
        assert!(ok);
        assert_eq!((row["match"].clone(), row["reason"].clone()), (true.into(), "same".into()));
        assert_eq!((row["sim_value"].clone(), row["real_value"].clone()), ("7".into(), 7.into()));
        assert_eq!((row["vault"].clone(), row["check"].clone(), row["function"].clone()), (VAULT.into(), "withdraw".into(), "withdraw".into()));
        assert_eq!(row["ledger_before_sim"], 1_000_000);
        assert_eq!(row["ledger_after_tx"], 1_000_000);
        assert_eq!(row["ledger_note"], "approximate");
        assert_eq!(row["state_guard"]["unchanged"], true);

        // Reads, simulation, reads, then the one real call; all but the last
        // carry --send=no, and the simulation is the same call from the same account.
        let order: Vec<(&str, bool)> = calls.iter().map(|c| (function_of(c), simulated(c))).collect();
        assert_eq!(
            order,
            [("total_assets", true), ("total_supply", true), ("withdraw", true), ("total_assets", true), ("total_supply", true), ("withdraw", false)]
        );
        let without_send: Vec<String> = calls[2].iter().filter(|a| *a != "--send=no").cloned().collect();
        assert_eq!(without_send, calls[5]);
    }

    #[tokio::test]
    async fn different_values_are_value_differs_and_the_result_stays_a_success() {
        let (row, ok, _) = compare("differs", Some("\"7\""), Some("\"8\""), STILL).await;
        assert!(ok);
        assert_eq!((row["match"].clone(), row["reason"].clone()), (false.into(), "value_differs".into()));
    }

    #[tokio::test]
    async fn a_failed_simulation_does_not_stop_the_real_call() {
        let (row, ok, _) = compare("sim-failed", None, Some("\"8\""), STILL).await;
        assert!(ok);
        assert_eq!((row["match"].clone(), row["reason"].clone()), (false.into(), "sim_failed_real_ok".into()));
        assert!(row["sim_value"].is_null());
    }

    #[tokio::test]
    async fn a_failed_real_call_is_recorded_and_still_reported_as_failed() {
        let (row, ok, _) = compare("real-failed", Some("\"7\""), None, STILL).await;
        assert!(!ok);
        assert_eq!(row["reason"], "real_failed_sim_ok");
        assert!(row["real_value"].is_null());
        let (row, ok, _) = compare("both-failed", None, None, STILL).await;
        assert!(!ok);
        assert_eq!((row["match"].clone(), row["reason"].clone()), (false.into(), "both_failed".into()));
    }

    #[tokio::test]
    async fn a_changed_state_is_state_moved_and_an_unread_one_is_null() {
        let (row, _, _) = compare("moved", Some("\"7\""), Some("\"7\""), [Some("\"9\""), Some("\"10\"")]).await;
        assert_eq!((row["match"].clone(), row["reason"].clone()), (true.into(), "state_moved".into()));
        assert_eq!(row["state_guard"]["unchanged"], false);
        let (row, _, _) = compare("unread", Some("\"7\""), Some("\"7\""), [None, Some("\"9\"")]).await;
        assert_eq!(row["reason"], "same");
        assert!(row["state_guard"]["unchanged"].is_null());
    }

    /// Without the flag a check makes exactly the calls it always made.
    #[tokio::test]
    async fn without_the_flag_there_is_no_extra_call() {
        testing::install(|args| {
            Ok(match function_of(args) {
                "deposit" | "preview_deposit" => "\"5000000\"",
                _ => "\"100\"",
            }
            .to_string())
        });
        check_deposit(VAULT, "alice").await;
        let calls = testing::take_calls();
        let functions: Vec<&str> = calls.iter().map(|c| function_of(c)).collect();
        assert_eq!(functions, ["total_assets", "max_deposit", "total_supply", "preview_deposit", "deposit", "total_assets"]);
        assert!(!calls.iter().any(|c| simulated(c)));
    }

    #[tokio::test]
    async fn other_contracts_and_reads_are_not_compared() {
        let path = std::env::temp_dir().join(format!("aegis-compare-{}-other.jsonl", std::process::id()));
        let comparison = Comparison::create(&path, VAULT).unwrap();
        testing::install(|_| Ok("\"7\"".to_string()));
        for (contract, function) in [("CCOPY1", "deposit"), (VAULT, "total_assets"), (VAULT, "preview_mint")] {
            assert!(invoke_compared(Some(&comparison), contract, function, &[], "alice", false).await.is_ok());
        }
        assert_eq!(testing::take_calls().len(), 3);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "");
        let _ = std::fs::remove_file(&path);
    }
}
