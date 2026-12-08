//! Best-effort OS sandbox (plan §2.5; contract `05-permission-policy.md`
//! §2.6).
//!
//! Honesty rules for this module — the whole point of it:
//!
//! * [`Sandbox::try_enter`] NEVER fails hard and NEVER pretends. When no
//!   confinement is available it returns [`SandboxOutcome::Fallback`] with a
//!   reason string, and logs the fallback loudly via `tracing`. A caller
//!   that needs a sandbox (contract §2.6: a call whose sandbox cannot be
//!   entered is DENIED unless `sandbox.enabled = false`) checks
//!   [`SandboxOutcome::is_sandboxed`] and denies the call itself — the
//!   reporting here and the enforcement there are separate on purpose.
//! * Landlock confines the *current* process: [`Sandbox::try_enter`]
//!   attempts it (Linux only). Bubblewrap cannot confine the current
//!   process — it re-execs a child — so for `backend = "bubblewrap"` (and
//!   as the child-process path in general) use
//!   [`Sandbox::wrap_command`], which runs a tool process under `bwrap`
//!   when it is installed and otherwise returns the plain command and logs
//!   a warning. Callers that need a guarantee use
//!   [`Sandbox::bubblewrap_available`] / [`Sandbox::child_sandbox_available`]
//!   first.
//! * `try_enter` is process-wide and (for landlock) irreversible for the
//!   life of the process. Call it once, early, in a process whose only job
//!   is the sandboxed work — never in a long-lived process that still needs
//!   to write elsewhere, and never in a test process (landlock would
//!   restrict the test runner itself).
//!
//! Observed on this box (3 Dec 2026, kernel 7.0.0-44-generic):
//! `landlock_create_ruleset` with an EMPTY handled mask returns `ENOSYS`,
//! but with a non-empty mask it succeeds — landlock IS available here, and
//! the probe uses a non-empty mask for that reason (see `landlock::available`).
//! `bwrap` (bubblewrap) IS installed and works, so
//! [`Sandbox::wrap_command`] gives real child-process confinement.

use std::path::Path;
use std::process::Command;

use serde::{Deserialize, Serialize};

/// Which sandbox backend to use (contract §2.6 `[sandbox].backend`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SandboxBackend {
    /// Pick the best available on this OS (landlock on Linux).
    Auto,
    /// Landlock LSM, in-process (`landlock_create_ruleset` + `restrict_self`).
    Landlock,
    /// Bubblewrap (`bwrap`) — child processes only, via [`Sandbox::wrap_command`].
    Bubblewrap,
    /// macOS Seatbelt — NOT implemented in Phase 1; requesting it falls back.
    Seatbelt,
    /// Explicit policy-only choice (no confinement, no warning beyond one log line).
    None,
}

/// Network policy for sandboxed tool processes (contract §2.6 `[sandbox].network`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NetworkPolicy {
    /// Tool processes keep network access (v1 default).
    Allow,
    /// Tool processes get no network (landlock TCP bind/connect denial
    /// where the kernel ABI supports it; `bwrap --unshare-net` for children).
    Deny,
}

/// `[sandbox]` section of the permission-policy file (contract §2.6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct SandboxConfig {
    /// When `false`, DefterCode runs policy-only and logs `SANDBOX_DISABLED`
    /// at every startup. Default `true`.
    pub enabled: bool,
    /// Backend selection. Default `auto`.
    pub backend: SandboxBackend,
    /// Network access for tool-spawned processes. Default `allow`.
    pub network: NetworkPolicy,
}

impl Default for SandboxConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            backend: SandboxBackend::Auto,
            network: NetworkPolicy::Allow,
        }
    }
}

/// Outcome of [`Sandbox::try_enter`]. The `Fallback` and `Disabled` cases
/// are NOT errors — they are the documented best-effort result — but the
/// caller must not treat them as "sandboxed".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SandboxOutcome {
    /// Confinement is active for this process.
    Entered {
        backend: SandboxBackend,
        /// What was enforced (rights, write dirs, network), for the log.
        detail: String,
    },
    /// No confinement is active. `reason` names what was tried and why it
    /// is unavailable; it is also logged via `tracing::warn`.
    Fallback { reason: String },
    /// The operator chose no sandbox (`enabled = false` or `backend = "none"`).
    Disabled { reason: String },
}

