//! macOS sandbox for model-written (JIT) lesson code. `track::jit_commands_ok` limits the
//! commands; this limits what the test code they run can do. No network (localhost and unix
//! sockets included), no reads under the home folder except the toolchains, writes only to a
//! private temp dir, a Go cache of our own and Cargo's build output, and none of the daemon's
//! environment (it can hold API keys).
//!
//! The shared toolchain caches stay read-only and the project's `.git` and `.symbiote` are never
//! writable: either would let a test plant code that later runs outside the sandbox. Nor can a
//! test make symbolic links anywhere (a folder holding one could be moved into the project): the
//! daemon, which is not sandboxed, would follow it.
//!
//! Fails closed: without `sandbox-exec` (deprecated by Apple, present in macOS 27) nothing runs.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const SANDBOX_EXEC: &str = "/usr/bin/sandbox-exec";

/// Paths are passed as `-D` parameters, never spliced into the profile.
const PROFILE: &str = r#"(version 1)
(allow default)
(deny network*)
(deny appleevent-send)
(deny job-creation)
(deny mach-lookup)
(allow mach-lookup
  (global-name "com.apple.system.opendirectoryd.libinfo")
  (global-name "com.apple.system.notification_center")
  (global-name "com.apple.system.logger"))
(deny signal)
(allow signal (target same-sandbox))
(deny process-info*)
(allow process-info* (target same-sandbox))
(deny file-read* (subpath (param "HOME")))
(allow file-read-metadata (subpath (param "HOME")))
(allow file-read*
  (subpath (param "CWD")) (subpath (param "TMP")) (subpath (param "GOCACHE"))
  (subpath (string-append (param "HOME") "/.cargo/bin"))
  (subpath (string-append (param "HOME") "/.cargo/registry"))
  (subpath (string-append (param "HOME") "/.cargo/git"))
  (subpath (string-append (param "HOME") "/.rustup"))
  (subpath (string-append (param "HOME") "/go/bin"))
  (subpath (string-append (param "HOME") "/go/pkg/mod"))
  (subpath (string-append (param "HOME") "/.bun")))
(deny file-write*)
(allow file-write*
  (subpath (param "TMP")) (subpath (param "GOCACHE"))
  (subpath (string-append (param "CWD") "/target"))
  (literal (string-append (param "CWD") "/Cargo.lock")))
(deny file-write-create (vnode-type SYMLINK))
(allow file-write*
  (literal "/dev/null") (literal "/dev/stdout") (literal "/dev/stderr") (literal "/dev/tty")
  (literal "/dev/dtracehelper") (subpath "/dev/fd"))
"#;

/// A sandboxed `/bin/sh -c`; its private temp dir is removed on drop.
pub struct Sandboxed {
    pub command: Command,
    tmp: PathBuf,
}

impl Drop for Sandboxed {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.tmp);
    }
}

/// `cmd` in `cwd` under the profile. `path` is the PATH to search.
pub fn shell(cmd: &str, cwd: &Path, path: &str) -> Result<Sandboxed, String> {
    let home = std::env::var_os("HOME").filter(|h| !h.is_empty()).ok_or("no HOME")?;
    shell_in(Path::new(&home), cmd, cwd, path)
}

