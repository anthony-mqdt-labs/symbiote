//! `symbiote` CLI: daemon, zsh hook emitter, `run` wrapper, and track self-verification.

use serde_json::json;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Command, ExitCode, Stdio};
use symbiote_core::daemon::{self, resolve_root, send_once};
use symbiote_core::model::{ClientMsg, ControlOp, UiMsg};
use symbiote_core::util::{init_log, log, now_ms};
use symbiote_core::{capstone, challenge, reference, track, verify};

const USAGE: &str = "usage:
  symbiote daemon [--root DIR]
  symbiote emit cmd_end --exit N --duration MS [--pipestatus a,b] -- CMD...
  symbiote run -- CMD...            run through a pipe, report output to the daemon
  symbiote ref [WORDS|PAGE]          look something up in the reference; no words lists it all
  symbiote tracks                   list bundled tracks
  symbiote verify-track <id|all> [--git] [--keep]
  symbiote verify-challenges [id] [--fill]   check the bundled problems; --fill writes missing outputs
  symbiote capstone [--json]        show the board (CAPSTONE.md): steps, checks, messages
  symbiote capstone say <text> --as NAME [--on STEP]
  symbiote capstone set <step> todo|doing|review --as NAME
  symbiote capstone wait [--as NAME] [--timeout SECONDS]   print what the learner wrote since NAME's last message, or wait for it (default 600)
  symbiote control get|reload [--root DIR]
  symbiote control set <key> <json-value> [--root DIR]
  symbiote control inject-aid <json-file> [--root DIR]   (debug builds only)";

