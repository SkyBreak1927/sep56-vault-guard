//! Start-of-run interface probe.
//!
//! Before any check runs, the contract's interface is read from its spec with
//! `stellar contract info interface --output json`. That is a ledger read: no
//! source account, no simulation, no transaction, and no contract function is
//! invoked. The functions the 7 conformance checks call are then compared with
//! what the contract declares, by name, argument names (the checker calls by
//! argument name, e.g. `--assets`), argument types and return type.
//!
//! A contract that lacks any of them, or declares one differently, stops the
//! run in preflight with `code: "unsupported_interface"` (exit code 2), so a
//! contract that is not a SEP-56 vault is never reported as a list of FAILs.
//!
//! When the spec cannot be read at all, nothing is decided here: the run goes
//! ahead exactly as before, with a warning.
//!
//! `query_asset`, `decimals` and the constructor, which only the 4 security
//! checks need and which are not part of SEP-56, never stop a run here. The
//! constructor's arguments are read from the same spec and kept
//! ([`Constructor`]): the security checks compare them with what they can pass
//! before they deploy a copy.

use serde::Serialize;
use serde_json::Value;

use crate::rpc::run_stellar;

/// One function the conformance checks call: name, `(argument, type)` in
/// order, and the return type, as `stellar contract info interface --output
/// json` writes them.
type Expected = (&'static str, &'static [(&'static str, &'static str)], &'static str);

/// The SEP-56 functions the 7 conformance checks call, with the argument
/// names they pass.
pub const SEP56_FUNCTIONS: &[Expected] = &[
    ("total_assets", &[], "i128"),
    ("total_supply", &[], "i128"),
    ("convert_to_shares", &[("assets", "i128")], "i128"),
    ("convert_to_assets", &[("shares", "i128")], "i128"),
    ("preview_deposit", &[("assets", "i128")], "i128"),
    ("preview_mint", &[("shares", "i128")], "i128"),
    ("preview_withdraw", &[("assets", "i128")], "i128"),
    ("preview_redeem", &[("shares", "i128")], "i128"),
    ("max_deposit", &[("receiver", "address")], "i128"),
    ("max_mint", &[("receiver", "address")], "i128"),
    ("max_withdraw", &[("owner", "address")], "i128"),
    ("max_redeem", &[("owner", "address")], "i128"),
    (
        "deposit",
        &[("assets", "i128"), ("receiver", "address"), ("from", "address"), ("operator", "address")],
        "i128",
    ),
    (
        "mint",
        &[("shares", "i128"), ("receiver", "address"), ("from", "address"), ("operator", "address")],
        "i128",
    ),
    (
        "withdraw",
        &[("assets", "i128"), ("receiver", "address"), ("owner", "address"), ("operator", "address")],
        "i128",
    ),
    (
        "redeem",
        &[("shares", "i128"), ("receiver", "address"), ("owner", "address"), ("operator", "address")],
        "i128",
    ),
];

/// A function the contract declares, but not the way the checker calls it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Mismatch {
    pub name: String,
    /// The signature the checker calls, e.g. `deposit(assets: i128, …) -> i128`.
    pub expected: String,
    /// The signature the contract declares.
    pub found: String,
}

/// What the probe concluded.
#[derive(Debug, PartialEq, Eq)]
pub enum Assessment {
    /// Every function the conformance checks call is declared as expected.
    Complete,
    /// At least one is missing or declared differently.
    Incomplete { missing: Vec<String>, mismatched: Vec<Mismatch> },
    /// The spec could not be read; nothing is decided from it.
    Unreadable(String),
}

/// A type as the CLI writes it: a plain string for the primitive types
/// (`i128`, `address`, …), JSON for anything composite.
fn type_text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn signature(name: &str, inputs: &[(String, String)], outputs: &[String]) -> String {
    let args: Vec<String> = inputs.iter().map(|(n, t)| format!("{n}: {t}")).collect();
    let mut sig = format!("{name}({})", args.join(", "));
    if !outputs.is_empty() {
        sig.push_str(&format!(" -> {}", outputs.join(", ")));
    }
    sig
}

/// One function as the spec declares it.
struct Declared {
    name: String,
    /// `(argument name, type)` in order.
    inputs: Vec<(String, String)>,
    outputs: Vec<String>,
}

