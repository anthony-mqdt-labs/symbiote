//! symbiote.sock client. Spawns the daemon when it isn't running and reconnects
//! (respawning if needed) when the connection drops — the UI never dies with the daemon.
//! Outbound messages are queued until the socket is writable, so no click is lost during a restart.

use futures::channel::mpsc::UnboundedSender;
use serde_json::json;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use symbiote_core::daemon::sock_path;
use symbiote_core::model::{ClientMsg, UiMsg};
use symbiote_core::util::log;

/// Everything the UI sends, in order, whether or not the socket is currently up.
struct Outbox {
    stream: Option<UnixStream>,
    queue: VecDeque<ClientMsg>,
}

impl Outbox {
    fn new() -> Self {
        Self { stream: None, queue: VecDeque::new() }
    }

    /// Best effort: a failed message stays at the head for the next attempt.
    fn flush(&mut self) {
        let Some(w) = self.stream.as_mut() else { return };
        while let Some(m) = self.queue.front() {
            let Ok(line) = serde_json::to_string(m) else {
                self.queue.pop_front();
                continue;
            };
            if let Err(e) = w.write_all(format!("{line}\n").as_bytes()) {
                log("warn", "ipc_send_failed", json!({"message": e.to_string()}));
                return;
            }
            self.queue.pop_front();
        }
    }

    fn push(&mut self, m: ClientMsg) {
        self.queue.push_back(m);
        self.flush();
    }
}

#[derive(Clone)]
pub struct Client {
    outbox: Arc<Mutex<Outbox>>,
}

/// The `symbiote` CLI ships next to `symbiote-app`; $SYMBIOTE_BIN overrides.
pub fn daemon_bin() -> PathBuf {
    std::env::var_os("SYMBIOTE_BIN").map(PathBuf::from).unwrap_or_else(|| {
        std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("symbiote"))).unwrap_or_else(|| PathBuf::from("symbiote"))
    })
}

fn connect_or_spawn(root: &Path) -> std::io::Result<UnixStream> {
    let sock = sock_path(root);
    if let Ok(s) = UnixStream::connect(&sock) {
        return Ok(s);
    }
    let bin = daemon_bin();
    let child = Command::new(&bin).args(["daemon", "--root"]).arg(root).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0).spawn()?;
    log("info", "worker_spawned", json!({"worker": "daemon", "pid": child.id(), "exe": bin}));
    let t = Instant::now();
    loop {
        match UnixStream::connect(&sock) {
            Ok(s) => return Ok(s),
            Err(e) if t.elapsed() > Duration::from_secs(5) => return Err(e),
            Err(_) => std::thread::sleep(Duration::from_millis(50)),
        }
    }
}

/// Publish connection state only on change; retries must not repaint the UI every 500ms.
fn publish_status(tx: &UnboundedSender<UiMsg>, last: &mut Option<Option<String>>, error: Option<String>) {
    // Outer None = nothing published yet; connected (error None) is still a real transition.
    if *last == Some(error.clone()) {
        return;
    }
    *last = Some(error.clone());
    let _ = tx.unbounded_send(UiMsg::ConnectionStatus { connected: error.is_none(), error });
}

impl Client {
    pub fn start(root: PathBuf, tx: UnboundedSender<UiMsg>) -> Self {
        let outbox = Arc::new(Mutex::new(Outbox::new()));
        let o = outbox.clone();
        std::thread::spawn(move || {
            let mut last_status: Option<Option<String>> = None;
            loop {
                match connect_or_spawn(&root) {
                    Ok(stream) => {
                        log("info", "ipc_connected", json!({"sock": sock_path(&root)}));
                        let Ok(out) = stream.try_clone() else { continue };
                        {
                            let mut boxed = o.lock().unwrap();
                            boxed.stream = Some(out);
                            // The typed hello must lead, ahead of anything queued while offline.
                            boxed.queue.push_front(ClientMsg::Hello { role: "ui".into() });
                            boxed.flush();
                        }
                        publish_status(&tx, &mut last_status, None);
                        for line in BufReader::new(stream).lines() {
                            let Ok(line) = line else { break };
                            match serde_json::from_str::<UiMsg>(&line) {
                                Ok(m) => {
                                    if tx.unbounded_send(m).is_err() {
                                        return; // UI is gone
                                    }
                                }
                                Err(e) => log("warn", "framing_error", json!({"raw": line.chars().take(256).collect::<String>(), "error": e.to_string()})),
                            }
                        }
                        o.lock().unwrap().stream = None;
                        publish_status(&tx, &mut last_status, Some("Connection lost — restarting the daemon…".into()));
                    }
                    Err(e) => {
                        log("error", "ipc_connect_failed", json!({"message": e.to_string(), "retry_in_ms": 500}));
                        publish_status(&tx, &mut last_status, Some(format!("Daemon unavailable: {e}. Retrying…")));
                    }
                }
                if tx.is_closed() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(500));
            }
        });
        Self { outbox }
    }

    pub fn send(&self, m: ClientMsg) {
        self.outbox.lock().unwrap().push(m);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_sends_are_replayed_on_reconnect_in_order() {
        let mut boxed = Outbox::new();
        boxed.push(ClientMsg::RunProbe);
        boxed.push(ClientMsg::Advance);
        assert_eq!(boxed.queue.len(), 2, "writes while disconnected stay queued");

        let (left, right) = UnixStream::pair().unwrap();
        boxed.stream = Some(left);
        boxed.flush();
        let mut reader = BufReader::new(right);
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        assert_eq!(serde_json::from_str::<ClientMsg>(line.trim()).unwrap(), ClientMsg::RunProbe);
        line.clear();
        reader.read_line(&mut line).unwrap();
        assert_eq!(serde_json::from_str::<ClientMsg>(line.trim()).unwrap(), ClientMsg::Advance);
        assert!(boxed.queue.is_empty());
    }

    #[test]
    fn status_publishes_only_on_change() {
        use futures::{executor, StreamExt};
        let (tx, mut rx) = futures::channel::mpsc::unbounded();
        let mut last = None;
        publish_status(&tx, &mut last, None);
        publish_status(&tx, &mut last, None);
        publish_status(&tx, &mut last, Some("down".into()));
        publish_status(&tx, &mut last, Some("down".into()));
        drop(tx);
        let got: Vec<UiMsg> = executor::block_on(async {
            let mut v = vec![];
            while let Some(m) = rx.next().await {
                v.push(m);
            }
            v
        });
        assert_eq!(got.len(), 2);
        assert_eq!(got[0], UiMsg::ConnectionStatus { connected: true, error: None });
        assert_eq!(got[1], UiMsg::ConnectionStatus { connected: false, error: Some("down".into()) });
    }
}
