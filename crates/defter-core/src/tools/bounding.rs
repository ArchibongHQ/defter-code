//! Output bounding (plan §2.5): every tool result is bounded.
//!
//! * In-memory text is returned as a head+tail split with an omission
//!   marker when it exceeds the cap — never silently truncated.
//! * Shell output is additionally spooled to a backing file (up to a spool
//!   cap); the spool path is reported when output was truncated, so the
//!   full output is recoverable instead of lost.

use std::collections::VecDeque;
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// Default per-result output cap (~200 KB, plan §2.5).
pub const DEFAULT_MAX_OUTPUT_BYTES: usize = 200_000;
/// Default spool cap for shell output backing files (5 MB).
pub const DEFAULT_MAX_SPOOL_BYTES: u64 = 5_000_000;

/// Result of bounding a piece of text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundedText {
    /// The bounded text (head + omission marker + tail when truncated).
    pub text: String,
    /// True iff bytes were omitted.
    pub truncated: bool,
    /// Number of bytes omitted (0 when not truncated).
    pub truncated_bytes: u64,
}

/// Bound `text` to at most `max_bytes` bytes, keeping the head and the tail
/// and inserting an omission marker between them. Splits only on UTF-8
/// character boundaries, so the result is always valid UTF-8.
pub fn cap_text(text: &str, max_bytes: usize) -> BoundedText {
    if text.len() <= max_bytes {
        return BoundedText {
            text: text.to_string(),
            truncated: false,
            truncated_bytes: 0,
        };
    }
    let head_bytes = max_bytes / 2;
    let tail_bytes = max_bytes - head_bytes;
    // Floor/ceil to char boundaries.
    let mut head_end = head_bytes.min(text.len());
    while head_end > 0 && !text.is_char_boundary(head_end) {
        head_end -= 1;
    }
    let mut tail_start = text.len().saturating_sub(tail_bytes);
    while tail_start < text.len() && !text.is_char_boundary(tail_start) {
        tail_start += 1;
    }
    let omitted = (tail_start - head_end) as u64;
    let marker = format!("\n[... omitted {omitted} bytes ...]\n");
    BoundedText {
        text: format!("{}{}{}", &text[..head_end], marker, &text[tail_start..]),
        truncated: true,
        truncated_bytes: omitted,
    }
}

/// Streaming collector for shell stdout/stderr.
///
/// Keeps the head and tail of the stream in memory (bounded), counts every
/// byte, and spools the raw stream to a backing file up to `spool_cap`
/// bytes. After the cap the stream is still drained (so the child never
/// blocks on a full pipe) but no longer written to disk.
pub struct BoundedCollector {
    head: Vec<u8>,
    tail: VecDeque<u8>,
    head_cap: usize,
    tail_cap: usize,
    total: u64,
    spool: Option<std::fs::File>,
    spool_path: PathBuf,
    spool_bytes: u64,
    spool_cap: u64,
    /// False once spool creation or any spool write has failed (B25 /
    /// G-12: a failed retention must fail closed, never advertise a
    /// dead spool path). True while retention is healthy.
    spool_ok: bool,
}

/// Outcome of [`BoundedCollector::finish`].
#[derive(Debug)]
pub struct CollectedOutput {
    /// Bounded text (head + omission marker + tail when truncated).
    pub text: String,
    /// True iff bytes were omitted from `text`.
    pub truncated: bool,
    /// Number of bytes omitted from `text`.
    pub truncated_bytes: u64,
    /// Total bytes the child produced on this stream.
    pub total_bytes: u64,
    /// Backing spool file, kept only when output was truncated; `None`
    /// otherwise (the spool file is deleted in that case).
    pub spool_path: Option<PathBuf>,
    /// True iff output was truncated AND the spool retention failed
    /// (creation or a write failed), so the omitted bytes are NOT
    /// recoverable. B25 / G-12: callers must fail the tool call when
    /// this is set, never advertise a spool path.
    pub spool_failed: bool,
}

