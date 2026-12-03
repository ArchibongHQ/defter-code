//! JSON-RPC 2.0 envelope helpers for the Jarvis-driver protocol
//! (frozen v1.0, `docs/contracts/01-driver-protocol.md`).
//!
//! Pure functions over `serde_json::Value`: response construction,
//! protocol-version parsing and the ±1-minor tolerance rule. No I/O,
//! no state — the stateful session lives in [`super::server`].

use serde_json::{Value, json};

/// Frozen protocol version.
pub const PROTOCOL_VERSION: &str = "1.0";
/// Protocol major version.
pub const PROTOCOL_MAJOR: u32 = 1;
/// Protocol minor version.
pub const PROTOCOL_MINOR: u32 = 0;

/// Maximum size of one NDJSON message on stdin (contract §2).
pub const MAX_MESSAGE_BYTES: usize = 1_048_576;

/// JSON-RPC standard error codes (contract §7).
pub const ERR_PARSE: i32 = -32700;
/// Invalid Request.
pub const ERR_INVALID_REQUEST: i32 = -32600;
/// Method not found.
pub const ERR_METHOD_NOT_FOUND: i32 = -32601;
/// Invalid params.
pub const ERR_INVALID_PARAMS: i32 = -32602;
/// Internal error.
pub const ERR_INTERNAL: i32 = -32603;

/// DefterCode-specific error codes (contract §7).
pub const ERR_TOOL_FAILED: i32 = -32000;
/// `PROTOCOL_VERSION_UNSUPPORTED`.
pub const ERR_VERSION_UNSUPPORTED: i32 = -32001;
/// `NOT_INITIALIZED`.
pub const ERR_NOT_INITIALIZED: i32 = -32002;
/// `CWD_NOT_ALLOWED`.
pub const ERR_CWD_NOT_ALLOWED: i32 = -32003;
/// `TOOL_TIMEOUT`.
pub const ERR_TOOL_TIMEOUT: i32 = -32004;
/// `TOOL_EXECUTOR_ERROR`.
pub const ERR_TOOL_EXECUTOR: i32 = -32005;
/// `BUDGET_EXCEEDED`.
pub const ERR_BUDGET_EXCEEDED: i32 = -32006;
/// `SESSION_NOT_FOUND`.
pub const ERR_SESSION_NOT_FOUND: i32 = -32007;
/// `SKILL_NOT_FOUND`.
pub const ERR_SKILL_NOT_FOUND: i32 = -32008;
/// `SHUTTING_DOWN`.
pub const ERR_SHUTTING_DOWN: i32 = -32009;
/// `PERMISSION_POLICY_ERROR`.
pub const ERR_POLICY: i32 = -32010;

/// Parse a `"MAJOR.MINOR"` protocol version string.
pub fn parse_version(text: &str) -> Option<(u32, u32)> {
    let (major, minor) = text.split_once('.')?;
    let major: u32 = major.parse().ok()?;
    let minor: u32 = minor.parse().ok()?;
    // Reject anything but plain digits (`"1.0"`, not `"1.0.1"` or `"v1.0"`).
    if major.to_string() != major.to_string() || minor.to_string().is_empty() {
        return None;
    }
    Some((major, minor))
}

/// Tolerance rule (contract §3): same major, minor versions differ by
/// at most 1.
pub fn versions_compatible(a: (u32, u32), b: (u32, u32)) -> bool {
    a.0 == b.0 && a.1.abs_diff(b.1) <= 1
}

/// This side's protocol version as a `(major, minor)` pair.
pub fn own_version() -> (u32, u32) {
    (PROTOCOL_MAJOR, PROTOCOL_MINOR)
}

/// A JSON-RPC 2.0 success response: exactly one of `result` / `error`.
pub fn success_response(id: &Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

/// A JSON-RPC 2.0 error response. `data` is omitted when `None`.
/// Messages must never contain secrets, keys, or full file contents.
pub fn error_response(id: &Value, code: i32, message: &str, data: Option<Value>) -> Value {
    match data {
        Some(data) => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": code, "message": message, "data": data },
        }),
        None => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": code, "message": message },
        }),
    }
}

/// The JSON `null` id used when a request cannot be identified
/// (e.g. a parse error).
pub fn null_id() -> Value {
    Value::Null
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_parsing() {
        assert_eq!(parse_version("1.0"), Some((1, 0)));
        assert_eq!(parse_version("1.1"), Some((1, 1)));
        assert_eq!(parse_version("2.0"), Some((2, 0)));
        assert_eq!(parse_version("1"), None);
        assert_eq!(parse_version("1.0.1"), None);
        assert_eq!(parse_version("v1.0"), None);
        assert_eq!(parse_version(""), None);
        assert_eq!(parse_version("1.x"), None);
    }

    #[test]
    fn version_tolerance_is_plus_minus_one_minor() {
        assert!(versions_compatible((1, 0), (1, 0)));
        assert!(versions_compatible((1, 0), (1, 1)));
        assert!(versions_compatible((1, 1), (1, 0)));
        assert!(!versions_compatible((1, 0), (1, 2)));
        assert!(!versions_compatible((1, 0), (2, 0)));
        assert!(!versions_compatible((2, 0), (1, 0)));
    }

    #[test]
    fn responses_carry_exactly_one_of_result_or_error() {
        let ok = success_response(&json!(1), json!({"ok": true}));
        assert_eq!(ok["jsonrpc"], "2.0");
        assert_eq!(ok["id"], 1);
        assert!(ok.get("result").is_some());
        assert!(ok.get("error").is_none());
        let err = error_response(&json!("a"), ERR_INVALID_PARAMS, "bad params", None);
        assert!(err.get("result").is_none());
        assert_eq!(err["error"]["code"], ERR_INVALID_PARAMS);
        assert!(err["error"].get("data").is_none());
        let with_data = error_response(
            &json!(2),
            ERR_VERSION_UNSUPPORTED,
            "version unsupported",
            Some(json!({"protocol_version": "1.0"})),
        );
        assert_eq!(with_data["error"]["data"]["protocol_version"], "1.0");
    }
}