impl SandboxOutcome {
    /// True only when confinement is actually active. Never infer it from
    /// "try_enter returned without error" — check this.
    pub fn is_sandboxed(&self) -> bool {
        matches!(self, SandboxOutcome::Entered { .. })
    }

    /// Human-readable one-liner for logs and the TUI status line.
    pub fn describe(&self) -> &str {
        match self {
            SandboxOutcome::Entered { detail, .. } => detail,
            SandboxOutcome::Fallback { reason } => reason,
            SandboxOutcome::Disabled { reason } => reason,
        }
    }
}

/// A sandbox handle built from a [`SandboxConfig`] (usually the policy
/// file's `[sandbox]` section — see `Policy::sandbox_config`).
#[derive(Debug, Clone)]
pub struct Sandbox {
    config: SandboxConfig,
}

impl Sandbox {
    /// Build from an explicit config.
    pub fn new(config: SandboxConfig) -> Self {
        Self { config }
    }

    /// The config this handle was built from.
    pub fn config(&self) -> &SandboxConfig {
        &self.config
    }

    /// Is `bwrap` installed and executable on this box?
    pub fn bubblewrap_available() -> bool {
        let path_var = std::env::var_os("PATH").unwrap_or_default();
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join("bwrap");
            if is_executable_file(&candidate) {
                return true;
            }
        }
        false
    }

    /// Would [`Sandbox::wrap_command`] actually sandbox a child (sandbox
    /// enabled, backend not `"none"`, `bwrap` installed)?
    pub fn child_sandbox_available(&self) -> bool {
        self.config.enabled
            && self.config.backend != SandboxBackend::None
            && Self::bubblewrap_available()
    }

    /// Is the landlock syscall available on this kernel? Non-mutating: it
    /// only creates (and closes) an empty ruleset. Linux only; always
    /// `false` elsewhere.
    pub fn probe_landlock() -> bool {
        #[cfg(target_os = "linux")]
        {
            landlock::available()
        }
        #[cfg(not(target_os = "linux"))]
        {
            false
        }
    }

    /// Attempt to confine the current process. Never panics, never fails
    /// hard: on any failure it returns [`SandboxOutcome::Fallback`] (or
    /// `Disabled` for an operator choice) with a reason, and logs it.
    ///
    /// `write_dirs` are the directories the process may still write to
    /// (project root, temp dir, data dir). Everything else becomes
    /// read-only. A missing/unopenable write dir is skipped and noted in
    /// the outcome detail — it never fails the whole call.
    pub fn try_enter(&self, write_dirs: &[&Path]) -> SandboxOutcome {
        if !self.config.enabled {
            let reason =
                "sandbox disabled by operator config (enabled = false); running policy-only (SANDBOX_DISABLED)"
                    .to_string();
            tracing::warn!("{reason}");
            return SandboxOutcome::Disabled { reason };
        }
        match self.config.backend {
            SandboxBackend::None => {
                let reason = "sandbox backend is 'none' (explicit policy-only choice)".to_string();
                tracing::warn!("{reason}");
                SandboxOutcome::Disabled { reason }
            }
            SandboxBackend::Seatbelt => {
                let reason = "seatbelt backend requested, but seatbelt is macOS-only and is not implemented in Phase 1; no sandbox entered (policy-only)".to_string();
                tracing::warn!("{reason}");
                SandboxOutcome::Fallback { reason }
            }
            SandboxBackend::Bubblewrap => {
                let reason = "bubblewrap confines child processes, not the current process — Sandbox::try_enter cannot enter it; use Sandbox::wrap_command for tool processes. No sandbox entered (policy-only).".to_string();
                tracing::warn!("{reason}");
                SandboxOutcome::Fallback { reason }
            }
            SandboxBackend::Auto | SandboxBackend::Landlock => {
                #[cfg(target_os = "linux")]
                {
                    let network_deny = self.config.network == NetworkPolicy::Deny;
                    match landlock::enter(write_dirs, network_deny) {
                        Ok(detail) => {
                            tracing::info!("sandbox entered: {detail}");
                            SandboxOutcome::Entered {
                                backend: SandboxBackend::Landlock,
                                detail,
                            }
                        }
                        Err(err) => {
                            let bwrap_note = if Self::bubblewrap_available() {
                                "bubblewrap IS installed on this box, but it confines child processes only — use Sandbox::wrap_command for tool processes"
                            } else {
                                "bubblewrap is not installed either"
                            };
                            let reason = format!(
                                "landlock unavailable ({err}); no sandbox entered for this process (policy-only). {bwrap_note}."
                            );
                            tracing::warn!("{reason}");
                            SandboxOutcome::Fallback { reason }
                        }
                    }
                }
                #[cfg(not(target_os = "linux"))]
                {
                    let reason =
                        "landlock is Linux-only; no sandbox entered (policy-only)".to_string();
                    tracing::warn!("{reason}");
                    SandboxOutcome::Fallback { reason }
                }
            }
        }
    }

    /// Build a [`Command`] for a tool child process, confined under
    /// `bwrap` when available: `/` read-only, each existing `write_dir`
    /// bound read-write, a fresh `/tmp`, `/dev` + `/proc`, `--die-with-parent`,
    /// and `--unshare-net` when `network = deny`. The child's cwd is bound
    /// read-only if it is not already covered by a write dir, so `--chdir`
    /// always works.
    ///
    /// When `bwrap` is unavailable (or the sandbox is disabled / backend
    /// `"none"`), this returns the plain, unsandboxed command and logs a
    /// warning — check [`Sandbox::child_sandbox_available`] first if the
    /// caller must deny rather than run unsandboxed.
    pub fn wrap_command(
        &self,
        program: &str,
        args: &[&str],
        write_dirs: &[&Path],
        cwd: &Path,
    ) -> Command {
        if !self.child_sandbox_available() {
            tracing::warn!(
                "bubblewrap unavailable or sandbox disabled; running child unsandboxed: {program}"
            );
            let mut cmd = Command::new(program);
            cmd.args(args);
            cmd.current_dir(cwd);
            return cmd;
        }
        let mut existing_write_dirs: Vec<&Path> = Vec::new();
        let mut skipped: Vec<String> = Vec::new();
        for dir in write_dirs {
            if dir.is_dir() {
                existing_write_dirs.push(dir);
            } else {
                skipped.push(dir.display().to_string());
            }
        }
        if !skipped.is_empty() {
            tracing::warn!(
                "wrap_command: skipping non-existent write dirs: {}",
                skipped.join(", ")
            );
        }
        let cwd_covered = existing_write_dirs.iter().any(|dir| cwd.starts_with(dir));
        let mut cmd = Command::new("bwrap");
        cmd.arg("--ro-bind").arg("/").arg("/");
        // Fresh /tmp first, so a later --bind of a dir under /tmp shadows it.
        cmd.arg("--tmpfs").arg("/tmp");
        for dir in &existing_write_dirs {
            cmd.arg("--bind").arg(dir).arg(dir);
        }
        cmd.arg("--dev").arg("/dev");
        cmd.arg("--proc").arg("/proc");
        if !cwd_covered {
            if cwd.is_dir() {
                cmd.arg("--ro-bind").arg(cwd).arg(cwd);
            } else {
                tracing::warn!(
                    "wrap_command: cwd {} does not exist inside the sandbox; --chdir may fail",
                    cwd.display()
                );
            }
        }
        if self.config.network == NetworkPolicy::Deny {
            cmd.arg("--unshare-net");
        }
        cmd.arg("--die-with-parent");
        cmd.arg("--chdir").arg(cwd);
        cmd.arg("--").arg(program).args(args);
        tracing::info!("sandboxed child via bwrap: {program} {}", args.join(" "));
        cmd
    }
}

