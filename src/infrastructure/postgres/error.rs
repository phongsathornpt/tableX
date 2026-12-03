use std::error::Error as StdError;

use super::model::{PostgresConnectionProfile, PostgresSslMode};
use crate::infrastructure::error::DatabaseError;

pub(crate) fn format_connection_error(
    profile: &PostgresConnectionProfile,
    error: tokio_postgres::Error,
) -> String {
    format!(
        "could not connect to {}:{} ({}): {}",
        profile.host,
        profile.port,
        profile.database,
        format_postgres_error(&error)
    )
}

pub(crate) fn format_postgres_error(error: &tokio_postgres::Error) -> String {
    if let Some(db_error) = error.as_db_error() {
        let mut parts = Vec::new();
        parts.push(format!("{}: {}", db_error.severity(), db_error.message()));
        if let Some(detail) = db_error.detail() {
            parts.push(format!("detail: {detail}"));
        }
        if let Some(hint) = db_error.hint() {
            parts.push(format!("hint: {hint}"));
        }
        if let Some(where_) = db_error.where_() {
            parts.push(format!("where: {where_}"));
        }
        return normalize_error_terms(parts.join("; "));
    }
    postgres_error_detail(error)
}

pub(crate) fn format_tls_connection_error(
    profile: &PostgresConnectionProfile,
    error: tokio_postgres::Error,
    mode: PostgresSslMode,
) -> DatabaseError {
    let mode_guidance = match mode {
        PostgresSslMode::Prefer => {
            "SSL mode 'prefer' only falls back when the PostgreSQL server declines TLS"
        }
        PostgresSslMode::Require => "SSL mode 'require' does not permit a plaintext fallback",
        PostgresSslMode::Disable => "SSL mode 'disable' does not use TLS",
    };
    DatabaseError::new(format!(
        "TLS connection to {}:{} ({}) failed: {}. {mode_guidance}; certificate validation remains enabled. Install the server CA, use a hostname covered by the certificate, or choose 'disable' only when plaintext is intentional.",
        profile.host,
        profile.port,
        profile.database,
        postgres_error_detail(&error)
    ))
}

fn postgres_error_detail(error: &tokio_postgres::Error) -> String {
    let mut detail = error.to_string();
    let mut source = error.source();
    while let Some(error) = source {
        let message = error.to_string();
        if !message.is_empty() && !detail.contains(&message) {
            detail.push_str("; ");
            detail.push_str(&message);
        }
        source = error.source();
    }
    normalize_error_terms(detail)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ConnectionErrorSummary {
    pub(crate) title: &'static str,
    pub(crate) message: &'static str,
}

pub(crate) fn classify_connection_error(detail: &str) -> ConnectionErrorSummary {
    let lower = detail.to_ascii_lowercase();

    if lower.contains("tls connection")
        || lower.contains("certificate")
        || lower.contains("unknown issuer")
        || lower.contains("handshake")
        || lower.contains("ssl")
    {
        return ConnectionErrorSummary {
            title: "TLS certificate or handshake failed",
            message: "Verify the SSL mode, server hostname, or CA certificate path before reconnecting.",
        };
    }

    if lower.contains("password authentication failed")
        || lower.contains("no password supplied")
        || lower.contains("28p01")
        || lower.contains("28000")
    {
        return ConnectionErrorSummary {
            title: "Authentication failed",
            message: "Check the PostgreSQL username and password, then test the connection again.",
        };
    }

    if lower.contains("database") && lower.contains("does not exist") || lower.contains("3d000") {
        return ConnectionErrorSummary {
            title: "Database not found",
            message: "Check the database name in the connection settings.",
        };
    }

    if lower.contains("timed out")
        || lower.contains("connection refused")
        || lower.contains("name or service not known")
        || lower.contains("nodename nor servname")
        || lower.contains("no route to host")
        || lower.contains("network is unreachable")
        || lower.contains("could not translate host name")
    {
        return ConnectionErrorSummary {
            title: "PostgreSQL server unreachable",
            message: "Check the host, port, and network/firewall access to the server.",
        };
    }

    ConnectionErrorSummary {
        title: "Connection failed",
        message: "Could not connect to this PostgreSQL server. Review the details below.",
    }
}

pub(crate) fn normalize_error_terms(detail: String) -> String {
    detail.replace("UnknownIssuer", "unknown issuer")
}

#[cfg(test)]
#[path = "../../../tests/unit/infrastructure/postgres/error.rs"]
mod tests;
