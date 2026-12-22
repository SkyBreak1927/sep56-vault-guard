//! Process tests of the network selection: the built binary, the real `stellar`
//! CLI, a Stellar config in a temporary directory, and fake RPC servers on
//! localhost that record every request. Nothing leaves this machine.
//!
//! These tests need Stellar CLI v28 or newer on PATH, as the tool itself does.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::{Arc, Mutex};

const MAINNET: &str = "Public Global Stellar Network ; September 2015";
const TESTNET: &str = "Test SDF Network ; September 2015";
/// Any contract address: no fake serves it. (Not the CLI's default vault, which
/// `--network mainnet` refuses.)
const VAULT: &str = "CAPH3KBZTQQCCP6QD5DRXFFFRAMTQVAGBTW5TLHEHLNJMXY7GKGIJBNQ";
/// Public keys only; no secret key is written anywhere.
const SOURCE: &str = "GADM7IRJPB5WVSD5CGLEMMWHWUP7TPCX63F75FWXOYU3UWVYHA4LNNF6";
const LOCAL: &str = "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF";
const IDENTITIES: [&str; 7] = ["alice", "bob", "carol", "dave", "erin", "frank", "grace"];

/// A JSON-RPC server that reports one passphrase and answers every other
/// method with an error. It records the method of every request.
struct FakeRpc {
    url: String,
    methods: Arc<Mutex<Vec<String>>>,
}

impl FakeRpc {
    fn start(passphrase: &'static str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let methods = Arc::new(Mutex::new(Vec::new()));
        let seen = methods.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let seen = seen.clone();
                std::thread::spawn(move || {
                    let mut reader = BufReader::new(stream.try_clone().unwrap());
                    loop {
                        let mut length = 0;
                        let mut line = String::new();
                        loop {
                            line.clear();
                            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                                return;
                            }
                            if line == "\r\n" {
                                break;
                            }
                            if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                                length = v.trim().parse().unwrap();
                            }
                        }
                        let mut body = vec![0; length];
                        if reader.read_exact(&mut body).is_err() {
                            return;
                        }
                        let request: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
                        let method = request["method"].as_str().unwrap_or("?").to_string();
                        seen.lock().unwrap().push(method.clone());
                        let id = request["id"].clone();
                        let reply = match method.as_str() {
                            "getNetwork" => serde_json::json!({"jsonrpc": "2.0", "id": id,
                                "result": {"passphrase": passphrase, "protocolVersion": 23}}),
                            "getVersionInfo" => serde_json::json!({"jsonrpc": "2.0", "id": id,
                                "result": {"version": "fake", "commitHash": "fake", "buildTimestamp": "fake",
                                    "captiveCoreVersion": "fake", "protocolVersion": 23}}),
                            _ => serde_json::json!({"jsonrpc": "2.0", "id": id,
                                "error": {"code": -32601, "message": "not served by the test"}}),
                        }
                        .to_string();
                        let response = format!(
                            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{reply}",
                            reply.len()
                        );
                        if stream.write_all(response.as_bytes()).is_err() {
                            return;
                        }
                    }
                });
            }
        });
        FakeRpc { url, methods }
    }

    fn methods(&self) -> Vec<String> {
        self.methods.lock().unwrap().clone()
    }
}

