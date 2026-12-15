//! One error type for the whole core: a message the UI can show, and the message for a
//! request that got no answer.

use std::fmt::Display;

/// Deliberately does not implement `Display`, so that the blanket
/// `From<E: Display>` below can convert any library error with `?`.
#[derive(Debug)]
pub struct Error(pub String);

impl<E: Display> From<E> for Error {
    fn from(e: E) -> Self {
        Error(e.to_string())
    }
}

impl serde::Serialize for Error {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.0)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// A request that got no answer. The error names no address: it can hold a calendar's id. One
/// that found no connection (no network, or the name not found) says so: nothing was sent.
pub(crate) fn send_failed(provider: &str, error: reqwest::Error) -> Error {
    match no_connection(&error) {
        true => Error(format!("{provider} could not be reached ({NO_CONNECTION}).")),
        false => Error(format!("{provider} could not be reached ({}).", error.without_url())),
    }
}

/// Whether the connection itself could not be opened: the name was not found (hyper's "dns
/// error"), the address refused or could not be reached, or connecting timed out. Never a
/// TLS error, such as a certificate that was not accepted.
fn no_connection(error: &reqwest::Error) -> bool {
    use std::io::ErrorKind::*;
    let tls = |e: &(dyn std::error::Error + 'static)| e.is::<tokio_rustls::rustls::Error>();
    let mut network = error.is_connect() && error.is_timeout();
    let mut source: Option<&(dyn std::error::Error + 'static)> = Some(error);
    while let Some(e) = source {
        if tls(e) {
            return false;
        }
        if let Some(io) = e.downcast_ref::<std::io::Error>() {
            // An io::Error's source skips the error it wraps, where rustls puts its own.
            if io.get_ref().is_some_and(|inner| tls(inner)) {
                return false;
            }
            network |= matches!(io.kind(), ConnectionRefused | TimedOut | NetworkUnreachable | HostUnreachable | NetworkDown | AddrNotAvailable);
        }
        network |= e.to_string() == "dns error";
        source = e.source();
    }
    error.is_connect() && network
}

const NO_CONNECTION: &str = "no connection";

/// Whether a request failed before anything was sent: no connection could be opened.
pub(crate) fn is_offline(error: &Error) -> bool {
    error.0.ends_with(&format!("could not be reached ({NO_CONNECTION})."))
}