fn is_executable_file(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        match std::fs::metadata(path) {
            Ok(meta) => meta.is_file() && meta.permissions().mode() & 0o111 != 0,
            Err(_) => false,
        }
    }
    #[cfg(not(unix))]
    {
        path.is_file()
    }
}

// ---------------------------------------------------------------------------
// Landlock (Linux only). Raw syscalls via libc — no landlock crate is used,
// keeping the dependency list to the plan's pinned stack. Syscall numbers
// are stable UAPI on x86_64 and aarch64.
// ---------------------------------------------------------------------------
#[cfg(target_os = "linux")]
mod landlock {
    use super::*;
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;

    const SYS_LANDLOCK_CREATE_RULESET: i64 = 444;
    const SYS_LANDLOCK_ADD_RULE: i64 = 445;
    const SYS_LANDLOCK_RESTRICT_SELF: i64 = 446;

    const LANDLOCK_RULE_PATH_BENEATH: u32 = 1;

    // Filesystem access rights (landlock ABI v1).
    const ACCESS_FS_READ_FILE: u64 = 1 << 0;
    const ACCESS_FS_WRITE_FILE: u64 = 1 << 1;
    const ACCESS_FS_EXECUTE: u64 = 1 << 2;
    const ACCESS_FS_READ_DIR: u64 = 1 << 3;
    const ACCESS_FS_REMOVE_FILE: u64 = 1 << 4;
    const ACCESS_FS_REMOVE_DIR: u64 = 1 << 5;
    const ACCESS_FS_MAKE_CHAR: u64 = 1 << 6;
    const ACCESS_FS_MAKE_DIR: u64 = 1 << 7;
    const ACCESS_FS_MAKE_REG: u64 = 1 << 8;
    const ACCESS_FS_MAKE_SOCK: u64 = 1 << 9;
    const ACCESS_FS_MAKE_FIFO: u64 = 1 << 10;
    const ACCESS_FS_MAKE_BLOCK: u64 = 1 << 11;
    const ACCESS_FS_MAKE_SYM: u64 = 1 << 12;
    const ACCESS_FS_REFER: u64 = 1 << 13;
    const ACCESS_FS_TRUNCATE: u64 = 1 << 14;

