//! Process tests of how an unreachable, silent or rate-limiting RPC is
//! reported: the built binary, the real `stellar` CLI, a Stellar config in a
//! temporary directory, and a fake RPC server on localhost. Nothing leaves this
//! machine.
//!
//! These tests need Stellar CLI v28 or newer on PATH, as the tool itself does.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const TESTNET: &str = "Test SDF Network ; September 2015";
const VAULT: &str = "CAPH3KBZTQQCCP6QD5DRXFFFRAMTQVAGBTW5TLHEHLNJMXY7GKGIJBNQ";
/// A public key only; no secret key is written anywhere.
const LOCAL: &str = "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF";
const IDENTITIES: [&str; 7] = ["alice", "bob", "carol", "dave", "erin", "frank", "grace"];

/// How the fake RPC answers.
const ANSWER: u8 = 0;
/// Reads the request and never answers.
const SILENT: u8 = 1;
/// Closes the connection without answering.
const CLOSE: u8 = 2;
/// Answers HTTP 429 Too Many Requests.
const TOO_MANY: u8 = 3;

struct FakeRpc {
    url: String,
    mode: Arc<AtomicU8>,
    methods: Arc<Mutex<Vec<String>>>,
}

impl FakeRpc {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let mode = Arc::new(AtomicU8::new(ANSWER));
        let methods = Arc::new(Mutex::new(Vec::new()));
        let (shared_mode, seen) = (mode.clone(), methods.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let (mode, seen) = (shared_mode.clone(), seen.clone());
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
                        let response = match mode.load(Ordering::SeqCst) {
                            SILENT => {
                                // Wait until the client goes away.
                                let mut rest = Vec::new();
                                let _ = reader.read_to_end(&mut rest);
                                return;
                            }
                            CLOSE => return,
                            TOO_MANY => "HTTP/1.1 429 Too Many Requests\r\ncontent-length: 0\r\n\r\n".to_string(),
                            _ => {
                                let id = request["id"].clone();
                                let reply = match method.as_str() {
                                    "getNetwork" => serde_json::json!({"jsonrpc": "2.0", "id": id,
                                        "result": {"passphrase": TESTNET, "protocolVersion": 23}}),
                                    "getVersionInfo" => serde_json::json!({"jsonrpc": "2.0", "id": id,
                                        "result": {"version": "fake", "commitHash": "fake", "buildTimestamp": "fake",
                                            "captiveCoreVersion": "fake", "protocolVersion": 23}}),
                                    _ => serde_json::json!({"jsonrpc": "2.0", "id": id,
                                        "error": {"code": -32601, "message": "not served by the test"}}),
                                }
                                .to_string();
                                format!(
                                    "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{reply}",
                                    reply.len()
                                )
                            }
                        };
                        if stream.write_all(response.as_bytes()).is_err() {
                            return;
                        }
                    }
                });
            }
        });
        FakeRpc { url, mode, methods }
    }

    fn set(&self, mode: u8) {
        self.mode.store(mode, Ordering::SeqCst);
    }

    fn methods(&self) -> Vec<String> {
        self.methods.lock().unwrap().clone()
    }
}

/// A temporary Stellar config with the seven identities and a local network
/// entry called `testnet` that points at the fake.
struct Home(PathBuf);

impl Home {
    fn new(name: &str, rpc: &FakeRpc) -> Self {
        let dir = std::env::temp_dir().join(format!("aegis-rpcerr-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("stellar/identity")).unwrap();
        std::fs::create_dir_all(dir.join("stellar/network")).unwrap();
        for identity in IDENTITIES {
            let file = dir.join(format!("stellar/identity/{identity}.toml"));
            std::fs::write(file, format!("public_key = \"{LOCAL}\"\n")).unwrap();
        }
        let home = Home(dir);
        // Confirm that `stellar` reads the entry; without that a test could
        // reach the real network.
        let added = home
            .stellar(&["network", "add", "testnet", "--rpc-url", &rpc.url, "--network-passphrase", TESTNET])
            .output()
            .expect("these tests need the stellar CLI on PATH");
        assert!(added.status.success(), "{}", String::from_utf8_lossy(&added.stderr));
        let _ = home.stellar(&["network", "info", "--network", "testnet"]).output();
        assert!(rpc.methods().contains(&"getNetwork".to_string()), "the testnet entry is not read");
        home
    }

    fn stellar(&self, args: &[&str]) -> Command {
        let mut command = Command::new("stellar");
        command.args(args);
        self.isolate(&mut command);
        command
    }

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

    fn run(&self, env: &[(&str, &str)]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_sep56-vault-guard"));
        command.args(["--vault", VAULT, "--output", "json"]);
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

fn preflight(output: &Output) -> serde_json::Value {
    let stdout = String::from_utf8_lossy(&output.stdout);
    serde_json::from_str(&stdout).unwrap_or_else(|_| {
        panic!("not a preflight object; stdout: {stdout}; stderr: {}", String::from_utf8_lossy(&output.stderr))
    })
}

#[test]
fn an_rpc_that_closes_the_connection_is_rpc_unavailable_not_the_vault() {
    let rpc = FakeRpc::start();
    let home = Home::new("close", &rpc);
    rpc.set(CLOSE);
    let output = home.run(&[]);
    assert_eq!(output.status.code(), Some(2));
    let error = preflight(&output);
    assert_eq!(error["code"], "rpc_unavailable");
    assert!(error["problem"].as_str().unwrap().contains("could not be reached"), "{error}");
}

#[test]
fn an_rpc_that_never_answers_is_stopped_by_the_command_limit() {
    let rpc = FakeRpc::start();
    let home = Home::new("silent", &rpc);
    rpc.set(SILENT);
    let started = Instant::now();
    let output = home.run(&[("AEGIS_COMMAND_TIMEOUT_SECS", "2")]);
    // Without the limit Stellar CLI waits about 60 s for the answer.
    assert!(started.elapsed() < Duration::from_secs(30), "took {:?}", started.elapsed());
    assert_eq!(output.status.code(), Some(2));
    let error = preflight(&output);
    assert_eq!(error["code"], "rpc_unavailable");
    assert!(error["problem"].as_str().unwrap().contains("did not answer in time"), "{error}");
}

#[test]
fn an_rpc_that_answers_429_is_rpc_unavailable() {
    let rpc = FakeRpc::start();
    let home = Home::new("429", &rpc);
    rpc.set(TOO_MANY);
    let output = home.run(&[]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(preflight(&output)["code"], "rpc_unavailable");
}
