//! The vault summary at the start of a report (SOW 2, D1 PR 3; design
//! `design-mainnet-readonly.md` section 3, decision D4).
//!
//! Every value comes from a read function, called as a simulation with
//! `--send=no`, so nothing is signed or sent on either network. On Testnet the
//! reads run before the 7 conformance checks change the vault, so the numbers
//! are the state at the start of the run.
//!
//! A value that cannot be read is `null` with a short reason. It never stops a
//! run, and it never changes a status, a verdict or an exit code. The JSON of
//! `--output json` does not carry the summary; it goes to `--summary-file`.

use serde::Serialize;
use serde_json::Value;

use crate::rpc::{run_stellar, CommandKind, RpcError};

/// Where the reads go and who they are simulated from.
pub struct ReadContext {
    /// `testnet` or `mainnet`.
    pub network_name: &'static str,
    /// The run mode (`testnet`, `testnet_read_only`, `mainnet_read_only`).
    pub mode: &'static str,
    /// `--network testnet`, or the Mainnet RPC URL and passphrase.
    pub network_flags: Vec<String>,
    /// A Testnet identity name, or a Mainnet public key that is not one.
    pub source: String,
}

/// An integer amount: the exact value as a string (an `i128` does not fit a
/// JSON number) and the same value with a decimal point placed by `decimals`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Amount {
    pub raw: String,
    /// `null` when the decimals needed to place the point are unknown.
    pub formatted: Option<String>,
}

/// The summary written to `--summary-file` and shown in the reports.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VaultSummary {
    pub vault: String,
    pub network: &'static str,
    /// The run mode, as on every JSON row.
    pub mode: &'static str,
    /// `query_asset` on the vault.
    pub underlying_asset: Option<String>,
    /// What kind of contract the underlying asset is.
    pub asset_type: AssetType,
    /// The code of a Stellar asset (`XLM` for the native one); `null` for any
    /// other type.
    pub asset_code: Option<String>,
    /// The issuer of a Stellar asset; `null` for the native one and for any
    /// other type.
    pub asset_issuer: Option<String>,
    /// `symbol` on the underlying asset.
    pub asset_symbol: Option<String>,
    /// `decimals` on the underlying asset.
    pub asset_decimals: Option<u32>,
    /// `decimals` on the vault (its shares).
    pub vault_decimals: Option<u32>,
    /// `total_assets`, formatted with the asset's decimals.
    pub total_assets: Option<Amount>,
    /// `total_supply`, formatted with the vault's decimals.
    pub total_supply: Option<Amount>,
    /// `convert_to_assets(10^vault_decimals)`: the assets one whole share is
    /// worth, formatted with the asset's decimals.
    pub share_price: Option<Amount>,
    /// For every value above that could not be read: why. Field names as keys.
    /// `asset_type` is here when it is `unknown`.
    pub unavailable: std::collections::BTreeMap<&'static str, String>,
}

/// Who wrote the code of the underlying asset's contract: the network (a
/// Stellar Asset Contract, SAC) or somebody else. It says nothing about the
/// quality of either.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetType {
    /// The network's built-in contract for a Stellar asset.
    StellarAsset,
    /// A contract with Wasm code of its own.
    Custom,
    /// Neither could be shown.
    Unknown,
}

/// The largest number of decimals for which `10^decimals` fits an `i128`.
const MAX_DECIMALS: u32 = 38;

/// `raw` with a decimal point `decimals` places from the right, all digits
/// kept: `fmt(40031000, 7)` is `4.0031000`. Integer arithmetic only.
pub fn format_amount(raw: i128, decimals: u32) -> String {
    let digits = raw.unsigned_abs().to_string();
    let sign = if raw < 0 { "-" } else { "" };
    let places = decimals as usize;
    if places == 0 {
        return format!("{sign}{digits}");
    }
    let padded = if digits.len() <= places { format!("{}{digits}", "0".repeat(places + 1 - digits.len())) } else { digits };
    let (whole, fraction) = padded.split_at(padded.len() - places);
    format!("{sign}{whole}.{fraction}")
}