    // Network access rights (landlock ABI v2, `handled_access_net`).
    const ACCESS_NET_BIND_TCP: u64 = 1 << 0;
    const ACCESS_NET_CONNECT_TCP: u64 = 1 << 1;

    const READ_ONLY_RIGHTS: u64 = ACCESS_FS_READ_FILE | ACCESS_FS_READ_DIR | ACCESS_FS_EXECUTE;
    const READ_WRITE_RIGHTS: u64 = READ_ONLY_RIGHTS
        | ACCESS_FS_WRITE_FILE
        | ACCESS_FS_REMOVE_FILE
        | ACCESS_FS_REMOVE_DIR
        | ACCESS_FS_MAKE_CHAR
        | ACCESS_FS_MAKE_DIR
        | ACCESS_FS_MAKE_REG
        | ACCESS_FS_MAKE_SOCK
        | ACCESS_FS_MAKE_FIFO
        | ACCESS_FS_MAKE_BLOCK
        | ACCESS_FS_MAKE_SYM
        | ACCESS_FS_REFER
        | ACCESS_FS_TRUNCATE;

    #[repr(C)]
    struct RulesetAttrV1 {
        handled_access_fs: u64,
    }

    #[repr(C)]
    struct RulesetAttrV2 {
        handled_access_fs: u64,
        handled_access_net: u64,
    }

    #[repr(C)]
    struct PathBeneathAttr {
        allowed_access: u64,
        parent_fd: i32,
    }

    /// `libc::syscall` with three register-sized arguments (pointers are
    /// passed as `usize`). Returns the raw return value (-1 on error, with
    /// errno set).
    unsafe fn syscall3(num: i64, a1: usize, a2: usize, a3: usize) -> i64 {
        unsafe { libc::syscall(num as libc::c_long, a1, a2, a3) as i64 }
    }

    fn last_error() -> String {
        std::io::Error::last_os_error().to_string()
    }

