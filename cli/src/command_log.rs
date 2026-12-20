//! `--command-log <file>`: one JSON line for every argument list given to
//! `rpc::run_stellar`, written before the process starts.
//!
//! It is a record for the reader, not a control: the gate in `net.rs` is what
//! stops a command. No secret is written. The tool passes identity names and
//! public keys, never secret keys; an RPC URL is cut to its scheme and host;
//! and only the **names** of removed environment variables are listed.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;

use serde::Serialize;

use crate::net::{self, Refusal};

struct Log {
    file: File,
    written: u64,
}

static LOG: Mutex<Option<Log>> = Mutex::new(None);

/// Starts the log. The file is appended to, never truncated.
pub fn open(path: &Path) -> std::io::Result<()> {
    let file = OpenOptions::new().create(true).append(true).open(path)?;
    *LOG.lock().unwrap_or_else(|e| e.into_inner()) = Some(Log { file, written: 0 });
    Ok(())
}

/// Writes one command down, if a log is open.
pub fn record(args: &[String], refusal: Option<&Refusal>) {
    let mut guard = LOG.lock().unwrap_or_else(|e| e.into_inner());
    let Some(log) = guard.as_mut() else { return };
    log.written += 1;
    // A refused command starts no process, so nothing is removed from one.
    let removed: Vec<&str> = match refusal {
        Some(_) => Vec::new(),
        None => net::env_to_scrub().filter(|v| std::env::var_os(v).is_some()).collect(),
    };
    let text = line(log.written, args, refusal, &removed);
    if let Err(e) = writeln!(log.file, "{text}") {
        eprintln!("[WARN] the command log could not be written: {e}");
    }
}

#[derive(Serialize)]
struct Entry<'a> {
    seq: u64,
    args: Vec<String>,
    gate: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    refused_because: Option<String>,
    env_removed: &'a [&'a str],
}

fn line(seq: u64, args: &[String], refusal: Option<&Refusal>, env_removed: &[&str]) -> String {
    let entry = Entry {
        seq,
        args: net::redact_args(args),
        gate: if refusal.is_some() { "refused" } else { "allowed" },
        refused_because: refusal.map(|r| net::redact_urls(&r.to_string())),
        env_removed,
    };
    serde_json::to_string(&entry).expect("a log line is serializable")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_line_records_the_command_without_the_key_in_the_rpc_url() {
        let args = v(&["network", "info", "--rpc-url", "https://rpc.example.org/v1/KEY123"]);
        let text = line(3, &args, None, &["STELLAR_RPC_URL"]);
        assert!(!text.contains("KEY123"), "{text}");
        assert_eq!(
            text,
            r#"{"seq":3,"args":["network","info","--rpc-url","https://rpc.example.org/…"],"gate":"allowed","env_removed":["STELLAR_RPC_URL"]}"#
        );
    }

    #[test]
    fn a_refused_command_is_recorded_as_refused() {
        let args = v(&["contract", "deploy", "--rpc-url", "https://h.example"]);
        let refusal = net::mainnet_policy(&args).unwrap_err();
        let text = line(1, &args, Some(&refusal), &[]);
        assert!(text.contains(r#""gate":"refused""#) && text.contains("allow-list"), "{text}");
    }
}