fn flag(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

fn after_dashes(args: &[String]) -> String {
    args.iter().position(|a| a == "--").map(|i| args[i + 1..].join(" ")).unwrap_or_default()
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let sub = args.get(1).map(String::as_str).unwrap_or("");
    let component = match sub {
        "daemon" => "symbiote-daemon",
        "emit" | "run" => "symbiote-hook",
        _ => "symbiote-cli",
    };
    init_log(component);
    let started = std::time::Instant::now();
    if sub != "emit" {
        // The text of a board message or a search is the user's: log the subcommand only.
        let shown = match sub {
            "capstone" => 2,
            "ref" => 1,
            _ => 4,
        };
        log("info", "process_start", json!({"exe": args[0], "args": args[1..].iter().take(shown).collect::<Vec<_>>(), "ppid": unsafe { libc::getppid() }, "cwd": std::env::current_dir().ok()}));
    }
    let code = match sub {
        "daemon" => match daemon::run(resolve_root(flag(&args, "--root").map(PathBuf::from))) {
            Ok(()) => 0,
            Err(e) => {
                log("critical", "daemon_failed", json!({"error_type": "io", "message": e.to_string()}));
                eprintln!("symbiote daemon: {e}");
                1
            }
        },
        "emit" => emit(&args),
        "run" => run(&args),
        "tracks" => {
            for t in track::list_tracks() {
                println!("{}{:<6} {} — {}", if t.recommended { "➡️ " } else { "   " }, t.id, t.title, t.capstone_goal);
            }
            0
        }
        "ref" => look_up(&args[2..].join(" ")),
        "verify-track" => verify_tracks(&args),
        "verify-challenges" => {
            let only = args.get(2).filter(|a| !a.starts_with("--"));
            u8::from(challenge::verify_library(only.map(String::as_str), args.iter().any(|a| a == "--fill")) > 0)
        }
        "capstone" => capstone_cmd(&args),
        "control" => control(&args),
        _ => {
            eprintln!("{USAGE}");
            2
        }
    };
    if sub != "emit" {
        log("info", "process_exit", json!({"exit_code": code, "wall_ms": started.elapsed().as_millis() as u64, "peak_rss_bytes": symbiote_core::util::peak_rss_bytes()}));
    }
    ExitCode::from(code)
}

/// `symbiote ref select`: the best page as Markdown, and what else fits. Works without the app.
fn look_up(query: &str) -> u8 {
    let lib = reference::library();
    if query.trim().is_empty() {
        for s in &lib.shelves {
            println!("{} · {}", s.title, s.about);
            s.pages.iter().for_each(|p| println!("  {:<24} {}", p.id, p.title));
        }
        return u8::from(lib.shelves.is_empty());
    }
    let hits = lib.page(query.trim()).map(|p| vec![p]).unwrap_or_else(|| lib.search(query, None, 6));
    let Some((best, rest)) = hits.split_first() else {
        eprintln!("nothing about that in the reference");
        return 1;
    };
    println!("# {}\n\n{}\n", best.title, best.shown());
    best.docs.iter().for_each(|(t, u)| println!("{t}: {u}"));
    if !rest.is_empty() {
        println!("\nAlso:");
        rest.iter().for_each(|p| println!("  symbiote ref {:<22} {}", p.id, p.title));
    }
    0
}

/// Hot path from zsh precmd: one connect, one write, silent on failure.
fn emit(args: &[String]) -> u8 {
    let msg = ClientMsg::CmdEnd {
        cmd: after_dashes(args),
        exit_code: flag(args, "--exit").and_then(|s| s.parse().ok()).unwrap_or(-1),
        duration_ms: flag(args, "--duration").and_then(|s| s.parse().ok()).unwrap_or(0),
        pipestatus: flag(args, "--pipestatus").map(|s| s.split(',').filter_map(|x| x.parse().ok()).collect()).unwrap_or_default(),
        output_head: None,
    };
    if let Err(e) = send_once(&resolve_root(None), &msg) {
        log("warn", "emit_failed", json!({"message": e.to_string()}));
    }
    0
}

/// `symbiote capstone …`: how an agent (or the learner) reads and writes the board. Works on the
/// file itself, so it does not need the app to be open; an open app sees the change and redraws.
fn capstone_cmd(args: &[String]) -> u8 {
    let root = resolve_root(flag(args, "--root").map(PathBuf::from));
    let mut pos: Vec<&str> = vec![];
    let mut it = args[2..].iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--root" | "--as" | "--on" | "--timeout" => {
                it.next();
            }
            "--json" => {}
            _ => pos.push(a),
        }
    }
    let by = capstone::writer(&flag(args, "--as").unwrap_or_default());
    // Only the app speaks for the learner.
    let named = || match by.as_str() {
        "" => Err("say who you are: --as NAME".to_string()),
        capstone::YOU | capstone::ASSISTANT => Err(format!("--as {by} is taken: use your own name")),
        _ => Ok(()),
    };
    let load = || capstone::load(&root).and_then(|v| v.ok_or(format!("there is no {} in {}", capstone::FILE, root.display())));
    let r = match pos.as_slice() {
        [] => load().map(|v| {
            if args.iter().any(|a| a == "--json") {
                println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
            } else {
                print_board(&v);
            }
        }),
        ["say", text] => named().and_then(|()| capstone::say(&root, &by, flag(args, "--on").as_deref(), text)),
        ["set", step, state] => named().and_then(|()| capstone::set_state(&root, step, state, &by)),
        ["wait"] => load().and_then(|v| {
            let secs = flag(args, "--timeout").and_then(|s| s.parse().ok()).unwrap_or(600);
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(secs);
            let last = |v: &symbiote_core::model::CapstoneView, who: &str| v.messages.iter().filter(|m| m.by == who).map(|m| m.ts.clone()).max();
            let mine = |v: &symbiote_core::model::CapstoneView| last(v, capstone::YOU).unwrap_or_default();
            // With a name, "new" is anything since that agent last wrote, so a message that
            // arrived while it was working is not missed. Without one, anything from now on.
            let seen = if by.is_empty() { mine(&v) } else { last(&v, &by).unwrap_or_default() };
            loop {
                // An editor may be halfway through a save: an error here only means look again.
                if let Some(v) = load().ok().filter(|v| mine(v) > seen) {
                    v.messages.iter().filter(|m| m.by == capstone::YOU && m.ts > seen).for_each(print_msg);
                    return Ok(());
                }
                if std::time::Instant::now() >= deadline {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
            Err(format!("no new message from the learner in {secs}s"))
        }),
        _ => {
            eprintln!("{USAGE}");
            return 2;
        }
    };
    match r {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("symbiote capstone: {e}");
            1
        }
    }
}