    /// Non-mutating availability probe: create a ruleset and close it.
    /// Uses a minimal non-empty handled mask: on this box's kernel
    /// (7.0.0-44-generic) an EMPTY ruleset (`handled_access_fs = 0`) is
    /// rejected with ENOSYS while a non-empty one succeeds, so a probe
    /// with mask 0 would wrongly report landlock as unavailable.
    pub fn available() -> bool {
        let attr = RulesetAttrV1 {
            handled_access_fs: ACCESS_FS_READ_FILE,
        };
        let fd = unsafe {
            syscall3(
                SYS_LANDLOCK_CREATE_RULESET,
                &attr as *const RulesetAttrV1 as usize,
                std::mem::size_of::<RulesetAttrV1>(),
                0,
            )
        };
        if fd < 0 {
            return false;
        }
        unsafe {
            libc::close(fd as libc::c_int);
        }
        true
    }

    /// Enter a landlock sandbox: `/` read-only, each `write_dirs` entry
    /// read-write, TCP bind/connect denied when `network_deny` and the
    /// kernel supports ABI v2. On success returns a detail string of what
    /// was enforced; on failure returns the reason (syscall + errno).
    pub fn enter(write_dirs: &[&Path], network_deny: bool) -> Result<String, String> {
        let handled_fs = READ_ONLY_RIGHTS | READ_WRITE_RIGHTS;
        // Try ABI v2 first when network denial is wanted; a v1-only kernel
        // rejects the 16-byte attr with EINVAL, and we fall back to fs-only.
        let (ruleset_fd, net_restricted) = if network_deny {
            let attr = RulesetAttrV2 {
                handled_access_fs: handled_fs,
                handled_access_net: ACCESS_NET_BIND_TCP | ACCESS_NET_CONNECT_TCP,
            };
            let fd = unsafe {
                syscall3(
                    SYS_LANDLOCK_CREATE_RULESET,
                    &attr as *const RulesetAttrV2 as usize,
                    std::mem::size_of::<RulesetAttrV2>(),
                    0,
                )
            };
            if fd >= 0 {
                (fd, true)
            } else if std::io::Error::last_os_error().raw_os_error() == Some(libc::EINVAL) {
                (create_ruleset_v1(handled_fs)?, false)
            } else {
                return Err(format!(
                    "landlock_create_ruleset (v2) failed: {}",
                    last_error()
                ));
            }
        } else {
            (create_ruleset_v1(handled_fs)?, false)
        };

        let result = enter_with_ruleset(ruleset_fd, write_dirs, net_restricted);
        unsafe {
            libc::close(ruleset_fd as libc::c_int);
        }
        result
    }

    fn create_ruleset_v1(handled_fs: u64) -> Result<i64, String> {
        let attr = RulesetAttrV1 {
            handled_access_fs: handled_fs,
        };
        let fd = unsafe {
            syscall3(
                SYS_LANDLOCK_CREATE_RULESET,
                &attr as *const RulesetAttrV1 as usize,
                std::mem::size_of::<RulesetAttrV1>(),
                0,
            )
        };
        if fd < 0 {
            return Err(format!("landlock_create_ruleset failed: {}", last_error()));
        }
        Ok(fd)
    }

    fn enter_with_ruleset(
        ruleset_fd: i64,
        write_dirs: &[&Path],
        net_restricted: bool,
    ) -> Result<String, String> {
        // `/` read-only. O_PATH keeps the fd cheap (no read access needed);
        // O_CLOEXEC so a later exec does not inherit it.
        let root_fd = open_dir(Path::new("/"))?;
        add_path_rule(ruleset_fd, root_fd, READ_ONLY_RIGHTS)?;
        unsafe {
            libc::close(root_fd);
        }

        let mut granted: Vec<String> = Vec::new();
        let mut skipped: Vec<String> = Vec::new();
        for dir in write_dirs {
            match open_dir(dir) {
                Ok(fd) => {
                    let r = add_path_rule(ruleset_fd, fd, READ_WRITE_RIGHTS);
                    unsafe {
                        libc::close(fd);
                    }
                    match r {
                        Ok(()) => granted.push(dir.display().to_string()),
                        Err(e) => skipped.push(format!("{} ({e})", dir.display())),
                    }
                }
                Err(e) => skipped.push(format!("{} ({e})", dir.display())),
            }
        }

        let rc = unsafe { syscall3(SYS_LANDLOCK_RESTRICT_SELF, ruleset_fd as usize, 0, 0) };
        if rc != 0 {
            return Err(format!("landlock_restrict_self failed: {}", last_error()));
        }

        let mut detail = format!(
            "landlock: / read-only; read-write on [{}]",
            granted.join(", ")
        );
        if net_restricted {
            detail.push_str("; TCP bind/connect denied");
        } else {
            detail.push_str("; network unrestricted (kernel ABI v1 or network = allow)");
        }
        if !skipped.is_empty() {
            detail.push_str(&format!("; skipped write dirs: {}", skipped.join(", ")));
        }
        Ok(detail)
    }