fn amount(raw: i128, decimals: Option<u32>) -> Amount {
    Amount { raw: raw.to_string(), formatted: decimals.map(|d| format_amount(raw, d)) }
}

/// The `stellar contract invoke` argument list of one read: always `--quiet`
/// and `--send=no`.
fn read_args(ctx: &ReadContext, contract: &str, function: &str, fn_args: &[String]) -> Vec<String> {
    let mut args: Vec<String> =
        ["contract", "invoke", "--id", contract, "--source-account", &ctx.source].iter().map(|s| s.to_string()).collect();
    args.extend(ctx.network_flags.iter().cloned());
    args.extend(["--quiet", "--send=no", "--", function].map(str::to_string));
    args.extend(fn_args.iter().cloned());
    args
}

/// Why a read failed, in a few words.
fn why(function: &str, contract_role: &str, error: &RpcError) -> String {
    let class = match error {
        RpcError::Refused(_) => "refused by the read-only gate",
        other => other.classify(CommandKind::Invoke).reason_code(),
    };
    format!("`{function}` on the {contract_role} could not be read ({class})")
}

async fn read(ctx: &ReadContext, contract: &str, role: &str, function: &str, fn_args: &[String]) -> Result<Value, String> {
    let out = run_stellar(&read_args(ctx, contract, function, fn_args)).await.map_err(|e| why(function, role, &e))?;
    serde_json::from_str(&out).map_err(|_| format!("`{function}` on the {role} returned output that is not JSON"))
}

fn as_text(value: &Value) -> Option<String> {
    value.as_str().map(str::to_string)
}

fn as_u32(value: &Value) -> Option<u32> {
    value.as_u64().and_then(|n| u32::try_from(n).ok()).or_else(|| value.as_str()?.parse().ok())
}

fn as_i128(value: &Value) -> Option<i128> {
    value.as_str().and_then(|s| s.parse().ok()).or_else(|| value.as_i64().map(i128::from))
}

/// One read whose result is converted by `convert`; a failed read or a value
/// of the wrong type is recorded in `unavailable` under `field`.
/// One read: the contract, what it is to the vault, the function and its
/// arguments.
struct Call<'a> {
    contract: &'a str,
    role: &'a str,
    function: &'a str,
    args: &'a [String],
}

async fn field<T>(
    ctx: &ReadContext,
    unavailable: &mut std::collections::BTreeMap<&'static str, String>,
    field: &'static str,
    call: Call<'_>,
    convert: fn(&Value) -> Option<T>,
) -> Option<T> {
    let Call { contract, role, function, args: fn_args } = call;
    match read(ctx, contract, role, function, fn_args).await {
        Ok(value) => match convert(&value) {
            Some(v) => Some(v),
            None => {
                unavailable.insert(field, format!("`{function}` on the {role} returned an unexpected value"));
                None
            }
        },
        Err(reason) => {
            unavailable.insert(field, reason);
            None
        }
    }
}

/// A Stellar asset as its SAC names it: `native`, or `CODE:ISSUER`. `None` for
/// any other text. The text comes from the contract, so only these forms may
/// go on to a command.
fn parse_asset(name: &str) -> Option<(String, Option<String>)> {
    if name == "native" {
        return Some(("XLM".to_string(), None));
    }
    let (code, issuer) = name.split_once(':')?;
    let code_ok = (1..=12).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_alphanumeric());
    (code_ok && crate::net::is_public_key(issuer)).then(|| (code.to_string(), Some(issuer.to_string())))
}