/// The functions a spec declares, or why the spec could not be read.
fn declared_functions(spec_json: &str) -> Result<Vec<Declared>, String> {
    let entries: Vec<Value> = match serde_json::from_str(spec_json) {
        Ok(Value::Array(entries)) => entries,
        Ok(_) => return Err("the contract spec is not a list".to_string()),
        Err(e) => return Err(format!("the contract spec is not valid JSON: {e}")),
    };

    let mut declared: Vec<Declared> = Vec::new();
    for entry in &entries {
        let Some(f) = entry.get("function_v0") else { continue };
        let Some(name) = f.get("name").and_then(Value::as_str) else { continue };
        let inputs = f
            .get("inputs")
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .map(|i| {
                        let n = i.get("name").and_then(Value::as_str).unwrap_or("").to_string();
                        let t = i.get("type").map(type_text).unwrap_or_default();
                        (n, t)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let outputs = f
            .get("outputs")
            .and_then(Value::as_array)
            .map(|list| list.iter().map(type_text).collect())
            .unwrap_or_default();
        declared.push(Declared { name: name.to_string(), inputs, outputs });
    }

    if declared.is_empty() {
        return Err("the contract spec lists no functions".to_string());
    }
    Ok(declared)
}

/// Compares a spec (the stdout of `stellar contract info interface --output
/// json`) with [`SEP56_FUNCTIONS`]. Pure, so it is unit-tested on saved specs.
pub fn assess(spec_json: &str) -> Assessment {
    let declared = match declared_functions(spec_json) {
        Ok(declared) => declared,
        Err(reason) => return Assessment::Unreadable(reason),
    };

    let mut missing = Vec::new();
    let mut mismatched = Vec::new();
    for (name, args, output) in SEP56_FUNCTIONS {
        let expected_inputs: Vec<(String, String)> =
            args.iter().map(|(n, t)| (n.to_string(), t.to_string())).collect();
        let expected_outputs = vec![output.to_string()];
        match declared.iter().find(|d| d.name == *name) {
            None => missing.push(name.to_string()),
            Some(d) => {
                if d.inputs != expected_inputs || d.outputs != expected_outputs {
                    mismatched.push(Mismatch {
                        name: name.to_string(),
                        expected: signature(name, &expected_inputs, &expected_outputs),
                        found: signature(name, &d.inputs, &d.outputs),
                    });
                }
            }
        }
    }

    if missing.is_empty() && mismatched.is_empty() {
        Assessment::Complete
    } else {
        Assessment::Incomplete { missing, mismatched }
    }
}

/// The parameter names the target declares for the two SEP-41 token functions
/// `access_control_probing` calls, in declaration order:
///
/// - `approve`: owner, spender, amount, expiry (OpenZeppelin `owner …
///   live_until_ledger`, SEP-41 `from … expiration_ledger`);
/// - `allowance`: owner, spender.
///
/// The Stellar CLI only takes named arguments (`--<name> <value>`), so the
/// check passes its values under these names, by position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenArgNames {
    pub approve: [String; 4],
    pub allowance: [String; 2],
}

/// The names to call `approve`/`allowance` with, or, as `Err`, a sentence
/// saying why they cannot be called.
pub type TokenArgs = Result<TokenArgNames, String>;

const APPROVE_TYPES: [&str; 4] = ["address", "address", "i128", "u32"];
const ALLOWANCE_TYPES: [&str; 2] = ["address", "address"];

/// Reads one of the two functions' names: the types must be `types`, in
/// order, and the second argument must be named `spender` (both naming
/// schemes share that name; it guards against the same types in another
/// order). Any other names are accepted.
fn names_of<const N: usize>(
    declared: &[Declared],
    function: &str,
    types: [&str; N],
    output: Option<&str>,
) -> Result<[String; N], String> {
    let expected = format!(
        "{function}({}){}",
        types
            .iter()
            .enumerate()
            .map(|(i, t)| if i == 1 { format!("spender: {t}") } else { t.to_string() })
            .collect::<Vec<_>>()
            .join(", "),
        output.map(|o| format!(" -> {o}")).unwrap_or_default()
    );
    let Some(d) = declared.iter().find(|d| d.name == function) else {
        return Err(format!("The target does not declare {function}; the check needs {expected}."));
    };
    let types_match = d.inputs.len() == N
        && d.inputs.iter().zip(types.iter()).all(|((_, t), want)| t == want)
        && output.is_none_or(|o| d.outputs == [o.to_string()]);
    let spender_second = d.inputs.get(1).is_some_and(|(n, _)| n == "spender");
    if !(types_match && spender_second) {
        return Err(format!(
            "The target declares {}, which does not fit {expected}.",
            signature(function, &d.inputs, &d.outputs)
        ));
    }
    let names: Vec<String> = d.inputs.iter().map(|(n, _)| n.clone()).collect();
    Ok(names.try_into().expect("length checked above"))
}

/// Reads the `approve`/`allowance` parameter names from a spec. Pure.
pub fn token_arg_names(spec_json: &str) -> TokenArgs {
    let declared = declared_functions(spec_json)
        .map_err(|reason| format!("The target's contract spec could not be read ({reason})."))?;
    Ok(TokenArgNames {
        approve: names_of(&declared, "approve", APPROVE_TYPES, None)?,
        allowance: names_of(&declared, "allowance", ALLOWANCE_TYPES, Some("i128"))?,
    })
}

/// The constructor arguments the 4 security checks pass when they deploy their
/// copy of the vault: name and type, as the spec writes them. The CLI takes
/// them by name, so their order does not matter.
pub const SUPPORTED_CONSTRUCTOR: [(&str, &str); 4] =
    [("name", "string"), ("symbol", "string"), ("asset", "address"), ("decimals_offset", "u32")];

/// The name Soroban gives a contract's constructor in its spec.
const CONSTRUCTOR_NAME: &str = "__constructor";

/// What the target's spec says about its constructor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Constructor {
    /// `(argument name, type)` in declaration order; empty when the contract
    /// declares no constructor, or one without arguments.
    Declared(Vec<(String, String)>),
    /// The spec could not be read, so nothing is decided from it.
    Unknown,
}