fn shell_in(home: &Path, cmd: &str, cwd: &Path, path: &str) -> Result<Sandboxed, String> {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    if !Path::new(SANDBOX_EXEC).is_file() {
        return Err(format!("{SANDBOX_EXEC} is missing"));
    }
    // The kernel matches resolved paths (/var is /private/var).
    let real = |p: &Path| fs::canonicalize(p).map_err(|e| format!("{}: {e}", p.display()));
    let (home, cwd) = (real(home)?, real(cwd)?);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = std::env::temp_dir().join(format!("symbiote-sandbox-{}-{}-{n}", std::process::id(), crate::util::now_ms()));
    let cache = home.join("Library/Caches/Symbiote/go-build");
    for d in [&tmp, &cache] {
        fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    let (tmp, cache) = (real(&tmp)?, real(&cache)?);
    // Cargo's home is a fresh one with only the downloaded packages linked in: the real one's
    // config and credentials can hold registry tokens.
    let cargo_home = tmp.join("cargo-home");
    fs::create_dir(&cargo_home).map_err(|e| e.to_string())?;
    for d in ["registry", "git"] {
        std::os::unix::fs::symlink(home.join(".cargo").join(d), cargo_home.join(d)).map_err(|e| e.to_string())?;
    }
    if cwd.join("Cargo.toml").is_file() {
        // Cargo makes `target` through a sibling temp dir, which the profile denies. A `target`
        // that is a link would move the writable area, so only a real directory is used.
        let target = cwd.join("target");
        let _ = fs::create_dir(&target);
        if !fs::symlink_metadata(&target).is_ok_and(|m| m.is_dir()) {
            return Err("target is not a directory".into());
        }
    }
    let param = |k: &str, v: &Path| {
        let mut s = std::ffi::OsString::from(format!("{k}="));
        s.push(v);
        s
    };
    let mut c = Command::new(SANDBOX_EXEC);
    c.args(["-p", PROFILE]);
    for (k, v) in [("HOME", &home), ("CWD", &cwd), ("TMP", &tmp), ("GOCACHE", &cache)] {
        c.arg("-D").arg(param(k, v));
    }
    c.args(["/bin/sh", "-c", cmd])
        .current_dir(&cwd)
        .env_clear()
        .env("HOME", &home)
        .env("PATH", path)
        .env("TMPDIR", &tmp)
        .env("LANG", "en_US.UTF-8")
        // Offline: use what is installed, and say so at once instead of timing out.
        .env("GOCACHE", &cache)
        .env("GOENV", "off")
        .env("GOPROXY", "off")
        .env("GOTOOLCHAIN", "local")
        .env("GOTELEMETRY", "off")
        .env("CARGO_HOME", &cargo_home)
        .env("RUSTUP_HOME", home.join(".rustup"))
        .env("CARGO_NET_OFFLINE", "true");
    Ok(Sandboxed { command: c, tmp })
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    /// A fake home with planted canaries, and a project in it as the app lays them out.
    fn home(name: &str) -> (PathBuf, PathBuf) {
        let home = std::env::temp_dir().join(format!("symbiote-sbx-test-{name}-{}", std::process::id()));
        let cwd = home.join("Symbiote/custom");
        for d in [".ssh", ".cargo", "Symbiote/custom/.git/hooks", "Symbiote/custom/.symbiote/shell", "Symbiote/other"] {
            fs::create_dir_all(home.join(d)).unwrap();
        }
        for f in [".ssh/id", ".cargo/credentials.toml", ".cargo/config.toml", "Symbiote/other/notes"] {
            fs::write(home.join(f), "CANARY").unwrap();
        }
        fs::write(cwd.join("a.txt"), "project").unwrap();
        (home, cwd)
    }

    /// (exit ok, stdout + stderr)
    fn run(home: &Path, cwd: &Path, cmd: &str) -> (bool, String) {
        let out = shell_in(home, cmd, cwd, "/usr/bin:/bin").unwrap().command.output().unwrap();
        (out.status.success(), format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
    }

    #[test]
    fn secrets_in_the_home_folder_cannot_be_read() {
        let (h, cwd) = home("read");
        assert_eq!(run(&h, &cwd, "cat a.txt"), (true, "project".into()), "the project itself is readable");
        for cmd in [
            "cat ~/.ssh/id",
            "cat ~/.cargo/credentials.toml",
            "cat ~/.cargo/config.toml",
            "cat ../other/notes",
            "ln -s ~/.ssh/id $TMPDIR/l && cat $TMPDIR/l",
            "ln ~/.ssh/id $TMPDIR/h && cat $TMPDIR/h",
        ] {
            let (ok, out) = run(&h, &cwd, cmd);
            assert!(!ok && !out.contains("CANARY"), "{cmd}: {out}");
        }
        let _ = fs::remove_dir_all(&h);
    }

    #[test]
    fn writes_stay_in_the_private_temp_dir_and_build_output() {
        let (h, cwd) = home("write");
        fs::write(cwd.join("Cargo.toml"), "").unwrap();
        assert!(run(&h, &cwd, "echo x > $TMPDIR/x && echo x > target/x && echo x > Cargo.lock").0);
        for f in ["a.txt", "new.txt", ".git/hooks/pre-commit", ".symbiote/shell/.zshrc", "../other/notes", "../../.cargo/config.toml", "../../.zshrc"] {
            let (ok, out) = run(&h, &cwd, &format!("echo pwned > {f}"));
            assert!(!ok, "{f}: {out}");
            assert!(!fs::read_to_string(cwd.join(f)).unwrap_or_default().contains("pwned"), "{f}");
        }
        // Links the daemon (or a later write) would follow out of the writable area.
        fs::write(cwd.join(".git/hooks/post-commit"), "mine").unwrap();
        for cmd in [
            "rm -f Cargo.lock; ln -s ~/.ssh/id Cargo.lock",
            "ln -s ~/.ssh target/l",
            "ln -s ~/.ssh/id $TMPDIR/l; rm -f Cargo.lock; mv $TMPDIR/l Cargo.lock",
            "mkdir $TMPDIR/d && ln -s ~/.ssh $TMPDIR/d/l; mv $TMPDIR/d target/d && test -L target/d/l",
            "ln a.txt target/h && echo pwned > target/h",
            "ln .git/hooks/post-commit target/g && echo pwned > target/g",
        ] {
            let (ok, out) = run(&h, &cwd, cmd);
            assert!(!ok, "{cmd}: {out}");
            for p in ["Cargo.lock", "target/l"] {
                assert!(!fs::symlink_metadata(cwd.join(p)).is_ok_and(|m| m.is_symlink()), "{cmd} left a link at {p}");
            }
        }
        assert_eq!(fs::read_to_string(cwd.join("a.txt")).unwrap(), "project");
        assert_eq!(fs::read_to_string(cwd.join(".git/hooks/post-commit")).unwrap(), "mine");
        fs::remove_dir_all(cwd.join("target")).unwrap();
        std::os::unix::fs::symlink(h.join(".ssh"), cwd.join("target")).unwrap();
        assert!(shell_in(&h, "true", &cwd, "/bin").is_err(), "a linked target must not widen the writable area");
        let _ = fs::remove_dir_all(&h);
    }

    #[test]
    fn no_network_no_signals_outside_and_no_inherited_environment() {
        let (h, cwd) = home("net");
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let nc = format!("/usr/bin/nc -z -w 2 127.0.0.1 {port}");
        assert!(Command::new("/bin/sh").args(["-c", &nc]).status().unwrap().success(), "control: reachable outside");
        assert!(!run(&h, &cwd, &nc).0, "localhost is blocked too");
        assert!(!run(&h, &cwd, &format!("kill -0 {}", std::process::id())).0);
        // cargo sets CARGO_MANIFEST_DIR for this test process: it stands in for an API key.
        assert!(std::env::var_os("CARGO_MANIFEST_DIR").is_some());
        assert!(!run(&h, &cwd, "env").1.contains("CARGO_MANIFEST_DIR"));
        let _ = fs::remove_dir_all(&h);
    }

    #[test]
    fn the_private_temp_dir_is_removed() {
        let (h, cwd) = home("tmp");
        let s = shell_in(&h, "true", &cwd, "/bin").unwrap();
        let tmp = s.tmp.clone();
        assert!(tmp.is_dir());
        drop(s);
        assert!(!tmp.exists());
        let _ = fs::remove_dir_all(&h);
    }
}