impl BoundedCollector {
    /// Create a collector. `max_bytes` is the in-memory cap (split evenly
    /// between head and tail); `spool_cap` bounds the backing file.
    /// The spool file is created in the system temp dir.
    pub fn new(max_bytes: usize, spool_cap: u64) -> Self {
        Self::new_in_dir(max_bytes, spool_cap, &std::env::temp_dir())
    }

    /// Create a collector with the spool file in `dir` (same behaviour
    /// as [`BoundedCollector::new`] otherwise). Tests use this to point
    /// the spool at a directory that cannot hold a file.
    pub fn new_in_dir(max_bytes: usize, spool_cap: u64, dir: &std::path::Path) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let spool_path = dir.join(format!("defter-spool-{}-{nanos}.bin", std::process::id()));
        let spool = std::fs::File::create(&spool_path).ok();
        let spool_ok = spool.is_some();
        Self {
            head: Vec::new(),
            tail: VecDeque::new(),
            head_cap: max_bytes / 2,
            tail_cap: max_bytes - max_bytes / 2,
            total: 0,
            spool,
            spool_path,
            spool_bytes: 0,
            spool_cap,
            spool_ok,
        }
    }

    /// Feed one chunk from the stream.
    pub fn push(&mut self, chunk: &[u8]) {
        if chunk.is_empty() {
            return;
        }
        self.total += chunk.len() as u64;
        if let Some(spool) = self.spool.as_mut()
            && self.spool_bytes < self.spool_cap
        {
            let writable = (self.spool_cap - self.spool_bytes).min(chunk.len() as u64) as usize;
            if spool.write_all(&chunk[..writable]).is_ok() {
                self.spool_bytes += writable as u64;
            } else {
                // B25 / G-12: a failed write means the spool is
                // incomplete — retention has failed, record it.
                self.spool_ok = false;
            }
        }
        let mut rest = chunk;
        if self.head.len() < self.head_cap {
            let room = self.head_cap - self.head.len();
            let take = room.min(rest.len());
            self.head.extend_from_slice(&rest[..take]);
            rest = &rest[take..];
        }
        for &b in rest {
            if self.tail.len() == self.tail_cap {
                self.tail.pop_front();
            }
            self.tail.push_back(b);
        }
    }

    /// Finish collection and return the bounded text.
    pub fn finish(mut self) -> CollectedOutput {
        drop(self.spool.take());
        let represented = (self.head.len() + self.tail.len()) as u64;
        let truncated = self.total > represented;
        let truncated_bytes = self.total.saturating_sub(represented);
        let text = if !truncated {
            String::from_utf8_lossy(&self.head).into_owned()
        } else {
            let head = String::from_utf8_lossy(&self.head).into_owned();
            let tail_bytes: Vec<u8> = self.tail.iter().copied().collect();
            let tail = String::from_utf8_lossy(&tail_bytes).into_owned();
            format!("{head}\n[... omitted {truncated_bytes} bytes ...]\n{tail}")
        };
        // B25 / G-12: advertise the spool path ONLY when truncated AND
        // retention succeeded. When truncated and retention failed, the
        // omitted bytes are unrecoverable — report the failure and no
        // path (and remove any partial spool file, so no dead partial
        // file lingers). When not truncated nothing was lost, so a
        // failed spool creation is not a failure.
        let (spool_path, spool_failed) = if truncated && self.spool_ok {
            (Some(self.spool_path.clone()), false)
        } else {
            let _ = std::fs::remove_file(&self.spool_path);
            (None, truncated && !self.spool_ok)
        };
        CollectedOutput {
            text,
            truncated,
            truncated_bytes,
            total_bytes: self.total,
            spool_path,
            spool_failed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cap_text_short_is_unchanged() {
        let out = cap_text("hello", 200_000);
        assert_eq!(out.text, "hello");
        assert!(!out.truncated);
        assert_eq!(out.truncated_bytes, 0);
    }

    #[test]
    fn cap_text_long_keeps_head_and_tail_with_marker() {
        let text = "a".repeat(100) + &"b".repeat(100) + &"c".repeat(100);
        let out = cap_text(&text, 100);
        assert!(out.truncated);
        assert!(out.text.starts_with(&"a".repeat(50)));
        assert!(out.text.ends_with(&"c".repeat(50)));
        assert!(out.text.contains("omitted"));
        assert_eq!(out.truncated_bytes, 200);
    }

    #[test]
    fn cap_text_never_splits_utf8() {
        let text = "é".repeat(100); // 2 bytes each
        let out = cap_text(&text, 101);
        assert!(out.truncated);
        assert!(out.text.is_ascii() || std::str::from_utf8(out.text.as_bytes()).is_ok());
    }

    #[test]
    fn collector_keeps_head_tail_and_spool() {
        let mut c = BoundedCollector::new(10, 1_000_000);
        c.push(b"0123456789ABCDEF");
        let out = c.finish();
        assert!(out.truncated);
        assert_eq!(out.total_bytes, 16);
        assert!(out.text.starts_with("01234"));
        assert!(out.text.ends_with("BCDEF"));
        assert!(out.spool_path.is_some());
        // Clean up the kept spool file.
        if let Some(p) = out.spool_path {
            let _ = std::fs::remove_file(p);
        }
    }

    #[test]
    fn collector_small_output_drops_spool() {
        let mut c = BoundedCollector::new(200_000, 1_000_000);
        c.push(b"tiny");
        let out = c.finish();
        assert!(!out.truncated);
        assert_eq!(out.text, "tiny");
        assert!(out.spool_path.is_none());
    }

    #[test]
    fn collector_healthy_truncation_reports_no_spool_failure() {
        let mut c = BoundedCollector::new(10, 1_000_000);
        c.push(b"0123456789ABCDEF");
        let out = c.finish();
        assert!(out.truncated);
        assert!(!out.spool_failed);
        assert!(out.spool_path.is_some());
        if let Some(p) = out.spool_path {
            let _ = std::fs::remove_file(p);
        }
    }

    #[test]
    fn collector_failed_spool_reports_failure_and_no_path() {
        // B25 / G-12: a regular file used as the spool dir makes
        // File::create fail with ENOTDIR (works even as root, where
        // permission bits cannot force a failure). A failed retention
        // must report spool_failed and advertise no spool path —
        // never a lossy success pointing at a dead path.
        let dir = std::env::temp_dir().join(format!(
            "defter-spool-test-{}-{}.notadir",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::write(&dir, b"not a directory").expect("test fixture file");
        let mut c = BoundedCollector::new_in_dir(10, 1_000_000, &dir);
        c.push(b"0123456789ABCDEF");
        let out = c.finish();
        assert!(out.truncated, "output must still be truncated");
        assert!(out.spool_failed, "failed retention must be reported");
        assert!(
            out.spool_path.is_none(),
            "no dead spool path may be advertised"
        );
        // The bounded head/tail text stays valid — only retention failed.
        assert!(out.text.starts_with("01234"));
        assert!(out.text.ends_with("BCDEF"));
        let _ = std::fs::remove_file(&dir);
    }

    #[test]
    fn collector_untruncated_output_ignores_failed_spool() {
        // Nothing was omitted, so nothing is lost even if the spool
        // could not be created — not a retention failure.
        let dir = std::env::temp_dir().join(format!(
            "defter-spool-test-{}-{}.notadir",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::write(&dir, b"not a directory").expect("test fixture file");
        let mut c = BoundedCollector::new_in_dir(200_000, 1_000_000, &dir);
        c.push(b"tiny");
        let out = c.finish();
        assert!(!out.truncated);
        assert!(!out.spool_failed);
        assert!(out.spool_path.is_none());
        let _ = std::fs::remove_file(&dir);
    }
}