/// `(name: string, symbol: string)`.
fn argument_list(args: &[(String, String)]) -> String {
    let list: Vec<String> = args.iter().map(|(n, t)| format!("{n}: {t}")).collect();
    format!("({})", list.join(", "))
}

/// Reads the constructor from a spec. Pure.
pub fn constructor_of(spec_json: &str) -> Constructor {
    match declared_functions(spec_json) {
        Ok(declared) => Constructor::Declared(
            declared.into_iter().find(|d| d.name == CONSTRUCTOR_NAME).map(|d| d.inputs).unwrap_or_default(),
        ),
        Err(_) => Constructor::Unknown,
    }
}

impl Constructor {
    /// `None` when a copy can be deployed with [`SUPPORTED_CONSTRUCTOR`]
    /// (every name and type equal, in any order), or when the spec could not
    /// be read. Otherwise what the target needs and what the tool can pass.
    pub fn mismatch(&self) -> Option<String> {
        let Constructor::Declared(found) = self else { return None };
        let supported: Vec<(String, String)> =
            SUPPORTED_CONSTRUCTOR.iter().map(|(n, t)| (n.to_string(), t.to_string())).collect();

        let mut parts = Vec::new();
        let unsupported: Vec<String> = found
            .iter()
            .filter(|(n, _)| !supported.iter().any(|(s, _)| s == n))
            .map(|(n, t)| format!("{n}: {t}"))
            .collect();
        if !unsupported.is_empty() {
            parts.push(format!("The tool has no value for: {}.", unsupported.join(", ")));
        }
        let absent: Vec<&str> = supported
            .iter()
            .filter(|(s, _)| !found.iter().any(|(n, _)| n == s))
            .map(|(s, _)| s.as_str())
            .collect();
        if !absent.is_empty() {
            parts.push(format!("The target does not declare: {}.", absent.join(", ")));
        }
        let other_type: Vec<String> = found
            .iter()
            .filter_map(|(n, t)| {
                let (_, want) = supported.iter().find(|(s, _)| s == n)?;
                (want != t).then(|| format!("{n} (declared {t}, the tool passes {want})"))
            })
            .collect();
        if !other_type.is_empty() {
            parts.push(format!("Declared with another type: {}.", other_type.join(", ")));
        }
        if parts.is_empty() {
            return None;
        }

        let needs = if found.is_empty() {
            "The target's constructor takes no arguments".to_string()
        } else {
            format!("The target's constructor needs {}", argument_list(found))
        };
        Some(format!("{needs}; the tool can pass {}. {}", argument_list(&supported), parts.join(" ")))
    }
}

