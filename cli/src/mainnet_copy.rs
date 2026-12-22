//! The 4 security checks of a Mainnet run (SOW 2, D1 PR 7; design
//! `docs/sow2/design-mainnet-readonly.md`, section 6).
//!
//! They run on a copy of the Mainnet vault's code that is put on **Testnet**.
//! Mainnet is only read: the Wasm hash, `query_asset`, the two `decimals` and
//! the Wasm itself. The upload, the deploys and every transaction carry
//! `--network testnet`, and the endpoint behind that name must report the
//! Testnet passphrase before the first of them.
//!
//! The copy is a new instance of the same code with the Testnet native asset.
//! It has none of the Mainnet vault's storage, so a result is about the code
//! under the four scenarios, not about the Mainnet instance.

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::checks::{self, CheckResult, CopySource, Stop, TargetRead};
use crate::interface::{Constructor, TokenArgs};
use crate::net;
use crate::preflight::{self, MainnetReady, Payers, COPY_ACCOUNT};
use crate::rpc::{self, diagnose_deploy, diagnose_info, run_stellar, Diagnosis};
use crate::status::{run_tracked, StatusReporter};

/// `reason_code` when no copy of the Mainnet code could be made on Testnet.
pub const COPY_NOT_REPRODUCIBLE: &str = "copy_not_reproducible";
/// `reason_code` when the user left the four checks out.
pub const SKIPPED_BY_USER: &str = "skipped_by_user";
/// `reason_code` when the Testnet side of a Mainnet run cannot be used.
pub const TESTNET_NOT_READY: &str = "testnet_not_ready";

/// The only decimals of an underlying asset that the Testnet native asset can
/// stand in for (decision D9).
const NATIVE_DECIMALS: u32 = 7;

/// The Testnet identities the four checks use.
pub struct Accounts<'a> {
    pub attacker: &'a str,
    pub victim: &'a str,
    pub overflow: &'a str,
    pub rounding: &'a str,
    pub owner: &'a str,
    pub operator: &'a str,
}

impl Accounts<'_> {
    fn all(&self) -> [&str; 6] {
        [self.attacker, self.victim, self.overflow, self.rounding, self.owner, self.operator]
    }
}

fn not_reproducible(why: &str, raw: Option<String>) -> Stop {
    let tail = raw.as_deref().map(|r| format!(" Raw error: {r}")).unwrap_or_default();
    Stop::Inconclusive {
        reason: COPY_NOT_REPRODUCIBLE,
        detail: format!(
            "this check needs a copy of the Mainnet vault's code on Testnet, and the tool cannot \
             make one: {why} The check was not run. This is not a finding about the vault.{tail}"
        ),
        raw,
    }
}

/// The stop for a failed `stellar` command while the copy was being made: the
/// RPC's own reason when it was the RPC, otherwise [`COPY_NOT_REPRODUCIBLE`].
fn command_stop(what: &str, diag: &Diagnosis) -> Stop {
    let raw = diag.raw.as_deref().map(checks::truncate_raw);
    if !diag.class.is_network() {
        return not_reproducible(&format!("{what} failed."), raw);
    }
    let tail = raw.as_deref().map(|r| format!(" Raw error: {r}")).unwrap_or_default();
    Stop::Inconclusive {
        reason: diag.class.reason_code(),
        detail: format!(
            "{what} failed because of the RPC or the network, so there is no Testnet copy to run \
             this check on. Run again later. Not a finding about the vault.{tail}"
        ),
        raw,
    }
}

/// A file that is removed when this value goes away.
struct TempWasm(PathBuf);

impl TempWasm {
    fn new() -> Self {
        static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        TempWasm(std::env::temp_dir().join(format!("aegis-copy-{}-{nanos}-{n}.wasm", std::process::id())))
    }
}

impl Drop for TempWasm {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

fn list(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|s| s.to_string()).collect()
}

/// `stellar contract fetch` of the Mainnet vault's Wasm into `file`: a read.
/// The bytes must have the hash the ledger reports.
async fn fetch_wasm(vault: &str, network: &[String], hash: &str, file: &Path) -> Result<(), Stop> {
    let mut args = list(&["contract", "fetch", "--id", vault]);
    args.extend_from_slice(network);
    args.extend(["--out-file".to_string(), file.display().to_string()]);
    let without_quiet = args.clone();
    args.push("--quiet".to_string());
    const WHAT: &str = "reading the vault's Wasm from Mainnet";
    if let Err(e) = run_stellar(&args).await {
        return Err(command_stop(WHAT, &diagnose_info(&e, without_quiet).await));
    }
    let bytes = std::fs::read(file)
        .map_err(|e| not_reproducible(&format!("the Wasm read from Mainnet could not be opened ({e})."), None))?;
    let found = sha256_hex(&bytes);
    if found != hash {
        return Err(not_reproducible(
            &format!("the Wasm read from Mainnet has the sha256 {found}, but the ledger reports {hash}."),
            None,
        ));
    }
    Ok(())
}

