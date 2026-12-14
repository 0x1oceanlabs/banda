//! Where a connection to the API may come from: Banda's window, the CLI
//! and pages of this machine, never through a proxy.

use super::APP_ORIGIN;
use axum::http::{HeaderMap, header};

/// A web page elsewhere must not reach the engine. Banda's window, the
/// CLI (no origin) and pages served from this machine may try, and still
/// need the token. An opaque origin (`null`) could be any page.
pub(super) fn origin_allowed(origin: Option<&str>) -> bool {
    let Some(origin) = origin else { return true };
    if origin == APP_ORIGIN {
        return true;
    }
    match origin.split_once("://") {
        Some(("http" | "https", rest)) => loopback(rest),
        _ => false,
    }
}

/// Whether `authority`, a host with or without a port and a path, names
/// this machine's loopback.
fn loopback(authority: &str) -> bool {
    let host = if authority.starts_with("[::1]") {
        "[::1]"
    } else {
        authority.split([':', '/']).next().unwrap_or_default()
    };
    matches!(host, "localhost" | "127.0.0.1" | "[::1]")
}

/// Whether a request came through a proxy, as `tailscale serve` or a
/// reverse proxy carries one: by what a proxy adds, or by a `Host` that
/// names this machine other than by its loopback. The API is for the
/// programs on this machine, and the owner's secret is taken from no
/// network: what a network carries comes to the door (ADR 0124, decision
/// 2). A pipe that hides itself, as an ssh forward does, is its user's
/// own.
pub(super) fn through_a_proxy(headers: &HeaderMap) -> bool {
    let added = headers.keys().any(|name| {
        let name = name.as_str();
        name == "forwarded" || name.starts_with("x-forwarded-") || name.starts_with("tailscale-")
    });
    let host = headers
        .get(header::HOST)
        .and_then(|host| host.to_str().ok());
    added || !host.is_some_and(loopback)
}