/// The type of the asset contract, with the code and issuer of a Stellar asset.
///
/// A contract with a Wasm hash is a custom token, whatever it calls itself. A
/// SAC has no Wasm, and the network derives its address from the asset's code
/// and issuer. So the name a contract gives is only a claim: it counts when the
/// address derived from it is the contract's own. Anything else is `Err`.
async fn asset_type(ctx: &ReadContext, asset: &str) -> Result<(AssetType, Option<String>, Option<String>), String> {
    let command = |words: &[&str]| -> Vec<String> {
        words.iter().map(|w| w.to_string()).chain(ctx.network_flags.iter().cloned()).collect()
    };
    // The command also fails for a contract that is a SAC, so a failure alone
    // says nothing; the address below decides.
    if let Ok(hash) = run_stellar(&command(&["contract", "info", "hash", "--id", asset, "--quiet"])).await {
        let hash = hash.trim();
        return if hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            Ok((AssetType::Custom, None, None))
        } else {
            Err("the code hash of the underlying asset could not be understood".to_string())
        };
    }
    let name = read(ctx, asset, "underlying asset", "name", &[]).await?;
    let Some((code, issuer)) = as_text(&name).as_deref().and_then(parse_asset) else {
        return Err("no code hash could be read, and the contract does not name a Stellar asset".to_string());
    };
    let id = issuer.as_ref().map_or("native".to_string(), |issuer| format!("{code}:{issuer}"));
    let derived = run_stellar(&command(&["contract", "id", "asset", "--asset", &id, "--quiet"]))
        .await
        .map_err(|_| "the address of the Stellar asset it names could not be derived".to_string())?;
    if derived.trim() == asset {
        Ok((AssetType::StellarAsset, Some(code), issuer))
    } else {
        Err("no code hash could be read, and the address is not that of the Stellar asset it names".to_string())
    }
}

/// Reads the summary of `vault`. Never fails: what cannot be read is `null`.
pub async fn read_summary(vault: &str, ctx: &ReadContext) -> VaultSummary {
    let mut unavailable = std::collections::BTreeMap::new();
    let u = &mut unavailable;

    let underlying_asset = field(ctx, u, "underlying_asset", Call { contract: vault, role: "vault", function: "query_asset", args: &[] }, as_text).await;
    let (asset_symbol, asset_decimals) = match &underlying_asset {
        Some(asset) => (
            field(ctx, u, "asset_symbol", Call { contract: asset, role: "underlying asset", function: "symbol", args: &[] }, as_text).await,
            field(ctx, u, "asset_decimals", Call { contract: asset, role: "underlying asset", function: "decimals", args: &[] }, as_u32).await,
        ),
        None => {
            u.insert("asset_symbol", "the underlying asset is unknown".to_string());
            u.insert("asset_decimals", "the underlying asset is unknown".to_string());
            (None, None)
        }
    };
    let found = match &underlying_asset {
        Some(asset) => asset_type(ctx, asset).await,
        None => Err("the underlying asset is unknown".to_string()),
    };
    let (asset_type, asset_code, asset_issuer) = found.unwrap_or_else(|why| {
        u.insert("asset_type", why);
        (AssetType::Unknown, None, None)
    });
    let vault_decimals = field(ctx, u, "vault_decimals", Call { contract: vault, role: "vault", function: "decimals", args: &[] }, as_u32).await;
    let total_assets = field(ctx, u, "total_assets", Call { contract: vault, role: "vault", function: "total_assets", args: &[] }, as_i128)
        .await
        .map(|raw| amount(raw, asset_decimals));
    let total_supply = field(ctx, u, "total_supply", Call { contract: vault, role: "vault", function: "total_supply", args: &[] }, as_i128)
        .await
        .map(|raw| amount(raw, vault_decimals));

    let share_price = match vault_decimals {
        Some(d) if d <= MAX_DECIMALS => {
            let one_share = 10i128.pow(d).to_string();
            let args = ["--shares".to_string(), one_share];
            field(ctx, u, "share_price", Call { contract: vault, role: "vault", function: "convert_to_assets", args: &args }, as_i128)
                .await
                .map(|raw| amount(raw, asset_decimals))
        }
        Some(d) => {
            u.insert("share_price", format!("vault decimals {d} is too large for one whole share to be expressed"));
            None
        }
        None => {
            u.insert("share_price", "the vault's decimals are unknown".to_string());
            None
        }
    };

    VaultSummary {
        vault: vault.to_string(),
        network: ctx.network_name,
        mode: ctx.mode,
        underlying_asset,
        asset_type,
        asset_code,
        asset_issuer,
        asset_symbol,
        asset_decimals,
        vault_decimals,
        total_assets,
        total_supply,
        share_price,
        unavailable,
    }
}