/// A temporary Stellar config with the seven identities the tool expects.
struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("aegis-net-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("stellar/identity")).unwrap();
        std::fs::create_dir_all(dir.join("stellar/network")).unwrap();
        for identity in IDENTITIES {
            let file = dir.join(format!("stellar/identity/{identity}.toml"));
            std::fs::write(file, format!("public_key = \"{LOCAL}\"\n")).unwrap();
        }
        Home(dir)
    }

    /// Adds a local network entry called `testnet`, which replaces the
    /// built-in one, and confirms that `stellar` reads it. Without that
    /// confirmation a test could reach the real network.
    fn testnet_entry(&self, rpc: &FakeRpc) {
        let added = self
            .stellar(&["network", "add", "testnet", "--rpc-url", &rpc.url, "--network-passphrase", TESTNET])
            .output()
            .expect("these tests need the stellar CLI on PATH");
        assert!(added.status.success(), "{}", String::from_utf8_lossy(&added.stderr));
        let _ = self.stellar(&["network", "info", "--network", "testnet"]).output();
        assert!(rpc.methods().contains(&"getNetwork".to_string()), "the testnet entry is not read");
        rpc.methods.lock().unwrap().clear();
    }

    fn stellar(&self, args: &[&str]) -> Command {
        let mut command = Command::new("stellar");
        command.args(args);
        self.isolate(&mut command);
        command
    }

    /// Points a process at this config and nothing of the developer's.
    fn isolate(&self, command: &mut Command) {
        command
            .current_dir(&self.0)
            .env("XDG_CONFIG_HOME", &self.0)
            .env("XDG_DATA_HOME", &self.0)
            .env("STELLAR_NO_UPDATE_CHECK", "1")
            .env("NO_PROXY", "127.0.0.1,localhost")
            .env_remove("STELLAR_CONFIG_HOME")
            .env_remove("AEGIS_MAINNET_RPC_URL");
    }

    fn log(&self) -> PathBuf {
        self.0.join("commands.jsonl")
    }

    fn log_text(&self) -> String {
        std::fs::read_to_string(self.log()).unwrap_or_default()
    }

    fn run(&self, args: &[&str], env: &[(&str, &str)]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_sep56-vault-guard"));
        command.args(args);
        self.isolate(&mut command);
        for (name, value) in env {
            command.env(name, value);
        }
        command.output().expect("the built binary starts")
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn error_code(output: &Output) -> String {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let value: serde_json::Value = serde_json::from_str(&stdout).unwrap_or_else(|_| {
        panic!(
            "not a preflight object; stdout: {stdout}; stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        )
    });
    value["code"].as_str().unwrap().to_string()
}

fn nothing_was_sent(rpc: &FakeRpc) {
    let methods = rpc.methods();
    assert!(methods.iter().all(|m| m != "sendTransaction"), "{methods:?}");
}

#[test]
fn mainnet_without_rpc_url_exits_2_without_any_stellar_command() {
    let home = Home::new("no-rpc");
    let log = home.log();
    // An empty PATH as well: the answer does not depend on `stellar`.
    let output = home.run(
        &["--network", "mainnet", "--vault", VAULT, "--source-address", SOURCE, "--output", "json",
          "--command-log", log.to_str().unwrap()],
        &[("PATH", "")],
    );
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(error_code(&output), "mainnet_rpc_missing");
    assert!(log.exists() && home.log_text().is_empty(), "{}", home.log_text());
}

#[test]
fn mainnet_only_options_are_refused_on_testnet() {
    let home = Home::new("options");
    for args in [["--rpc-url", "http://127.0.0.1:9"], ["--source-address", SOURCE], ["--network-passphrase", MAINNET]] {
        let output = home.run(&args, &[]);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(String::from_utf8_lossy(&output.stderr).contains("--network mainnet only"), "{args:?}");
    }
    let output = home.run(&["--skip-security-copy"], &[]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("--network mainnet only"));
    let output = home.run(&["--network", "mainnet"], &[]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("needs --vault"));
}

#[test]
fn depositor_and_holder_need_the_read_only_mode_and_a_public_key() {
    let home = Home::new("read-only-options");
    for args in [["--depositor", SOURCE], ["--holder", SOURCE]] {
        let output = home.run(&args, &[]);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(String::from_utf8_lossy(&output.stderr).contains("for --read-only or --network mainnet only"), "{args:?}");
    }
    let output = home.run(&["--read-only", "--holder", "alice"], &[]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("--holder takes a public key"));
}

#[test]
fn compare_simulation_is_refused_on_mainnet_and_in_the_read_only_mode() {
    let home = Home::new("compare");
    let rpc = FakeRpc::start(MAINNET);
    let file = home.0.join("compare.jsonl");
    let file = file.to_str().unwrap();
    let mainnet = ["--network", "mainnet", "--vault", VAULT, "--source-address", SOURCE, "--rpc-url", &rpc.url,
        "--compare-simulation", "--compare-file", file];
    let read_only = ["--read-only", "--compare-simulation", "--compare-file", file];
    for args in [&mainnet[..], &read_only[..]] {
        let output = home.run(args, &[]);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(String::from_utf8_lossy(&output.stderr).contains("normal Testnet run only"), "{args:?}");
    }
    assert!(rpc.methods().is_empty() && !std::path::Path::new(file).exists());
    // Each flag needs the other one.
    assert_eq!(home.run(&["--compare-simulation"], &[]).status.code(), Some(2));
    assert_eq!(home.run(&["--compare-file", file], &[]).status.code(), Some(2));
}

#[test]
fn a_source_address_of_a_local_identity_exits_2_with_no_rpc_request() {
    let home = Home::new("local-source");
    let rpc = FakeRpc::start(MAINNET);
    let output = home.run(
        &["--network", "mainnet", "--vault", VAULT, "--source-address", LOCAL, "--rpc-url", &rpc.url,
          "--output", "json"],
        &[],
    );
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(error_code(&output), "mainnet_address_refused");
    assert!(rpc.methods().is_empty(), "{:?}", rpc.methods());
}

#[test]
fn network_variables_pointing_at_mainnet_cannot_redirect_a_testnet_run() {
    let home = Home::new("testnet-env");
    let (testnet, mainnet) = (FakeRpc::start(TESTNET), FakeRpc::start(MAINNET));
    home.testnet_entry(&testnet);
    let log = home.log();
    let output = home.run(
        &["--vault", VAULT, "--output", "json", "--command-log", log.to_str().unwrap()],
        &[("STELLAR_RPC_URL", &mainnet.url), ("STELLAR_NETWORK_PASSPHRASE", MAINNET), ("STELLAR_NETWORK", "mainnet")],
    );
    assert!(mainnet.methods().is_empty(), "the other endpoint was reached: {:?}", mainnet.methods());
    assert!(testnet.methods().contains(&"getNetwork".to_string()), "{:?}", testnet.methods());
    // The fake serves no ledger entries, so the run stops at the contract check.
    assert_eq!(error_code(&output), "vault_not_a_contract");
    for name in ["STELLAR_RPC_URL", "STELLAR_NETWORK_PASSPHRASE", "STELLAR_NETWORK"] {
        assert!(home.log_text().contains(&format!("\"{name}\"")), "{name} not listed as removed");
    }
    nothing_was_sent(&testnet);
}

#[test]
fn network_variables_pointing_at_testnet_cannot_redirect_a_mainnet_run() {
    let home = Home::new("mainnet-env");
    let (mainnet, testnet) = (FakeRpc::start(MAINNET), FakeRpc::start(TESTNET));
    let output = home.run(
        &["--network", "mainnet", "--vault", VAULT, "--source-address", SOURCE, "--output", "json"],
        &[
            ("AEGIS_MAINNET_RPC_URL", &mainnet.url),
            ("STELLAR_RPC_URL", &testnet.url),
            ("STELLAR_NETWORK_PASSPHRASE", TESTNET),
            ("STELLAR_NETWORK", "testnet"),
            ("STELLAR_SEND", "yes"),
        ],
    );
    assert!(testnet.methods().is_empty(), "the other endpoint was reached: {:?}", testnet.methods());
    assert!(mainnet.methods().contains(&"getNetwork".to_string()), "{:?}", mainnet.methods());
    // The fake cannot simulate, so the run stops there.
    assert_eq!(error_code(&output), "mainnet_simulation_failed");
    assert_eq!(output.status.code(), Some(2));
    nothing_was_sent(&mainnet);
}

#[test]
fn a_local_testnet_entry_pointing_at_another_network_is_network_mismatch() {
    let home = Home::new("override");
    let other = FakeRpc::start(MAINNET);
    home.testnet_entry(&other);
    let output = home.run(&["--vault", VAULT, "--output", "json"], &[]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(error_code(&output), "network_mismatch");
    // Only the question "which network are you" was asked.
    let methods = other.methods();
    assert!(methods.iter().all(|m| m == "getNetwork" || m == "getVersionInfo"), "{methods:?}");
}

#[test]
fn the_command_log_does_not_contain_the_key_part_of_the_rpc_url() {
    let home = Home::new("redaction");
    let rpc = FakeRpc::start(MAINNET);
    let url = format!("{}/v1/SECRETKEY123", rpc.url);
    let log = home.log();
    let output = home.run(
        &["--network", "mainnet", "--vault", VAULT, "--source-address", SOURCE, "--rpc-url", &url,
          "--output", "json", "--command-log", log.to_str().unwrap()],
        &[],
    );
    let printed = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    assert!(!printed.contains("SECRETKEY123"), "{printed}");
    assert!(home.log_text().contains("\"--send=no\""), "{}", home.log_text());
    assert!(!home.log_text().contains("SECRETKEY123"), "{}", home.log_text());
}