/// What one read of the target's spec yields.
pub struct Probe {
    pub assessment: Assessment,
    pub token_args: TokenArgs,
    pub constructor: Constructor,
}

/// Longest stretch of a failed probe's error kept in the warning.
const PROBE_ERROR_LIMIT: usize = 300;

/// Reads the target's spec once and derives the interface assessment, the
/// `approve`/`allowance` names and the constructor from it. Read-only.
pub async fn probe(vault: &str) -> Probe {
    probe_on(vault, &crate::net::testnet_flags()).await
}

/// [`probe`] on the network named by `network` (its CLI flags).
pub async fn probe_on(vault: &str, network: &[String]) -> Probe {
    let mut args: Vec<String> =
        ["contract", "info", "interface", "--contract-id", vault].iter().map(|s| s.to_string()).collect();
    args.extend_from_slice(network);
    args.extend(["--output", "json", "--quiet"].map(str::to_string));
    match run_stellar(&args).await {
        Ok(stdout) => Probe {
            assessment: assess(&stdout),
            token_args: token_arg_names(&stdout),
            constructor: constructor_of(&stdout),
        },
        Err(e) => {
            let text = e.to_string();
            let cut: String = text.chars().take(PROBE_ERROR_LIMIT).collect();
            let reason = format!("`stellar contract info interface` failed: {cut}");
            Probe {
                token_args: Err(format!("The target's contract spec could not be read ({reason}).")),
                assessment: Assessment::Unreadable(reason),
                constructor: Constructor::Unknown,
            }
        }
    }
}

/// The `problem` sentence of an `unsupported_interface` preflight error. The
/// web UI shows `problem` and `fix` as they are, so the lists live here.
pub fn unsupported_problem(vault: &str, missing: &[String], mismatched: &[Mismatch]) -> String {
    let mut parts = Vec::new();
    if !missing.is_empty() {
        parts.push(format!(
            "Missing ({} of the {} functions the checks call): {}.",
            missing.len(),
            SEP56_FUNCTIONS.len(),
            missing.join(", ")
        ));
    }
    if !mismatched.is_empty() {
        let list: Vec<String> = mismatched
            .iter()
            .map(|m| format!("{} (expected {}, found {})", m.name, m.expected, m.found))
            .collect();
        parts.push(format!("Declared with different arguments or types: {}.", list.join("; ")));
    }
    format!(
        "{vault} does not have the SEP-56 vault interface this tool checks. {} No check was run \
         and no contract function was invoked.",
        parts.join(" ")
    )
}