/// Writes the summary to `path` as one JSON object.
pub fn write_file(path: &std::path::Path, summary: &VaultSummary) -> std::io::Result<()> {
    let text = serde_json::to_string_pretty(summary).expect("the summary is serializable");
    std::fs::write(path, text + "\n")
}

/// The rows the reports show: a label and the value, or `unavailable: <why>`.
pub fn rows(summary: &VaultSummary) -> Vec<(&'static str, String)> {
    let missing = |key: &str| format!("unavailable: {}", summary.unavailable.get(key).map_or("not read", String::as_str));
    let text = |v: &Option<String>, key: &str| v.clone().unwrap_or_else(|| missing(key));
    let number = |v: Option<u32>, key: &str| v.map_or_else(|| missing(key), |n| n.to_string());
    let amount = |v: &Option<Amount>, key: &str, unit: Option<&str>| match v {
        Some(a) => match (&a.formatted, unit) {
            (Some(f), Some(u)) => format!("{f} {u} (raw {})", a.raw),
            (Some(f), None) => format!("{f} (raw {})", a.raw),
            (None, _) => format!("raw {} (decimals unknown)", a.raw),
        },
        None => missing(key),
    };
    let symbol = summary.asset_symbol.as_deref();
    let asset_type = match (summary.asset_type, &summary.asset_code, &summary.asset_issuer) {
        (AssetType::StellarAsset, Some(code), Some(issuer)) => format!("Stellar asset contract (SAC): {code}, issued by {issuer}"),
        (AssetType::StellarAsset, _, _) => "Stellar asset contract (SAC): XLM, native".to_string(),
        (AssetType::Custom, _, _) => "Custom token contract".to_string(),
        (AssetType::Unknown, _, _) => format!("unknown: {}", summary.unavailable.get("asset_type").map_or("not read", String::as_str)),
    };
    vec![
        ("Underlying asset", text(&summary.underlying_asset, "underlying_asset")),
        ("Asset type", asset_type),
        ("Asset symbol", text(&summary.asset_symbol, "asset_symbol")),
        ("Asset decimals", number(summary.asset_decimals, "asset_decimals")),
        ("Vault decimals", number(summary.vault_decimals, "vault_decimals")),
        ("Total assets", amount(&summary.total_assets, "total_assets", symbol)),
        ("Total supply (shares)", amount(&summary.total_supply, "total_supply", None)),
        ("Share price (assets per 1 share)", amount(&summary.share_price, "share_price", symbol)),
    ]
}