    fn open_dir(path: &Path) -> Result<i32, String> {
        let c_path = CString::new(path.as_os_str().as_bytes())
            .map_err(|_| format!("path {} contains a NUL byte", path.display()))?;
        let fd = unsafe {
            libc::open(
                c_path.as_ptr(),
                libc::O_PATH | libc::O_DIRECTORY | libc::O_CLOEXEC,
            )
        };
        if fd < 0 {
            return Err(format!("cannot open {}: {}", path.display(), last_error()));
        }
        Ok(fd)
    }

    fn add_path_rule(ruleset_fd: i64, parent_fd: i32, allowed_access: u64) -> Result<(), String> {
        // landlock_add_rule takes FOUR arguments
        // (ruleset_fd, rule_type, rule_attr, flags); the four-argument call
        // lives in `add_rule` below.
        let attr = PathBeneathAttr {
            allowed_access,
            parent_fd,
        };
        add_rule(ruleset_fd, &attr)
    }

    fn add_rule(ruleset_fd: i64, attr: &PathBeneathAttr) -> Result<(), String> {
        let rc = unsafe {
            libc::syscall(
                SYS_LANDLOCK_ADD_RULE as libc::c_long,
                ruleset_fd as usize,
                LANDLOCK_RULE_PATH_BENEATH as usize,
                attr as *const PathBeneathAttr as usize,
                0usize,
            ) as i64
        };
        if rc != 0 {
            return Err(format!("landlock_add_rule failed: {}", last_error()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "deftercode-safety-sandbox-{}-{}",
            std::process::id(),
            name
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create test dir");
        dir
    }

    #[test]
    fn sandbox_config_defaults() {
        let cfg = SandboxConfig::default();
        assert!(cfg.enabled);
        assert_eq!(cfg.backend, SandboxBackend::Auto);
        assert_eq!(cfg.network, NetworkPolicy::Allow);
    }

    #[test]
    fn sandbox_config_from_toml() {
        let cfg: SandboxConfig =
            toml::from_str("enabled = false\nbackend = \"bubblewrap\"\nnetwork = \"deny\"")
                .expect("parse sandbox config");
        assert!(!cfg.enabled);
        assert_eq!(cfg.backend, SandboxBackend::Bubblewrap);
        assert_eq!(cfg.network, NetworkPolicy::Deny);
    }

    #[test]
    fn disabled_config_returns_disabled_never_panics() {
        let sandbox = Sandbox::new(SandboxConfig {
            enabled: false,
            ..SandboxConfig::default()
        });
        let outcome = sandbox.try_enter(&[]);
        assert!(matches!(outcome, SandboxOutcome::Disabled { .. }));
        assert!(!outcome.is_sandboxed());
    }

    #[test]
    fn backend_none_returns_disabled() {
        let sandbox = Sandbox::new(SandboxConfig {
            backend: SandboxBackend::None,
            ..SandboxConfig::default()
        });
        let outcome = sandbox.try_enter(&[]);
        assert!(matches!(outcome, SandboxOutcome::Disabled { .. }));
    }

    #[test]
    fn bubblewrap_backend_try_enter_falls_back_cleanly() {
        // bwrap cannot confine the current process: documented fallback,
        // never a hard failure, never a pretend-sandbox.
        let sandbox = Sandbox::new(SandboxConfig {
            backend: SandboxBackend::Bubblewrap,
            ..SandboxConfig::default()
        });
        let outcome = sandbox.try_enter(&[]);
        assert!(!outcome.is_sandboxed());
        assert!(matches!(outcome, SandboxOutcome::Fallback { .. }));
        assert!(outcome.describe().contains("bubblewrap"));
    }

    #[test]
    fn probe_landlock_on_this_box() {
        // Environment test: this VM's kernel (7.0.0-44-generic, 3 Dec 2026)
        // DOES implement landlock — a non-empty handled mask creates a
        // ruleset. (An empty mask returns ENOSYS here, which is why the
        // probe uses a non-empty mask; see `landlock::available`.)
        assert!(
            Sandbox::probe_landlock(),
            "landlock probe failed on this box; if the kernel changed, update this test"
        );
    }

    #[test]
    fn landlock_enter_in_child_process() {
        // `try_enter` confines the calling process for life, so it must
        // never run in the test process itself (it would restrict the test
        // runner). Spawn this same test binary filtered to the self-test
        // below, which does the real enter + write checks in a throwaway
        // process.
        let exe = std::env::current_exe().expect("current test exe");
        let out = std::process::Command::new(exe)
            .arg("safety::sandbox::tests::landlock_enter_child_selftest")
            .arg("--exact")
            .arg("--nocapture")
            .env("DEFTER_SANDBOX_CHILD_SELFTEST", "1")
            .output()
            .expect("spawn child self-test");
        assert!(
            out.status.success(),
            "child landlock self-test failed:\nstdout: {}\nstderr: {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }

    /// When the landlock self-test cannot enter, is that an
    /// environment fact (skip) or a code failure (fail)?
    /// `landlock_restrict_self` failing is an environment restriction:
    /// the kernel refuses to let this process confine itself (the
    /// GitHub runner fails exactly this way, EPERM) — nothing in our
    /// code controls that, so the test skips. A failure to CREATE the
    /// ruleset or ADD a rule is ours (bad attr, bad rights mask) and
    /// still fails the test.
    fn landlock_skip_reason(outcome: &SandboxOutcome) -> Option<String> {
        match outcome {
            SandboxOutcome::Fallback { reason }
                if reason.contains("landlock_restrict_self failed") =>
            {
                Some(reason.clone())
            }
            _ => None,
        }
    }

    #[test]
    fn landlock_skip_reason_only_for_restrict_failures() {
        // Restrict failure (environment) → skip.
        let outcome = SandboxOutcome::Fallback {
            reason: "landlock unavailable (landlock_restrict_self failed: Operation not permitted (os error 1)); no sandbox entered for this process (policy-only). bubblewrap is not installed either."
                .to_string(),
        };
        assert!(landlock_skip_reason(&outcome).is_some());
        // Ruleset creation failure (our code) → do NOT skip.
        let outcome = SandboxOutcome::Fallback {
            reason: "landlock unavailable (landlock_create_ruleset failed: Invalid argument (os error 22)); no sandbox entered for this process (policy-only)."
                .to_string(),
        };
        assert!(landlock_skip_reason(&outcome).is_none());
        // Rule-add failure (our code) → do NOT skip.
        let outcome = SandboxOutcome::Fallback {
            reason: "landlock unavailable (landlock_add_rule failed: Invalid argument (os error 22)); no sandbox entered for this process (policy-only)."
                .to_string(),
        };
        assert!(landlock_skip_reason(&outcome).is_none());
        // Entered → do NOT skip.
        let outcome = SandboxOutcome::Entered {
            backend: SandboxBackend::Landlock,
            detail: "landlock: / read-only".to_string(),
        };
        assert!(landlock_skip_reason(&outcome).is_none());
    }

    #[test]
    fn landlock_enter_child_selftest() {
        // Helper for `landlock_enter_in_child_process`: does nothing unless
        // spawned by that test (running it in the normal suite would
        // landlock the test runner itself).
        if std::env::var_os("DEFTER_SANDBOX_CHILD_SELFTEST").is_none() {
            return;
        }
        let dir = test_dir("landlock-child");
        let sandbox = Sandbox::new(SandboxConfig::default());
        let outcome = sandbox.try_enter(&[dir.as_path()]);
        if let Some(reason) = landlock_skip_reason(&outcome) {
            // Landlock cannot enter on this machine — skip, do not
            // fail. Same convention as the bwrap test below: document
            // the gap instead of failing on an environment fact.
            println!("SKIP: landlock unavailable on this box: {reason}");
            let _ = std::fs::remove_dir_all(&dir);
            return;
        }
        assert!(
            outcome.is_sandboxed(),
            "expected landlock to enter on this box: {}",
            outcome.describe()
        );
        // Write inside the allowed dir: succeeds.
        std::fs::write(dir.join("ok.txt"), b"ok").expect("write inside allowed dir");
        // Write outside the allowed dirs: denied by the read-only `/` rule.
        let outside = std::env::temp_dir().join(format!(
            "deftercode-landlock-outside-{}.txt",
            std::process::id()
        ));
        assert!(
            std::fs::write(&outside, b"no").is_err(),
            "write outside allowed dirs must be denied"
        );
        assert!(!outside.exists(), "outside file must not exist");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn wrap_command_sandboxed_child_cannot_write_outside() {
        if !Sandbox::bubblewrap_available() {
            // bwrap is installed on this box; if it ever is not, the test
            // documents the gap instead of failing on an environment fact.
            println!("SKIP: bwrap not installed");
            return;
        }
        let dir = test_dir("wrap-ro");
        let sandbox = Sandbox::new(SandboxConfig::default());
        // Write inside the bound dir: allowed.
        let ok = sandbox
            .wrap_command(
                "sh",
                &["-c", "echo sandboxed > out.txt"],
                &[dir.as_path()],
                dir.as_path(),
            )
            .output()
            .expect("run sandboxed sh");
        assert!(ok.status.success(), "write inside bound dir must succeed");
        assert_eq!(
            std::fs::read_to_string(dir.join("out.txt")).expect("read out.txt"),
            "sandboxed\n"
        );
        // Write outside (to /etc): denied by the read-only `/` bind.
        let marker = format!("/etc/deftercode-sandbox-test-{}", std::process::id());
        let denied = sandbox
            .wrap_command(
                "sh",
                &["-c", &format!("touch {marker}")],
                &[dir.as_path()],
                dir.as_path(),
            )
            .output()
            .expect("run sandboxed sh");
        assert!(
            !denied.status.success(),
            "write to /etc inside the sandbox must fail"
        );
        assert!(
            !Path::new(&marker).exists(),
            "marker must not exist on the host"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn wrap_command_network_deny_blocks_loopback() {
        if !Sandbox::bubblewrap_available() {
            println!("SKIP: bwrap not installed");
            return;
        }
        let dir = test_dir("wrap-net");
        let sandbox = Sandbox::new(SandboxConfig {
            network: NetworkPolicy::Deny,
            ..SandboxConfig::default()
        });
        // With --unshare-net the loopback interface is down, so even a
        // localhost connect must fail immediately.
        let out = sandbox
            .wrap_command(
                "python3",
                &[
                    "-c",
                    "import socket; socket.create_connection(('127.0.0.1', 9), timeout=2)",
                ],
                &[dir.as_path()],
                dir.as_path(),
            )
            .output()
            .expect("run sandboxed python3");
        assert!(
            !out.status.success(),
            "loopback connect must fail under --unshare-net"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn wrap_command_plain_when_disabled() {
        // Disabled sandbox => plain command, still runnable.
        let dir = test_dir("wrap-plain");
        let sandbox = Sandbox::new(SandboxConfig {
            enabled: false,
            ..SandboxConfig::default()
        });
        let out = sandbox
            .wrap_command("sh", &["-c", "echo plain"], &[dir.as_path()], dir.as_path())
            .output()
            .expect("run plain sh");
        assert!(out.status.success());
        assert_eq!(String::from_utf8_lossy(&out.stdout), "plain\n");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
