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
            // An io::Error's source skips the error it wraps, where rustls puts its own, inside
            // another io::Error when it comes through hyper.
            let mut inner = io.get_ref();
            while let Some(wrapped) = inner {
                if tls(wrapped) {
                    return false;
                }
                inner = wrapped.downcast_ref::<std::io::Error>().and_then(|io| io.get_ref());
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use tokio_rustls::rustls::{self, pki_types::PrivateKeyDer, ServerConfig};

    /// A TLS server for "localhost" whose made-up certificate no client trusts.
    async fn untrusted_server() -> u16 {
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let _ = rustls::crypto::ring::default_provider().install_default();
        let cert = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).unwrap();
        let key = PrivateKeyDer::Pkcs8(cert.key_pair.serialize_der().into());
        let server = ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![cert.cert.der().clone()], key)
            .unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            while let Ok((socket, _)) = listener.accept().await {
                let _ = tokio_rustls::TlsAcceptor::from(Arc::new(server.clone())).accept(socket).await;
            }
        });
        port
    }

    #[tokio::test]
    async fn a_refused_certificate_is_never_reported_as_no_connection() {
        let port = untrusted_server().await;
        let refused = reqwest::Client::new().get(format!("https://localhost:{port}/")).send().await.unwrap_err();
        assert!(refused.is_connect(), "{refused:?}");
        let error = send_failed("Made-up Mail", refused);
        assert!(!is_offline(&error), "{}", error.0);
        assert!(error.0.starts_with("Made-up Mail could not be reached (") && !error.0.contains(NO_CONNECTION), "{}", error.0);
        // Nothing listens on the discard port: that is no connection.
        let closed = reqwest::Client::new().get("http://127.0.0.1:9/").send().await.unwrap_err();
        let error = send_failed("Made-up Mail", closed);
        assert_eq!(error.0, "Made-up Mail could not be reached (no connection).");
        assert!(is_offline(&error));
    }
}