/// The text-output block.
pub fn text_block(summary: &VaultSummary) -> String {
    let when = if summary.network == "testnet" { "read before the checks" } else { "read only" };
    let mut out = format!("Vault summary ({}, {when}):\n", summary.network);
    for (label, value) in rows(summary) {
        out.push_str(&format!("  {label}: {value}\n"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rpc::testing;

    const VAULT: &str = "CCW5GTIFMGRPURESMVVFDFRQHX5ZBW3BTDKVPFNV2KFWY6Q7MVZLHGV7";
    const ASSET: &str = "CCNIPWVKCN225GVSFC77LBI6Y4TZLQRR3LUTS7JLGBXED3Y2PMDI6SSG";
    const SOURCE: &str = "GBVI2LKJ6MP2QAHQGCTIHLZSHUSFZ27JFRXOKCJ7OCJOKN3OGLX6AUW7";

    fn testnet() -> ReadContext {
        ReadContext { network_name: "testnet", mode: "testnet", network_flags: crate::net::testnet_flags(), source: "alice".to_string() }
    }

    fn mainnet() -> ReadContext {
        ReadContext {
            network_name: "mainnet",
            mode: "mainnet_read_only",
            network_flags: crate::net::mainnet_flags("https://rpc.example.org"),
            source: SOURCE.to_string(),
        }
    }

    /// The function name after `--` and the contract id; `hash` and `id asset`
    /// for the two commands that are not an invoke.
    fn call(args: &[String]) -> (String, String) {
        if args[1] == "id" {
            return (args[args.iter().position(|a| a == "--asset").unwrap() + 1].clone(), "id asset".to_string());
        }
        if args[1] == "info" {
            return (args[args.iter().position(|a| a == "--id").unwrap() + 1].clone(), "hash".to_string());
        }
        let id = args[args.iter().position(|a| a == "--id").unwrap() + 1].clone();
        let function = args[args.iter().position(|a| a == "--").unwrap() + 1].clone();
        (id, function)
    }

    /// The Blind vault as read on Testnet (design section 3.1).
    fn blind(args: &[String]) -> Result<String, RpcError> {
        let (id, function) = call(args);
        let out = match (id == ASSET, function.as_str()) {
            (false, "query_asset") => format!("\"{ASSET}\""),
            (true, "hash") => "6e1d1def3804d69716d5cf3be19479a63dd651935204aea1347e5ab2f17f3ac7".to_string(),
            (true, "symbol") => "\"BLND\"".to_string(),
            (true, "decimals") => "7".to_string(),
            (false, "decimals") => "10".to_string(),
            (false, "total_assets") => "\"40031000\"".to_string(),
            (false, "total_supply") => "\"40031000000\"".to_string(),
            (false, "convert_to_assets") => {
                assert_eq!(args.last().unwrap(), "10000000000", "one whole share at 10 decimals");
                "\"10000000\"".to_string()
            }
            other => panic!("unexpected read {other:?}"),
        };
        Ok(out)
    }

    fn run(ctx: ReadContext) -> VaultSummary {
        tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(read_summary(VAULT, &ctx))
    }

    #[test]
    fn formats_amounts_with_integer_arithmetic() {
        assert_eq!(format_amount(40031000, 7), "4.0031000");
        assert_eq!(format_amount(10000000, 7), "1.0000000");
        assert_eq!(format_amount(5, 7), "0.0000005");
        assert_eq!(format_amount(0, 3), "0.000");
        assert_eq!(format_amount(-15, 1), "-1.5");
        assert_eq!(format_amount(123, 0), "123");
        assert_eq!(format_amount(i128::MAX, 38), "1.70141183460469231731687303715884105727");
        assert_eq!(format_amount(i128::MIN, 0), "-170141183460469231731687303715884105728");
    }

    #[test]
    fn every_field_is_read_from_its_function() {
        testing::install(blind);
        let s = run(testnet());
        let calls = testing::take_calls();
        assert_eq!(s.underlying_asset.as_deref(), Some(ASSET));
        assert_eq!(s.asset_symbol.as_deref(), Some("BLND"));
        assert_eq!(s.asset_decimals, Some(7));
        assert_eq!(s.vault_decimals, Some(10));
        assert_eq!(s.total_assets, Some(Amount { raw: "40031000".into(), formatted: Some("4.0031000".into()) }));
        assert_eq!(s.total_supply, Some(Amount { raw: "40031000000".into(), formatted: Some("4.0031000000".into()) }));
        assert_eq!(s.share_price, Some(Amount { raw: "10000000".into(), formatted: Some("1.0000000".into()) }));
        assert_eq!(s.asset_type, AssetType::Custom);
        assert!(s.unavailable.is_empty());
        assert_eq!(calls.len(), 8);
        for args in calls.iter().filter(|a| a[1] == "invoke") {
            assert!(args.contains(&"--send=no".to_string()) && args.contains(&"--quiet".to_string()), "{args:?}");
            assert!(args.windows(2).any(|w| w == ["--network", "testnet"]), "{args:?}");
            assert!(args.windows(2).any(|w| w == ["--source-account", "alice"]), "{args:?}");
        }
    }

    #[test]
    fn the_json_shape_is_flat_with_raw_and_formatted_amounts() {
        testing::install(blind);
        let s = run(testnet());
        testing::take_calls();
        let json = serde_json::to_value(&s).unwrap();
        assert_eq!(json["network"], "testnet");
        assert_eq!(json["mode"], "testnet");
        assert_eq!(json["total_assets"]["raw"], "40031000");
        assert_eq!(json["share_price"]["formatted"], "1.0000000");
        assert_eq!(json["unavailable"], serde_json::json!({}));
        assert_eq!(json["asset_type"], "custom");
        assert_eq!(json["asset_code"], Value::Null);
        assert_eq!(json["asset_issuer"], Value::Null);
    }

    const ISSUER: &str = SOURCE;

    /// A vault whose asset calls itself `name`. `hash` is what the code hash
    /// read answers; `derived` the address of the Stellar asset of that name.
    fn with_asset(ctx: ReadContext, name: &'static str, hash: Option<&'static str>, derived: Option<&'static str>) -> (VaultSummary, Vec<Vec<String>>) {
        let failed = || RpcError::CommandFailed { exit_code: Some(1), stderr: "error".to_string() };
        testing::install(move |args: &[String]| match call(args).1.as_str() {
            "hash" => hash.map(str::to_string).ok_or_else(failed),
            "name" => Ok(format!("\"{name}\"")),
            "id asset" => derived.map(str::to_string).ok_or_else(failed),
            _ => blind(args),
        });
        (run(ctx), testing::take_calls())
    }

    fn type_row(s: &VaultSummary) -> String {
        rows(s).into_iter().find(|(label, _)| *label == "Asset type").unwrap().1
    }

    #[test]
    fn the_native_asset_contract_is_a_stellar_asset_without_an_issuer() {
        for ctx in [testnet(), mainnet()] {
            let (s, calls) = with_asset(ctx, "native", None, Some(ASSET));
            assert_eq!((s.asset_type, s.asset_code.as_deref(), s.asset_issuer.as_deref()), (AssetType::StellarAsset, Some("XLM"), None));
            assert!(s.unavailable.is_empty());
            assert_eq!(type_row(&s), "Stellar asset contract (SAC): XLM, native");
            assert!(calls.iter().all(|c| crate::net::mainnet_policy(c).is_ok()));
        }
    }

    #[test]
    fn a_classic_asset_contract_shows_its_code_and_issuer() {
        let name = "USDC:GBVI2LKJ6MP2QAHQGCTIHLZSHUSFZ27JFRXOKCJ7OCJOKN3OGLX6AUW7";
        let (s, calls) = with_asset(testnet(), name, None, Some(ASSET));
        assert_eq!((s.asset_type, s.asset_code.as_deref(), s.asset_issuer.as_deref()), (AssetType::StellarAsset, Some("USDC"), Some(ISSUER)));
        assert_eq!(type_row(&s), format!("Stellar asset contract (SAC): USDC, issued by {ISSUER}"));
        assert!(calls.iter().any(|c| call(c) == (name.to_string(), "id asset".to_string())));
    }

    #[test]
    fn a_contract_with_its_own_code_is_custom_whatever_it_calls_itself() {
        // Even where the derived address would match, which cannot happen.
        let (s, calls) = with_asset(testnet(), "native", Some("6e1d1def3804d69716d5cf3be19479a63dd651935204aea1347e5ab2f17f3ac7"), Some(ASSET));
        assert_eq!((s.asset_type, s.asset_code, s.asset_issuer), (AssetType::Custom, None, None));
        assert!(!calls.iter().any(|c| call(c).1 == "name"), "the name is not even read");
    }

    #[test]
    fn what_cannot_be_shown_is_unknown_with_a_reason() {
        // An imitator while the hash read fails: the derived address differs.
        let (s, _) = with_asset(testnet(), "native", None, Some(VAULT));
        assert_eq!((s.asset_type, s.asset_code.as_deref()), (AssetType::Unknown, None));
        assert!(s.unavailable["asset_type"].contains("the address is not that of the Stellar asset it names"));
        assert!(type_row(&s).starts_with("unknown: "));
        assert_eq!(serde_json::to_value(&s).unwrap()["asset_type"], "unknown");
        // The address cannot be derived, or the hash is not one.
        assert_eq!(with_asset(testnet(), "native", None, None).0.asset_type, AssetType::Unknown);
        assert_eq!(with_asset(testnet(), "native", Some("?"), Some(ASSET)).0.asset_type, AssetType::Unknown);
    }

    #[test]
    fn a_name_that_is_not_a_stellar_asset_never_reaches_a_command() {
        for name in ["Blind Asset", "USDC:alias", "--help", "US DC:G", "TOOLONGCODE123:GBVI2LKJ6MP2QAHQGCTIHLZSHUSFZ27JFRXOKCJ7OCJOKN3OGLX6AUW7", ":", ""] {
            let (s, calls) = with_asset(testnet(), name, None, Some(ASSET));
            assert_eq!(s.asset_type, AssetType::Unknown, "{name}");
            assert!(!calls.iter().any(|c| c[1] == "id"), "{name}");
        }
    }

    /// The four kinds on real Testnet, reads only. `AEGIS_IMITATOR` is a
    /// contract with its own code whose `name` is `native`.
    #[test]
    #[ignore = "reads from Testnet"]
    fn asset_types_on_testnet() {
        let imitator = std::env::var("AEGIS_IMITATOR").expect("AEGIS_IMITATOR");
        let usdc_issuer = "GBBD47IF6LWK7P7MDEVSCWR7DPUWV3NY3DTQEVFL4NAT4AQH3ZLLFLA5";
        let found = |asset: &str| tokio::runtime::Runtime::new().unwrap().block_on(asset_type(&testnet(), asset));
        assert_eq!(found("CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC"), Ok((AssetType::StellarAsset, Some("XLM".into()), None)));
        assert_eq!(
            found("CBIELTK6YBZJU5UP2WWQEUCYKLPU6AUNZ2BQ4WWFEIE3USCIHMXQDAMA"),
            Ok((AssetType::StellarAsset, Some("USDC".into()), Some(usdc_issuer.into())))
        );
        assert_eq!(found(ASSET), Ok((AssetType::Custom, None, None)));
        assert_eq!(found(&imitator), Ok((AssetType::Custom, None, None)));
    }

    #[test]
    fn a_field_that_fails_is_null_with_a_reason_and_the_rest_is_read() {
        testing::install(|args: &[String]| {
            let (_, function) = call(args);
            if function == "query_asset" || function == "total_supply" {
                Err(RpcError::CommandFailed { exit_code: Some(1), stderr: String::new() })
            } else {
                blind(args)
            }
        });
        let s = run(testnet());
        testing::take_calls();
        assert_eq!(s.underlying_asset, None);
        assert_eq!(s.asset_symbol, None);
        assert_eq!(s.asset_decimals, None);
        assert_eq!(s.total_supply, None);
        assert_eq!(s.vault_decimals, Some(10));
        // No asset decimals: the raw value is kept, the point cannot be placed.
        assert_eq!(s.total_assets, Some(Amount { raw: "40031000".into(), formatted: None }));
        assert_eq!(s.share_price, Some(Amount { raw: "10000000".into(), formatted: None }));
        assert_eq!(s.unavailable["underlying_asset"], "`query_asset` on the vault could not be read (unclassified_error)");
        assert_eq!(s.unavailable["asset_symbol"], "the underlying asset is unknown");
        assert!(s.unavailable["total_supply"].starts_with("`total_supply` on the vault could not be read"));
        assert_eq!(s.unavailable["asset_type"], "the underlying asset is unknown");
        assert_eq!(s.unavailable.len(), 5);
        let rows = rows(&s);
        assert!(rows.iter().any(|(l, v)| *l == "Total assets" && v == "raw 40031000 (decimals unknown)"));
        assert!(rows.iter().any(|(l, v)| *l == "Underlying asset" && v.starts_with("unavailable: `query_asset`")));
    }

    #[test]
    fn unexpected_values_and_missing_decimals_are_reported() {
        testing::install(|args: &[String]| {
            let (_, function) = call(args);
            match function.as_str() {
                "decimals" => Ok("\"ten\"".to_string()),
                _ => blind(args),
            }
        });
        let s = run(testnet());
        testing::take_calls();
        assert_eq!(s.vault_decimals, None);
        assert_eq!(s.asset_decimals, None);
        assert_eq!(s.share_price, None);
        assert_eq!(s.unavailable["vault_decimals"], "`decimals` on the vault returned an unexpected value");
        assert_eq!(s.unavailable["share_price"], "the vault's decimals are unknown");
    }

    #[test]
    fn vault_decimals_too_large_for_one_share_are_not_read() {
        testing::install(|args: &[String]| {
            let (id, function) = call(args);
            if id == VAULT && function == "decimals" { Ok("39".to_string()) } else { blind(args) }
        });
        let s = run(testnet());
        let calls = testing::take_calls();
        assert_eq!(s.share_price, None);
        assert!(s.unavailable["share_price"].contains("too large"));
        assert!(!calls.iter().any(|a| call(a).1 == "convert_to_assets"));
    }

    #[test]
    fn mainnet_reads_pass_the_gate_and_never_sign_or_send() {
        testing::install(blind);
        let s = run(mainnet());
        let calls = testing::take_calls();
        assert_eq!(s.network, "mainnet");
        assert!(s.unavailable.is_empty(), "{:?}", s.unavailable);
        assert_eq!(calls.len(), 8, "every read reached the runner, so the gate allowed it");
        for args in &calls {
            assert!(crate::net::mainnet_policy(args).is_ok(), "{args:?}");
            assert!(!crate::net::is_testnet_class(args));
            if args[1] == "info" {
                continue;
            }
            assert_eq!(args.iter().filter(|a| a.starts_with("--send")).collect::<Vec<_>>(), ["--send=no"]);
            assert!(args.windows(2).any(|w| w == ["--source-account", SOURCE]));
            for forbidden in ["--build-only", "--view", "--sign-with-key", "--sign-with-lab", "--sign-with-ledger"] {
                assert!(!args.iter().any(|a| a.starts_with(forbidden)), "{args:?}");
            }
            assert_eq!(&args[..2], ["contract", "invoke"]);
        }
    }

    #[test]
    fn a_refused_read_is_reported_as_such() {
        // An identity name as a Mainnet source: the gate refuses before the runner.
        testing::install(blind);
        let ctx = ReadContext { source: "alice".to_string(), ..mainnet() };
        let s = run(ctx);
        let calls = testing::take_calls();
        assert!(calls.is_empty(), "nothing reached the runner");
        assert_eq!(s.unavailable["underlying_asset"], "`query_asset` on the vault could not be read (refused by the read-only gate)");
        assert_eq!(s.total_assets, None);
    }

    #[test]
    fn the_text_block_lists_every_row() {
        testing::install(blind);
        let s = run(testnet());
        testing::take_calls();
        let block = text_block(&s);
        assert!(block.starts_with("Vault summary (testnet, read before the checks):\n"));
        assert!(block.contains("  Total assets: 4.0031000 BLND (raw 40031000)\n"));
        assert!(block.contains("  Share price (assets per 1 share): 1.0000000 BLND (raw 10000000)\n"));
        assert!(block.contains("  Total supply (shares): 4.0031000000 (raw 40031000000)\n"));
        assert!(block.contains("  Asset type: Custom token contract\n"));
        assert_eq!(block.lines().count(), 9);
    }
}