fn print_msg(m: &symbiote_core::model::CapMsg) {
    println!("{} · {}{}: {}", m.by, m.ts, m.on.as_ref().map(|s| format!(" · {s}")).unwrap_or_default(), m.text);
}

fn print_board(v: &symbiote_core::model::CapstoneView) {
    println!("{}\n{}\n", v.title, v.goal);
    for s in &v.steps {
        println!("[{}] {}: {}{}", s.state, s.id, s.title, s.checked.as_ref().map(|c| format!("  (check {c})")).unwrap_or_default());
    }
    println!();
    v.messages.iter().rev().take(10).rev().for_each(print_msg);
}

/// `symbiote control …`: one typed request over the daemon socket; never spawns a daemon.
fn control(args: &[String]) -> u8 {
    let mut pos: Vec<&str> = vec![];
    let mut it = args[2..].iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--root" => {
                it.next();
            }
            _ => pos.push(a),
        }
    }
    let op = match pos.as_slice() {
        ["get"] => ControlOp::Get,
        ["reload"] => ControlOp::Reload,
        ["set", key, value] => match serde_json::from_str(value) {
            Ok(value) => ControlOp::Set { key: key.to_string(), value },
            Err(e) => {
                eprintln!("symbiote control: value is not JSON ({e}); quote strings, e.g. '\"Mono\"'");
                return 2;
            }
        },
        ["inject-aid", file] => match std::fs::read_to_string(file).map_err(|e| e.to_string()).and_then(|s| serde_json::from_str(&s).map_err(|e| e.to_string())) {
            Ok(aid) => ControlOp::InjectAid { aid },
            Err(e) => {
                eprintln!("symbiote control: aid file: {e}");
                return 2;
            }
        },
        _ => {
            eprintln!("{USAGE}");
            return 2;
        }
    };
    let req_id = format!("cli-{}-{}", std::process::id(), now_ms());
    let root = resolve_root(flag(args, "--root").map(PathBuf::from));
    let sock = std::env::var_os("SYMBIOTE_SOCK").map(PathBuf::from).unwrap_or_else(|| daemon::sock_path(&root));
    match control_roundtrip(&sock, ClientMsg::Control { req_id: req_id.clone(), op }, &req_id) {
        Ok(reply) => {
            println!("{}", serde_json::to_string_pretty(&reply).unwrap_or_default());
            u8::from(!matches!(reply, UiMsg::ControlResult { ok: true, .. }))
        }
        Err(e) => {
            eprintln!("symbiote control: {e} (is the daemon running at {}?)", root.display());
            1
        }
    }
}

fn control_roundtrip(sock: &std::path::Path, msg: ClientMsg, req_id: &str) -> std::io::Result<UiMsg> {
    let timeout = std::time::Duration::from_secs(5);
    let deadline = std::time::Instant::now() + timeout;
    let mut s = std::os::unix::net::UnixStream::connect(sock)?;
    s.set_write_timeout(Some(timeout))?;
    s.write_all(format!("{}\n", serde_json::to_string(&msg)?).as_bytes())?;
    let mut r = BufReader::new(s);
    let mut line = String::new();
    loop {
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            return Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "no reply within 5s"));
        }
        r.get_ref().set_read_timeout(Some(left))?;
        line.clear();
        if r.read_line(&mut line)? == 0 {
            return Err(std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "daemon closed the connection"));
        }
        if let Ok(m @ UiMsg::ControlResult { .. }) = serde_json::from_str::<UiMsg>(&line) {
            if matches!(&m, UiMsg::ControlResult { req_id: r, .. } if r == req_id) {
                return Ok(m);
            }
        }
    }
}