/// XLM kept aside for the four deploys and the account's minimum balance, on top
/// of the fee of the upload. On 22 Dec 2026 a deploy had a fee limit of up to
/// 35 XLM.
const DEPLOY_RESERVE_XLM: f64 = 200.0;

/// Who pays for the copy.
#[derive(Debug, PartialEq)]
struct Payer {
    name: String,
    /// It also deploys the four copies. Otherwise each check deploys its own.
    deploys: bool,
}

/// [`COPY_ACCOUNT`] when it exists and holds enough, otherwise the test account
/// with the most XLM. `fee` is the current fee limit of the upload; when it is
/// not known, the larger balance decides. `Err`: nobody can pay, in sentences.
fn choose_payer(payers: &Payers, first: &str, fee: Option<f64>) -> Result<Payer, String> {
    let most = payers.richest.as_ref().map_or(0.0, |(_, xlm)| *xlm);
    if let Some(held) = payers.copy_account {
        let enough = match fee {
            Some(fee) => held >= fee + DEPLOY_RESERVE_XLM,
            None => held >= most && held >= DEPLOY_RESERVE_XLM,
        };
        if enough {
            return Ok(Payer { name: COPY_ACCOUNT.to_string(), deploys: true });
        }
    }
    let Some((name, held)) = &payers.richest else {
        return Ok(Payer { name: first.to_string(), deploys: false });
    };
    if let Some(fee) = fee
        && *held < fee
    {
        let copy_account = match payers.copy_account {
            Some(xlm) => format!("`{COPY_ACCOUNT}` holds {xlm:.0} XLM"),
            None => format!("there is no funded `{COPY_ACCOUNT}`"),
        };
        return Err(format!(
            "uploading this code to Testnet needs about {fee:.0} Testnet XLM right now, and no test \
             account holds that much: `{name}` has the most with {held:.0} XLM, and {copy_account}. {}",
            how_to_fund(fee)
        ));
    }
    Ok(Payer { name: name.clone(), deploys: false })
}

/// How to get an account that can pay `fee`. Friendbot also adds 10,000 XLM to an
/// account that exists and has run low (seen on 22 Dec 2026 with 2,247 XLM).
fn how_to_fund(fee: f64) -> String {
    let need = fee + DEPLOY_RESERVE_XLM;
    format!(
        "Give `{COPY_ACCOUNT}` at least {need:.0} XLM: `stellar keys generate {COPY_ACCOUNT} --network \
         testnet --fund` creates it with 10,000 XLM from Friendbot, and `stellar keys fund \
         {COPY_ACCOUNT} --network testnet` refills it. If that is not enough, fund another new \
         identity and send its XLM with `stellar tx new payment --source-account <name> \
         --destination {COPY_ACCOUNT} --amount <stroops> --network testnet`."
    )
}

/// Uploads `file` to Testnet, unchanged, and confirms the hash. The network is
/// not a parameter: it is always `--network testnet`. Never repeated.
async fn upload_to_testnet(file: &Path, hash: &str, account: &str, fee: Option<f64>) -> Result<(), Stop> {
    let mut args = list(&["contract", "upload", "--wasm", &file.display().to_string(), "--source-account", account]);
    args.extend(net::testnet_flags());
    // The CLI optimizes by default, which would give other bytes.
    args.extend(list(&["--optimize=false", "--quiet"]));
    match run_stellar(&args).await {
        Ok(found) if found.trim() == hash => Ok(()),
        Ok(found) => Err(not_reproducible(
            &format!("the copy uploaded to Testnet has the hash {}, not {hash}.", found.trim()),
            None,
        )),
        Err(e) => {
            let diag = diagnose_deploy(&e).await;
            // With `--quiet` the CLI prints nothing when the account cannot pay.
            if diag.raw.is_none() && !diag.class.is_network() {
                let cost = match fee {
                    Some(fee) => format!("about {fee:.0} Testnet XLM right now. {}", how_to_fund(fee)),
                    None => "an amount that could not be read from the Testnet RPC.".to_string(),
                };
                return Err(not_reproducible(
                    &format!(
                        "uploading the code to Testnet failed, and the CLI printed no reason. \
                         `{account}`, which pays for it, may hold too little: the first upload of a \
                         contract's code pays rent for its storage, {cost}"
                    ),
                    None,
                ));
            }
            Err(command_stop("uploading the code to Testnet", &diag))
        }
    }
}