/// The `fix` text of an `unsupported_interface` preflight error.
pub fn unsupported_fix() -> String {
    "This tool checks SEP-56 tokenized vaults. If this contract is meant to be one, declare these \
     functions with the argument names and types SEP-56 uses (listed in VAULT_CHECKS.md), deploy \
     it, and run again."
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const REFERENCE: &str = include_str!("../testdata/interface/reference.json");
    const CELENGAN: &str = include_str!("../testdata/interface/celengan.json");
    const STELLARBIN: &str = include_str!("../testdata/interface/stellarbin.json");
    const SEP41_NAMES: &str = include_str!("../testdata/interface/sep41-names.json");
    const EXTRA_ARG: &str = include_str!("../testdata/interface/extra-arg.json");

    fn strings<const N: usize>(names: [&str; N]) -> [String; N] {
        names.map(str::to_string)
    }

    /// A spec with only `approve` and `allowance`, declared as given.
    fn token_spec(approve: &[(&str, &str)], allowance: &[(&str, &str)], allowance_out: &str) -> String {
        let inputs = |args: &[(&str, &str)]| -> Vec<Value> {
            args.iter().map(|(n, t)| serde_json::json!({"name": n, "type": t})).collect()
        };
        serde_json::json!([
            {"function_v0": {"name": "approve", "inputs": inputs(approve), "outputs": []}},
            {"function_v0": {"name": "allowance", "inputs": inputs(allowance), "outputs": [allowance_out]}},
        ])
        .to_string()
    }

    #[test]
    fn openzeppelin_names_are_read_from_the_reference_vault() {
        assert_eq!(
            token_arg_names(REFERENCE),
            Ok(TokenArgNames {
                approve: strings(["owner", "spender", "amount", "live_until_ledger"]),
                allowance: strings(["owner", "spender"]),
            })
        );
    }

    #[test]
    fn sep41_names_are_read_from_the_sep41_names_fixture() {
        assert_eq!(
            token_arg_names(SEP41_NAMES),
            Ok(TokenArgNames {
                approve: strings(["from", "spender", "amount", "expiration_ledger"]),
                allowance: strings(["from", "spender"]),
            })
        );
        // The fixture still has the whole SEP-56 interface.
        assert_eq!(assess(SEP41_NAMES), Assessment::Complete);
    }

    #[test]
    fn other_names_are_accepted_when_types_and_spender_fit() {
        let spec = token_spec(
            &[("holder", "address"), ("spender", "address"), ("value", "i128"), ("until", "u32")],
            &[("holder", "address"), ("spender", "address")],
            "i128",
        );
        let names = token_arg_names(&spec).unwrap();
        assert_eq!(names.approve, strings(["holder", "spender", "value", "until"]));
    }

    #[test]
    fn a_second_parameter_not_named_spender_does_not_fit() {
        // Same types, but the first two swapped: spender is not second.
        let spec = token_spec(
            &[("spender", "address"), ("from", "address"), ("amount", "i128"), ("expiration_ledger", "u32")],
            &[("from", "address"), ("spender", "address")],
            "i128",
        );
        let err = token_arg_names(&spec).unwrap_err();
        assert!(err.contains("approve(spender: address, from: address"), "{err}");
        assert!(err.contains("does not fit approve(address, spender: address, i128, u32)"), "{err}");

        let spec = token_spec(
            &[("from", "address"), ("spender", "address"), ("amount", "i128"), ("expiration_ledger", "u32")],
            &[("from", "address"), ("to", "address")],
            "i128",
        );
        let err = token_arg_names(&spec).unwrap_err();
        assert!(err.contains("allowance(from: address, to: address) -> i128"), "{err}");
    }

    #[test]
    fn other_types_or_a_missing_function_do_not_fit() {
        let wrong_type = token_spec(
            &[("from", "address"), ("spender", "address"), ("amount", "i128"), ("expiration_ledger", "u64")],
            &[("from", "address"), ("spender", "address")],
            "i128",
        );
        assert!(token_arg_names(&wrong_type).is_err());
        let wrong_return = token_spec(
            &[("from", "address"), ("spender", "address"), ("amount", "i128"), ("expiration_ledger", "u32")],
            &[("from", "address"), ("spender", "address")],
            "u64",
        );
        assert!(token_arg_names(&wrong_return).is_err());
        let err = token_arg_names(&spec_with(|_| {})).unwrap_err();
        assert!(err.starts_with("The target does not declare approve"), "{err}");
    }

    #[test]
    fn an_unreadable_spec_gives_no_names() {
        for spec in ["not json", "{}", "[]"] {
            let err = token_arg_names(spec).unwrap_err();
            assert!(err.starts_with("The target's contract spec could not be read"), "{err}");
        }
    }

    // ---- the constructor ---------------------------------------------------

    fn constructor(args: &[(&str, &str)]) -> Constructor {
        Constructor::Declared(args.iter().map(|(n, t)| (n.to_string(), t.to_string())).collect())
    }

    #[test]
    fn the_supported_constructor_is_read_from_the_fixtures_and_fits() {
        for spec in [REFERENCE, SEP41_NAMES] {
            let found = constructor_of(spec);
            assert_eq!(found, constructor(&SUPPORTED_CONSTRUCTOR));
            assert_eq!(found.mismatch(), None);
        }
    }

    #[test]
    fn a_constructor_in_another_order_fits() {
        let found = constructor(&[("decimals_offset", "u32"), ("asset", "address"), ("symbol", "string"), ("name", "string")]);
        assert_eq!(found.mismatch(), None);
    }

    #[test]
    fn an_argument_the_tool_has_no_value_for_is_a_mismatch() {
        // The fixture vault of contracts/extra-arg-vault.
        let found = constructor_of(EXTRA_ARG);
        assert_eq!(
            found.mismatch().unwrap(),
            "The target's constructor needs (name: string, symbol: string, asset: address, \
             decimals_offset: u32, admin: address); the tool can pass (name: string, symbol: \
             string, asset: address, decimals_offset: u32). The tool has no value for: admin: \
             address."
        );
        // It still has the whole SEP-56 interface.
        assert_eq!(assess(EXTRA_ARG), Assessment::Complete);
    }

    #[test]
    fn an_argument_the_target_does_not_declare_is_a_mismatch() {
        let text = constructor(&[("name", "string"), ("symbol", "string"), ("asset", "address")]).mismatch().unwrap();
        assert!(text.contains("The target does not declare: decimals_offset."), "{text}");
        assert!(!text.contains("has no value for"), "{text}");
    }

    #[test]
    fn a_renamed_argument_shows_on_both_sides() {
        let text = constructor(&[("name", "string"), ("symbol", "string"), ("underlying", "address"), ("decimals_offset", "u32")])
            .mismatch()
            .unwrap();
        assert!(text.contains("The tool has no value for: underlying: address."), "{text}");
        assert!(text.contains("The target does not declare: asset."), "{text}");
    }

    #[test]
    fn an_argument_with_another_type_is_a_mismatch() {
        let text = constructor(&[("name", "string"), ("symbol", "string"), ("asset", "address"), ("decimals_offset", "i128")])
            .mismatch()
            .unwrap();
        assert!(text.ends_with("Declared with another type: decimals_offset (declared i128, the tool passes u32)."), "{text}");
    }

    #[test]
    fn a_contract_without_a_constructor_is_a_mismatch() {
        // A spec with functions, none of them a constructor.
        let found = constructor_of(&spec_with(|_| {}));
        assert_eq!(found, constructor(&[]));
        let text = found.mismatch().unwrap();
        assert!(text.starts_with("The target's constructor takes no arguments; the tool can pass (name"), "{text}");
        assert!(text.contains("does not declare: name, symbol, asset, decimals_offset."), "{text}");
    }

    #[test]
    fn an_unreadable_spec_decides_nothing_about_the_constructor() {
        for spec in ["not json", "{}", "[]"] {
            assert_eq!(constructor_of(spec), Constructor::Unknown);
        }
        assert_eq!(Constructor::Unknown.mismatch(), None);
    }

    #[test]
    fn a_composite_type_is_named_in_the_text() {
        let text = constructor_of(CELENGAN).mismatch().unwrap();
        assert!(text.contains("owner: address") && text.contains("YieldTarget"), "{text}");
    }

    /// A spec declaring exactly [`SEP56_FUNCTIONS`], with `edit` applied to
    /// the function list first.
    fn spec_with(edit: impl FnOnce(&mut Vec<Value>)) -> String {
        let mut functions: Vec<Value> = SEP56_FUNCTIONS
            .iter()
            .map(|(name, args, output)| {
                let inputs: Vec<Value> = args
                    .iter()
                    .map(|(n, t)| serde_json::json!({"doc": "", "name": n, "type": t}))
                    .collect();
                serde_json::json!({"function_v0": {"doc": "", "name": name, "inputs": inputs, "outputs": [output]}})
            })
            .collect();
        edit(&mut functions);
        Value::Array(functions).to_string()
    }

    #[test]
    fn the_reference_vault_spec_is_complete() {
        assert_eq!(assess(REFERENCE), Assessment::Complete);
    }

    #[test]
    fn a_spec_with_exactly_the_expected_functions_is_complete() {
        assert_eq!(assess(&spec_with(|_| {})), Assessment::Complete);
    }

    #[test]
    fn extra_functions_and_other_entries_do_not_matter() {
        let spec = spec_with(|f| {
            f.push(serde_json::json!({"function_v0": {"name": "name", "inputs": [], "outputs": ["string"]}}));
            f.push(serde_json::json!({"event_v0": {"name": "Deposit"}}));
        });
        assert_eq!(assess(&spec), Assessment::Complete);
    }

    #[test]
    fn celengan_misses_every_function() {
        match assess(CELENGAN) {
            Assessment::Incomplete { missing, mismatched } => {
                let all: Vec<String> = SEP56_FUNCTIONS.iter().map(|(n, _, _)| n.to_string()).collect();
                assert_eq!(missing, all);
                assert!(mismatched.is_empty());
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn stellarbin_misses_some_and_declares_deposit_and_withdraw_differently() {
        match assess(STELLARBIN) {
            Assessment::Incomplete { missing, mismatched } => {
                assert_eq!(
                    missing,
                    [
                        "total_supply", "convert_to_shares", "convert_to_assets", "preview_deposit",
                        "preview_mint", "preview_withdraw", "preview_redeem", "max_deposit",
                        "max_mint", "max_withdraw", "max_redeem", "mint", "redeem",
                    ]
                );
                let names: Vec<&str> = mismatched.iter().map(|m| m.name.as_str()).collect();
                assert_eq!(names, ["deposit", "withdraw"]);
                assert_eq!(mismatched[0].found, "deposit(depositor: address, amount: i128) -> i128");
                assert_eq!(
                    mismatched[0].expected,
                    "deposit(assets: i128, receiver: address, from: address, operator: address) -> i128"
                );
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn one_missing_function_is_reported() {
        let spec = spec_with(|f| f.retain(|e| e["function_v0"]["name"] != "max_redeem"));
        assert_eq!(
            assess(&spec),
            Assessment::Incomplete { missing: vec!["max_redeem".to_string()], mismatched: vec![] }
        );
    }

    #[test]
    fn an_argument_with_a_different_name_is_a_mismatch() {
        let spec = spec_with(|f| {
            let deposit = f.iter_mut().find(|e| e["function_v0"]["name"] == "deposit").unwrap();
            deposit["function_v0"]["inputs"][1]["name"] = serde_json::json!("to");
        });
        match assess(&spec) {
            Assessment::Incomplete { missing, mismatched } => {
                assert!(missing.is_empty());
                assert_eq!(mismatched.len(), 1);
                assert_eq!(mismatched[0].name, "deposit");
                assert_eq!(
                    mismatched[0].found,
                    "deposit(assets: i128, to: address, from: address, operator: address) -> i128"
                );
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_different_argument_type_or_return_type_is_a_mismatch() {
        let arg = spec_with(|f| {
            let e = f.iter_mut().find(|e| e["function_v0"]["name"] == "preview_mint").unwrap();
            e["function_v0"]["inputs"][0]["type"] = serde_json::json!("u64");
        });
        let ret = spec_with(|f| {
            let e = f.iter_mut().find(|e| e["function_v0"]["name"] == "total_assets").unwrap();
            e["function_v0"]["outputs"] = serde_json::json!(["u64"]);
        });
        for (spec, name) in [(arg, "preview_mint"), (ret, "total_assets")] {
            match assess(&spec) {
                Assessment::Incomplete { missing, mismatched } => {
                    assert!(missing.is_empty());
                    assert_eq!(mismatched.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), [name]);
                }
                other => panic!("{other:?}"),
            }
        }
    }

    #[test]
    fn a_spec_that_cannot_be_read_decides_nothing() {
        assert!(matches!(assess("not json"), Assessment::Unreadable(_)));
        assert!(matches!(assess("{}"), Assessment::Unreadable(_)));
        assert!(matches!(assess("[]"), Assessment::Unreadable(_)));
        assert!(matches!(assess(r#"[{"event_v0": {}}]"#), Assessment::Unreadable(_)));
    }

    #[test]
    fn the_problem_text_lists_what_is_missing_and_what_differs() {
        let mismatched = vec![Mismatch {
            name: "deposit".to_string(),
            expected: "deposit(assets: i128) -> i128".to_string(),
            found: "deposit(amount: i128) -> i128".to_string(),
        }];
        let text = unsupported_problem("CVAULT", &["mint".to_string(), "redeem".to_string()], &mismatched);
        assert!(text.starts_with("CVAULT does not have the SEP-56 vault interface"));
        assert!(text.contains("Missing (2 of the 16 functions the checks call): mint, redeem."));
        assert!(text.contains(
            "deposit (expected deposit(assets: i128) -> i128, found deposit(amount: i128) -> i128)"
        ));
        assert!(text.ends_with("No check was run and no contract function was invoked."));
        // only the parts that apply
        let only_missing = unsupported_problem("CVAULT", &["mint".to_string()], &[]);
        assert!(!only_missing.contains("different arguments"));
    }
}