/// `symbiote run <cmd>`: tee output to the terminal and hand the daemon the captured head.
fn run(args: &[String]) -> u8 {
    let cmd = after_dashes(args);
    if cmd.is_empty() {
        eprintln!("{USAGE}");
        return 2;
    }
    let start = std::time::Instant::now();
    let mut child = match Command::new("/bin/sh").arg("-c").arg(format!("exec 2>&1; {cmd}")).stdout(Stdio::piped()).spawn() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("symbiote run: {e}");
            return 127;
        }
    };
    let mut captured = Vec::new();
    if let Some(mut out) = child.stdout.take() {
        let mut buf = [0u8; 8192];
        while let Ok(n) = out.read(&mut buf) {
            if n == 0 {
                break;
            }
            let _ = std::io::stdout().write_all(&buf[..n]);
            let _ = std::io::stdout().flush();
            captured.extend_from_slice(&buf[..n]);
        }
    }
    let exit = child.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
    let output = String::from_utf8_lossy(&captured).into_owned();
    let msg = ClientMsg::CmdEnd { cmd, exit_code: exit, duration_ms: start.elapsed().as_millis() as u64, pipestatus: vec![exit], output_head: Some(output) };
    let _ = send_once(&resolve_root(None), &msg);
    exit.clamp(0, 255) as u8
}

/// Walk every slice of a track through the real gate, then play the learner:
/// apply the stub, then the reference, and require a green probe in the workspace itself.
fn verify_tracks(args: &[String]) -> u8 {
    let which = args.get(2).cloned().unwrap_or_default();
    let ids: Vec<String> = if which == "all" { track::list_tracks().into_iter().map(|t| t.id).collect() } else { vec![which] };
    let (use_git, keep) = (args.iter().any(|a| a == "--git"), args.iter().any(|a| a == "--keep"));
    let mut failed = 0;
    for id in ids {
        let Some(dir) = track::find_bundled(&id) else {
            eprintln!("unknown track {id:?}");
            return 2;
        };
        let t = match track::load(&dir) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("{id}: {e}");
                failed += 1;
                continue;
            }
        };
        let ws = std::env::temp_dir().join(format!("symbiote-trackcheck-{id}-{}", now_ms()));
        std::fs::create_dir_all(&ws).expect("temp workspace");
        let git = |a: &[&str]| Command::new("git").arg("-C").arg(&ws).args(["-c", "user.name=symbiote", "-c", "user.email=placeholder@example.com"]).args(a).output();
        if let Err(e) = track::copy_overlay(&dir.join("scaffold"), &ws) {
            eprintln!("{id}: scaffold: {e}");
            failed += 1;
            continue;
        }
        if use_git {
            let _ = git(&["init", "-q"]);
            let _ = git(&["add", "-A"]);
            let _ = git(&["commit", "-qm", "scaffold"]);
        }
        println!("── {} ({} slices) in {}", t.def.title, t.slices.len(), ws.display());
        for s in &t.slices {
            let t0 = std::time::Instant::now();
            // load() drops bad practice items, so check the raw file: authors must see the failure.
            let raw = track::read_def::<symbiote_core::model::Slice>(&t.slice_dir(&s.id), "slice");
            let gate = raw.and_then(|r| track::check_practice(&r)).and_then(|_| verify::gate(&ws, &t, s));
            let learner = gate.as_ref().map_err(String::clone).and_then(|_| {
                let sd = t.slice_dir(&s.id);
                track::copy_overlay(&sd.join("files"), &ws)?;
                track::apply_wire(s, &ws)?;
                track::copy_overlay(&sd.join("solution"), &ws)?;
                let r = verify::run_shell(&s.probe_cmd, &ws, verify::PROBE_TIMEOUT);
                if r.exit != 0 {
                    return Err(format!("workspace probe red after reference:\n{}", verify::failure_excerpt(&r.output)));
                }
                for c in &s.static_checks {
                    let r = verify::run_shell(c, &ws, verify::PROBE_TIMEOUT);
                    if r.exit != 0 {
                        return Err(format!("workspace check `{c}` failed:\n{}", verify::failure_excerpt(&r.output)));
                    }
                }
                Ok(())
            });
            match learner {
                Ok(()) => println!("  ✓ {:<24} red→green verified ({:.1}s)", s.id, t0.elapsed().as_secs_f32()),
                Err(e) => {
                    failed += 1;
                    println!("  ✗ {:<24} {e}", s.id);
                }
            }
            if use_git {
                let _ = git(&["add", "-A"]);
                let _ = git(&["commit", "-qm", &s.id]);
            }
        }
        if !keep {
            let _ = std::fs::remove_dir_all(&ws);
        }
    }
    u8::from(failed > 0)
}