/// The address of the Testnet native asset contract.
async fn testnet_native_asset() -> Result<String, Stop> {
    let mut args = list(&["contract", "id", "asset", "--asset", "native"]);
    args.extend(net::testnet_flags());
    args.push("--quiet".to_string());
    match run_stellar(&args).await {
        Ok(id) => Ok(id.trim().to_string()),
        Err(e) => Err(command_stop("looking up the Testnet native asset", &diagnose_deploy(&e).await)),
    }
}

/// Everything before the four checks: the Mainnet reads, the decision whether a
/// copy can be made, the Testnet side, and the upload. Nothing reaches Testnet
/// before the Mainnet reads have shown that a copy is possible.
pub async fn prepare(vault: &str, ready: &MainnetReady, accounts: &Accounts<'_>) -> TargetRead {
    match &ready.constructor {
        Constructor::Unknown => {
            return Err(not_reproducible(
                "the vault's contract spec could not be read, so its constructor is not known.",
                None,
            ));
        }
        declared => {
            if let Some(why) = declared.mismatch() {
                return Err(not_reproducible(&why, None));
            }
        }
    }

    let network = &ready.context.network_flags;
    let mainnet = checks::read_mainnet_target(vault, &ready.context.source, network).await?;
    if mainnet.asset_decimals != NATIVE_DECIMALS {
        return Err(not_reproducible(
            &format!(
                "the vault's underlying asset has {} decimals. On Testnet the native asset stands \
                 in for it, and that works only for {NATIVE_DECIMALS} decimals.",
                mainnet.asset_decimals
            ),
            None,
        ));
    }

    let payers = preflight::testnet_ready(vault, &accounts.all()).await.map_err(|why| Stop::Inconclusive {
        reason: TESTNET_NOT_READY,
        detail: format!(
            "this check runs on a Testnet copy of the vault's code, and the Testnet side is not \
             ready: {why} The check was not run. This is not a finding about the vault."
        ),
        raw: None,
    })?;

    let file = TempWasm::new();
    fetch_wasm(vault, network, &mainnet.wasm_hash, &file.0).await?;
    put_on_testnet(&file.0, mainnet, &payers, accounts.attacker).await
}

/// Chooses who pays, uploads the code and names the stand-in asset; what the
/// four checks deploy their copies from. `first` is the account used when no
/// balance could be read.
async fn put_on_testnet(file: &Path, mainnet: CopySource, payers: &Payers, first: &str) -> TargetRead {
    let underlying_asset = testnet_native_asset().await?;
    let asks = payers.richest.as_ref().map_or(first, |(name, _)| name);
    let fee = rpc::testnet_upload_fee(&file.display().to_string(), asks).await;
    let payer = choose_payer(payers, first, fee).map_err(|why| not_reproducible(&why, None))?;
    if let (Some(held), Some(fee), false) = (payers.copy_account, fee, payer.deploys) {
        eprintln!(
            "[WARN] {COPY_ACCOUNT} holds {held:.0} XLM, under the {:.0} XLM this copy needs; {} pays for the upload",
            fee + DEPLOY_RESERVE_XLM,
            payer.name
        );
    }
    upload_to_testnet(file, &mainnet.wasm_hash, &payer.name, fee).await?;
    let deployer = payer.deploys.then_some(payer.name);
    Ok(CopySource { underlying_asset, from_mainnet: true, deployer, ..mainnet })
}

/// Says in the detail where the result comes from.
fn on_the_copy(mut result: CheckResult, target: &TargetRead) -> CheckResult {
    if let Ok(source) = target {
        result.detail =
            format!("On a Testnet copy of the Mainnet code (hash {}): {}", source.wasm_hash, result.detail);
    }
    result
}

/// The four checks on the copy, at the same time, each with its own accounts.
async fn run_on(
    target: &TargetRead,
    token_args: &TokenArgs,
    accounts: &Accounts<'_>,
    reporter: &StatusReporter,
) -> [CheckResult; 4] {
    let results = tokio::join!(
        run_tracked(reporter, "donation_attack", async {
            on_the_copy(checks::check_donation_attack(target, accounts.attacker, accounts.victim).await, target)
        }),
        run_tracked(reporter, "overflow_protection", async {
            on_the_copy(checks::check_overflow_protection(target, accounts.overflow).await, target)
        }),
        run_tracked(reporter, "rounding_direction", async {
            on_the_copy(checks::check_rounding_direction(target, accounts.rounding).await, target)
        }),
        run_tracked(reporter, "access_control_probing", async {
            on_the_copy(
                checks::check_access_control_probing(target, accounts.owner, accounts.operator, token_args).await,
                target,
            )
        }),
    );
    results.into()
}

/// The 4 security checks of a Mainnet run. With `skip` nothing is read or sent
/// for them.
pub async fn security_checks(
    vault: &str,
    ready: &MainnetReady,
    accounts: &Accounts<'_>,
    skip: bool,
    reporter: &StatusReporter,
) -> [CheckResult; 4] {
    let target = if skip {
        Err(Stop::NotApplicable {
            reason: SKIPPED_BY_USER,
            detail: "--skip-security-copy was given, so no Testnet copy of the vault's code was made \
                     and this check was not run. This is not a finding about the vault."
                .to_string(),
            raw: None,
        })
    } else {
        prepare(vault, ready, accounts).await
    };
    run_on(&target, &ready.token_args, accounts, reporter).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::CheckStatus;
    use crate::labels;
    use crate::net::{is_testnet_class, mainnet_policy, MAINNET_PASSPHRASE, TESTNET_PASSPHRASE};
    use crate::rpc::{testing, RpcError};
    use crate::summary::{read_summary, ReadContext};
    use std::sync::{Arc, Mutex};

    const VAULT: &str = "CAPH3KBZTQQCCP6QD5DRXFFFRAMTQVAGBTW5TLHEHLNJMXY7GKGIJBNQ";
    const MAINNET_ASSET: &str = "CCNIPWVKCN225GVSFC77LBI6Y4TZLQRR3LUTS7JLGBXED3Y2PMDI6SSG";
    const NATIVE: &str = "CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC";
    /// Public keys only.
    const SOURCE: &str = "GADM7IRJPB5WVSD5CGLEMMWHWUP7TPCX63F75FWXOYU3UWVYHA4LNNF6";
    const LOCAL: &str = "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF";
    const WASM: &[u8] = b"\0asm the code of the vault";
    const ACCOUNTS: Accounts<'static> =
        Accounts { attacker: "grace", victim: "bob", overflow: "carol", rounding: "dave", owner: "erin", operator: "frank" };

    /// What is wrong with the fake Mainnet or Testnet.
    #[derive(Clone, Copy, PartialEq)]
    enum Fault {
        Nothing,
        EightDecimals,
        OtherBytes,
        FetchUnreachable,
        ReadsUnreachable,
        UploadOtherHash,
        UploadFails,
        DeployFails,
        NoIdentities,
        Unfunded,
        TestnetIsMainnet,
        /// `aegis-copy` holds enough, holds too little; the fee is above every balance.
        CopyAccount,
        PoorCopyAccount,
        FeeTooHigh,
        FeeUnknown,
    }

    fn failed(text: &str) -> RpcError {
        RpcError::CommandFailed { exit_code: Some(1), stderr: text.to_string() }
    }

    /// The value after `flag`.
    fn after<'a>(args: &'a [String], flag: &str) -> &'a str {
        let at = args.iter().position(|a| a == flag).unwrap_or_else(|| panic!("no {flag} in {args:?}"));
        &args[at + 1]
    }

    fn reply(fault: Fault, args: &[String]) -> Result<String, RpcError> {
        let unreachable = || failed("❌ error: client error (Connect)");
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        match words.as_slice() {
            ["keys", "address", "erin"] if fault == Fault::NoIdentities => Err(failed("not found")),
            ["keys", "address", "erin"] if fault == Fault::Unfunded => Ok(preflight::UNFUNDED_IN_TESTS.to_string()),
            ["keys", "address", "aegis-copy"] => match fault {
                Fault::CopyAccount => Ok(preflight::COPY_ACCOUNT_IN_TESTS.to_string()),
                Fault::PoorCopyAccount => Ok(preflight::POOR_COPY_ACCOUNT_IN_TESTS.to_string()),
                _ => Err(failed("not found")),
            },
            ["keys", "address", "dave"] => Ok(preflight::RICHEST_IN_TESTS.to_string()),
            ["keys", "address", _] => Ok(LOCAL.to_string()),
            ["network", "info", ..] => {
                let found = if fault == Fault::TestnetIsMainnet { MAINNET_PASSPHRASE } else { TESTNET_PASSPHRASE };
                Ok(format!(r#"{{"passphrase":"{found}"}}"#))
            }
            ["contract", "id", "asset", ..] => Ok(NATIVE.to_string()),
            ["contract", "info", "hash", ..] if fault == Fault::ReadsUnreachable => Err(unreachable()),
            ["contract", "info", "hash", ..] if words.contains(&NATIVE) => Err(failed("no Wasm")),
            ["contract", "info", "hash", ..] => Ok(sha256_hex(WASM)),
            ["contract", "fetch", ..] if fault == Fault::FetchUnreachable => Err(unreachable()),
            ["contract", "fetch", ..] => {
                let bytes = if fault == Fault::OtherBytes { b"other".as_slice() } else { WASM };
                std::fs::write(after(args, "--out-file"), bytes).unwrap();
                Ok(String::new())
            }
            ["contract", "upload", ..] if words.contains(&"--build-only") => match fault {
                Fault::FeeTooHigh => Ok("25000".to_string()),
                Fault::FeeUnknown => Err(failed("")),
                _ => Ok("5000".to_string()),
            },
            ["contract", "upload", ..] if fault == Fault::UploadFails => Err(failed("")),
            ["contract", "upload", ..] if fault == Fault::UploadOtherHash => Ok("cd".repeat(32)),
            ["contract", "upload", ..] => Ok(sha256_hex(&std::fs::read(after(args, "--wasm")).unwrap())),
            ["contract", "deploy", ..] if fault == Fault::DeployFails => Err(failed("")),
            ["contract", "deploy", ..] => Ok("CCOPYAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".to_string()),
            ["contract", "invoke", ..] => Ok(match (after(args, "--id"), after(args, "--")) {
                (VAULT, "query_asset") => format!("\"{MAINNET_ASSET}\""),
                (VAULT, "decimals") => "10".to_string(),
                (MAINNET_ASSET, "decimals") => if fault == Fault::EightDecimals { "8" } else { "7" }.to_string(),
                _ => "\"7\"".to_string(),
            }),
            _ => panic!("unexpected command: {words:?}"),
        }
    }

    fn conforming() -> Constructor {
        crate::interface::constructor_of(include_str!("../testdata/interface/reference.json"))
    }

    /// A Mainnet run past its preflight; the summary is read from the fake.
    async fn ready(constructor: Constructor) -> MainnetReady {
        let context = ReadContext {
            network_name: "mainnet",
            mode: labels::MODE_MAINNET_READ_ONLY,
            network_flags: net::mainnet_flags("https://rpc.example.org"),
            source: SOURCE.to_string(),
        };
        testing::install(|args| reply(Fault::Nothing, args));
        let summary = read_summary(VAULT, &context).await;
        testing::take_calls();
        let token_args = crate::interface::token_arg_names(include_str!("../testdata/interface/reference.json"));
        MainnetReady { context, summary, token_args, constructor }
    }

    async fn run(fault: Fault, constructor: Constructor, skip: bool) -> ([CheckResult; 4], Vec<Vec<String>>) {
        let ready = ready(constructor).await;
        testing::install(move |args| reply(fault, args));
        let reporter = StatusReporter::with_mode(None, VAULT, labels::MODE_MAINNET_READ_ONLY).await;
        let results = security_checks(VAULT, &ready, &ACCOUNTS, skip, &reporter).await;
        (results, testing::take_calls())
    }

    /// The unsigned transaction that only asks for the fee.
    fn only_built(call: &[String]) -> bool {
        call.iter().any(|a| a == "--build-only")
    }

    fn count(calls: &[Vec<String>], word: &str) -> usize {
        calls.iter().filter(|c| c.get(1).map(String::as_str) == Some(word) && !only_built(c)).count()
    }

    fn payers_of(calls: &[Vec<String>], word: &str) -> Vec<String> {
        calls.iter().filter(|c| c[1] == word && !only_built(c)).map(|c| after(c, "--source-account").to_string()).collect()
    }

    fn assert_all(results: &[CheckResult; 4], status: CheckStatus, reason: &str) {
        for r in results {
            assert_eq!((r.status, r.reason_code), (status, Some(reason)), "{}: {}", r.name, r.detail);
            assert_eq!(labels::reason_for(r).unwrap().code, reason);
            assert_ne!(labels::reason_message(reason), "See detail.", "{reason} has no sentence");
        }
    }

    /// SOW 2: whatever goes wrong, a call that is not a read names Testnet, and
    /// everything that names Mainnet passes the read-only gate.
    #[tokio::test]
    async fn upload_and_deploy_always_go_to_testnet_and_mainnet_is_only_read() {
        for fault in [
            Fault::Nothing, Fault::EightDecimals, Fault::OtherBytes, Fault::FetchUnreachable,
            Fault::ReadsUnreachable, Fault::UploadOtherHash, Fault::UploadFails, Fault::DeployFails,
            Fault::NoIdentities, Fault::Unfunded, Fault::TestnetIsMainnet, Fault::CopyAccount,
            Fault::PoorCopyAccount, Fault::FeeTooHigh, Fault::FeeUnknown,
        ] {
            let (_, calls) = run(fault, conforming(), false).await;
            for call in &calls {
                if ["upload", "deploy"].contains(&call[1].as_str()) {
                    assert!(is_testnet_class(call), "{call:?}");
                }
                if is_testnet_class(call) || call[0] == "keys" {
                    assert!(!call.iter().any(|a| a == VAULT || a == MAINNET_ASSET), "a Mainnet address on Testnet: {call:?}");
                    continue;
                }
                assert_eq!(mainnet_policy(call), Ok(()), "{call:?}");
                let read = matches!(
                    (call[1].as_str(), call[2].as_str()),
                    ("info", "hash") | ("fetch", _) | ("invoke", _)
                );
                assert!(read, "{call:?}");
                if call[1] == "invoke" {
                    assert!(call.iter().any(|a| a == "--send=no"), "{call:?}");
                    assert_eq!(after(call, "--source-account"), SOURCE);
                }
            }
        }
    }

    /// The same upload and deploys, pointed at Mainnet, never reach the runner.
    #[tokio::test]
    async fn an_upload_or_deploy_for_mainnet_is_refused_before_it_is_run() {
        let (_, mut sent) = run(Fault::Nothing, conforming(), false).await;
        sent.extend(run(Fault::CopyAccount, conforming(), false).await.1);
        sent.retain(|c| ["upload", "deploy"].contains(&c[1].as_str()));
        assert_eq!(sent.len(), 12, "per run: one fee question, one upload, four deploys");
        testing::install(|args| panic!("the runner was reached: {args:?}"));
        for call in sent {
            let at = call.iter().position(|a| a == "--network").unwrap();
            let mut on_mainnet = call.clone();
            on_mainnet.splice(at..at + 2, net::mainnet_flags("https://rpc.example.org"));
            assert!(matches!(run_stellar(&on_mainnet).await, Err(RpcError::Refused(_))), "{on_mainnet:?}");
            let mut by_name = call.clone();
            by_name[at + 1] = "mainnet".to_string();
            assert!(matches!(run_stellar(&by_name).await, Err(RpcError::Refused(_))), "{by_name:?}");
        }
        assert!(testing::take_calls().is_empty());
    }

    #[tokio::test]
    async fn the_copy_has_the_same_code_and_offset_with_testnet_xlm() {
        let (results, calls) = run(Fault::Nothing, conforming(), false).await;
        assert_eq!((count(&calls, "fetch"), count(&calls, "upload"), count(&calls, "deploy")), (1, 1, 4));
        let hash = sha256_hex(WASM);
        for call in calls.iter().filter(|c| c[1] == "deploy") {
            assert_eq!(after(call, "--wasm-hash"), hash);
            assert_eq!(after(call, "--asset"), NATIVE);
            assert_eq!(after(call, "--decimals_offset"), "3");
        }
        let upload = calls.iter().find(|c| c[1] == "upload" && !only_built(c)).unwrap();
        assert!(upload.iter().any(|a| a == "--optimize=false"), "the bytes must stay the same");
        assert_eq!(after(upload, "--source-account"), "dave", "the account with the most XLM pays");
        for r in &results {
            assert!(r.detail.starts_with(&format!("On a Testnet copy of the Mainnet code (hash {hash}): ")), "{}", r.detail);
            assert_eq!(labels::runs_on_in(labels::MODE_MAINNET_READ_ONLY, &r.name), "temporary_copy");
        }
    }

    #[tokio::test]
    async fn aegis_copy_pays_for_the_upload_and_all_four_deploys_when_it_can() {
        let (_, calls) = run(Fault::CopyAccount, conforming(), false).await;
        assert_eq!(payers_of(&calls, "upload"), ["aegis-copy"]);
        assert_eq!(payers_of(&calls, "deploy"), ["aegis-copy"; 4]);
        for call in calls.iter().filter(|c| c.iter().any(|a| a == "aegis-copy") && c[0] != "keys") {
            assert!(is_testnet_class(call), "{call:?}");
            assert_ne!(call[1], "invoke", "the checks keep their own accounts: {call:?}");
        }
    }

    #[tokio::test]
    async fn without_a_funded_aegis_copy_the_run_is_as_before() {
        for fault in [Fault::Nothing, Fault::PoorCopyAccount] {
            let (_, calls) = run(fault, conforming(), false).await;
            assert_eq!(payers_of(&calls, "upload"), ["dave"]);
            let mut deployers = payers_of(&calls, "deploy");
            deployers.sort();
            assert_eq!(deployers, ["carol", "dave", "erin", "grace"]);
        }
    }

    #[tokio::test]
    async fn a_fee_nobody_can_pay_is_named_and_nothing_is_uploaded() {
        let (results, calls) = run(Fault::FeeTooHigh, conforming(), false).await;
        assert_all(&results, CheckStatus::Inconclusive, COPY_NOT_REPRODUCIBLE);
        assert_eq!((count(&calls, "upload"), count(&calls, "deploy")), (0, 0));
        for part in ["about 25000 Testnet XLM", "`dave` has the most with 20000 XLM", "at least 25200 XLM", "stellar keys generate aegis-copy --network testnet --fund"] {
            assert!(results[0].detail.contains(part), "{part}: {}", results[0].detail);
        }
    }

    #[tokio::test]
    async fn an_unknown_fee_does_not_stop_the_upload() {
        let (_, calls) = run(Fault::FeeUnknown, conforming(), false).await;
        assert_eq!(payers_of(&calls, "upload"), ["dave"]);
    }

    #[test]
    fn the_payer_is_aegis_copy_only_when_it_holds_the_fee_and_the_reserve() {
        let pick = |copy_account, richest: Option<f64>, fee| {
            let payers = Payers { richest: richest.map(|xlm| ("bob".to_string(), xlm)), copy_account };
            choose_payer(&payers, "grace", fee).map(|p| (p.name, p.deploys)).map_err(|_| ())
        };
        let shared = Ok(("aegis-copy".to_string(), true));
        let bob = Ok(("bob".to_string(), false));
        assert_eq!(pick(Some(5_200.0), Some(9_000.0), Some(5_000.0)), shared);
        assert_eq!(pick(Some(5_199.0), Some(9_000.0), Some(5_000.0)), bob);
        assert_eq!(pick(None, Some(9_000.0), Some(5_000.0)), bob);
        assert_eq!(pick(Some(5_199.0), Some(4_999.0), Some(5_000.0)), Err(()));
        // The fee is not known: the larger balance.
        assert_eq!(pick(Some(9_500.0), Some(9_000.0), None), shared);
        assert_eq!(pick(Some(8_000.0), Some(9_000.0), None), bob);
        // No balance could be read.
        assert_eq!(pick(None, None, Some(5_000.0)), Ok(("grace".to_string(), false)));
    }

    #[tokio::test]
    async fn the_testnet_passphrase_is_confirmed_before_the_upload() {
        let (_, calls) = run(Fault::Nothing, conforming(), false).await;
        let at = |word: &str| calls.iter().position(|c| c[0] == word || c[1] == word).unwrap();
        assert!(at("network") < at("upload"));
    }

    #[tokio::test]
    async fn a_testnet_entry_that_points_at_mainnet_stops_before_the_upload() {
        let (results, calls) = run(Fault::TestnetIsMainnet, conforming(), false).await;
        assert_all(&results, CheckStatus::Inconclusive, TESTNET_NOT_READY);
        assert_eq!((count(&calls, "upload"), count(&calls, "deploy")), (0, 0));
        assert!(results[0].detail.contains("network_mismatch"), "{}", results[0].detail);
    }

    #[tokio::test]
    async fn missing_or_unfunded_identities_are_testnet_not_ready() {
        for fault in [Fault::NoIdentities, Fault::Unfunded] {
            let (results, calls) = run(fault, conforming(), false).await;
            assert_all(&results, CheckStatus::Inconclusive, TESTNET_NOT_READY);
            assert!(results[0].detail.contains("erin"), "{}", results[0].detail);
            assert_eq!((count(&calls, "fetch"), count(&calls, "upload"), count(&calls, "deploy")), (0, 0, 0));
        }
    }

    #[tokio::test]
    async fn another_constructor_is_not_reproducible_and_runs_nothing() {
        let extra = crate::interface::constructor_of(include_str!("../testdata/interface/extra-arg.json"));
        let (results, calls) = run(Fault::Nothing, extra, false).await;
        assert_all(&results, CheckStatus::Inconclusive, COPY_NOT_REPRODUCIBLE);
        assert!(results[0].detail.contains("admin: address"), "{}", results[0].detail);
        assert!(calls.is_empty(), "{calls:?}");
    }

    #[tokio::test]
    async fn an_unreadable_spec_is_not_reproducible() {
        let (results, calls) = run(Fault::Nothing, Constructor::Unknown, false).await;
        assert_all(&results, CheckStatus::Inconclusive, COPY_NOT_REPRODUCIBLE);
        assert!(calls.is_empty());
    }

    #[tokio::test]
    async fn an_asset_without_7_decimals_is_not_reproducible_and_leaves_testnet_alone() {
        let (results, calls) = run(Fault::EightDecimals, conforming(), false).await;
        assert_all(&results, CheckStatus::Inconclusive, COPY_NOT_REPRODUCIBLE);
        assert!(results[0].detail.contains("8 decimals"), "{}", results[0].detail);
        assert!(!calls.iter().any(|c| is_testnet_class(c)), "{calls:?}");
    }

    #[tokio::test]
    async fn bytes_with_another_hash_are_not_uploaded() {
        let (results, calls) = run(Fault::OtherBytes, conforming(), false).await;
        assert_all(&results, CheckStatus::Inconclusive, COPY_NOT_REPRODUCIBLE);
        assert_eq!(count(&calls, "upload"), 0);
    }

    #[tokio::test]
    async fn a_failed_or_different_upload_deploys_nothing_and_is_not_repeated() {
        for fault in [Fault::UploadFails, Fault::UploadOtherHash] {
            let (results, calls) = run(fault, conforming(), false).await;
            assert_all(&results, CheckStatus::Inconclusive, COPY_NOT_REPRODUCIBLE);
            assert_eq!((count(&calls, "upload"), count(&calls, "deploy")), (1, 0));
            assert_eq!(results[0].detail.contains("may hold too little"), fault == Fault::UploadFails);
        }
    }

    #[tokio::test]
    async fn a_failed_deploy_is_not_reproducible() {
        let (results, _) = run(Fault::DeployFails, conforming(), false).await;
        assert_all(&results, CheckStatus::Inconclusive, COPY_NOT_REPRODUCIBLE);
    }

    #[tokio::test]
    async fn an_unreachable_mainnet_rpc_is_a_network_error() {
        for fault in [Fault::ReadsUnreachable, Fault::FetchUnreachable] {
            let (results, calls) = run(fault, conforming(), false).await;
            assert_all(&results, CheckStatus::Inconclusive, "network_error");
            assert_eq!(count(&calls, "upload"), 0);
        }
    }

    #[tokio::test]
    async fn skipping_the_copy_is_not_applicable_and_runs_nothing() {
        let (results, calls) = run(Fault::Nothing, conforming(), true).await;
        assert_all(&results, CheckStatus::NotApplicable, SKIPPED_BY_USER);
        assert!(calls.is_empty(), "{calls:?}");
    }

    #[tokio::test]
    async fn the_downloaded_file_is_removed() {
        let seen: Arc<Mutex<String>> = Arc::default();
        let ready = ready(conforming()).await;
        let path = seen.clone();
        testing::install(move |args| {
            if args[1] == "fetch" {
                *path.lock().unwrap() = after(args, "--out-file").to_string();
            }
            reply(Fault::Nothing, args)
        });
        assert!(prepare(VAULT, &ready, &ACCOUNTS).await.is_ok());
        testing::take_calls();
        let path = seen.lock().unwrap().clone();
        assert!(!path.is_empty() && !Path::new(&path).exists(), "{path}");
    }

    #[test]
    fn the_sha256_is_the_known_one() {
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    /// Real Testnet, by hand only: takes the Wasm of a vault from the file
    /// `AEGIS_COPY_WASM` (constructor as supported, offset `AEGIS_COPY_OFFSET`),
    /// uploads it and runs the four checks, as after a Mainnet read. Nothing
    /// reaches Mainnet.
    #[tokio::test]
    #[ignore = "sends Testnet transactions"]
    async fn on_real_testnet_the_four_checks_run_on_an_uploaded_copy() {
        let file = PathBuf::from(std::env::var("AEGIS_COPY_WASM").expect("AEGIS_COPY_WASM"));
        let offset = std::env::var("AEGIS_COPY_OFFSET").expect("AEGIS_COPY_OFFSET").parse().unwrap();
        let payers = preflight::testnet_ready(VAULT, &ACCOUNTS.all()).await.unwrap();
        println!("could pay: {payers:?}");
        let read = CopySource {
            wasm_hash: sha256_hex(&std::fs::read(&file).unwrap()),
            underlying_asset: MAINNET_ASSET.to_string(),
            asset_decimals: 7,
            decimals_offset: offset,
            from_mainnet: false,
            deployer: None,
        };
        let target = put_on_testnet(&file, read, &payers, ACCOUNTS.attacker).await;
        println!("deployed by: {:?}", target.as_ref().ok().map(|t| &t.deployer));
        let tokens = crate::interface::token_arg_names(include_str!("../testdata/interface/reference.json"));
        let reporter = StatusReporter::with_mode(None, VAULT, labels::MODE_MAINNET_READ_ONLY).await;
        for r in run_on(&target, &tokens, &ACCOUNTS, &reporter).await {
            println!("[{}] {} {:?} - {}", r.status.as_report_str(), r.name, r.reason_code, r.detail);
        }
    }
}
