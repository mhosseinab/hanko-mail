//! Server certificates: the public roots, or the one certificate the user chose to trust
//! when adding the account (a self-signed or own-server certificate).

use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use tokio_rustls::rustls::{
    self,
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    client::WebPkiServerVerifier,
    pki_types::{CertificateDer, ServerName, UnixTime},
    ClientConfig, DigitallySignedStruct, RootCertStore, SignatureScheme,
};

use crate::error::{Error, Result};

/// A certificate the server presented, to show and, if the user accepts it, to keep.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts"))]
#[serde(rename_all = "camelCase")]
pub struct ServerCertificate {
    /// The certificate itself, base64 DER: what is stored when the user trusts it.
    pub der: String,
    /// SHA-256 of the certificate, as colon-separated hex, for the user to compare.
    pub fingerprint: String,
}

impl ServerCertificate {
    fn of(cert: &CertificateDer<'_>) -> Self {
        use base64::Engine;
        use sha2::Digest;
        let digest = sha2::Sha256::digest(cert.as_ref());
        ServerCertificate {
            der: base64::engine::general_purpose::STANDARD.encode(cert.as_ref()),
            fingerprint: digest.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(":"),
        }
    }
}

fn decode(der: &str) -> Result<Vec<u8>> {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD
        .decode(der.trim())
        .map_err(|_| Error("The trusted certificate stored for this account is damaged.".into()))
}

fn provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

/// Checks against the public roots and remembers what the server presented, so a refused
/// certificate can be shown to the user.
#[derive(Debug)]
struct Checked {
    public: Arc<WebPkiServerVerifier>,
    /// Exactly this certificate is accepted, whatever name or issuer it has.
    trusted: Option<Vec<u8>>,
    seen: Mutex<Option<CertificateDer<'static>>>,
}

impl ServerCertVerifier for Checked {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        name: &ServerName<'_>,
        ocsp: &[u8],
        now: UnixTime,
    ) -> std::result::Result<ServerCertVerified, rustls::Error> {
        *self.seen.lock().unwrap() = Some(end_entity.clone().into_owned());
        if self.trusted.as_deref() == Some(end_entity.as_ref()) {
            return Ok(ServerCertVerified::assertion());
        }
        self.public
            .verify_server_cert(end_entity, intermediates, name, ocsp, now)
    }
    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        self.public.verify_tls12_signature(message, cert, dss)
    }
    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        self.public.verify_tls13_signature(message, cert, dss)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.public.supported_verify_schemes()
    }
}

fn checked(trusted: Option<&str>) -> Result<Arc<Checked>> {
    let roots = RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    Ok(Arc::new(Checked {
        public: WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider())
            .build()?,
        trusted: trusted.map(decode).transpose()?,
        seen: Mutex::new(None),
    }))
}

fn config(verifier: Arc<Checked>) -> Result<ClientConfig> {
    Ok(ClientConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()?
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_no_client_auth())
}

async fn handshake<S>(
    host: &str,
    tcp: S,
    verifier: Arc<Checked>,
) -> std::io::Result<tokio_rustls::client::TlsStream<S>>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    let name = ServerName::try_from(host.trim().to_string()).map_err(std::io::Error::other)?;
    let config = config(verifier).map_err(|e| std::io::Error::other(e.0))?;
    tokio_rustls::TlsConnector::from(Arc::new(config)).connect(name, tcp).await
}

/// TLS over `tcp`: a certificate from the public roots for `host`, or exactly the one the
/// user trusted for this account.
pub(crate) async fn tls<S>(
    host: &str,
    tcp: S,
    trusted: Option<&str>,
) -> std::io::Result<tokio_rustls::client::TlsStream<S>>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    // Keep the I/O error kind so callers can distinguish connection loss from certificate rejection.
    let verifier = checked(trusted).map_err(|e| std::io::Error::other(e.0))?;
    handshake(host, tcp, verifier).await
}

/// TLS settings for an HTTPS client (CalDAV): the same check as `tls`, the public roots or
/// exactly the one certificate the user trusted, offering HTTP/1.1. The caller passes a trusted
/// certificate only for the host it was trusted for.
pub(crate) fn client_config(trusted: Option<&str>) -> Result<ClientConfig> {
    let mut client = config(checked(trusted)?)?;
    client.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(client)
}

/// The certificate a server presents if it is not one the public roots vouch for, so the
/// user can decide whether to trust it; `None` when it is publicly trusted.
pub(crate) async fn untrusted<S>(host: &str, tcp: S) -> Result<Option<ServerCertificate>>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    let verifier = checked(None)?;
    let refused = handshake(host, tcp, verifier.clone()).await.is_err();
    let seen = verifier.seen.lock().unwrap().take();
    match (refused, seen) {
        (true, Some(cert)) => Ok(Some(ServerCertificate::of(&cert))),
        (true, None) => Err(Error(format!("{} did not present a certificate.", host.trim()))),
        (false, _) => Ok(None),
    }
}

/// Reads reply lines until the one that ends the reply (`done`), failing unless it is `ok`.
async fn reply<R: tokio::io::AsyncBufRead + Unpin>(
    lines: &mut R,
    done: impl Fn(&str) -> bool,
    ok: impl Fn(&str) -> bool,
) -> Result<()> {
    use tokio::io::AsyncBufReadExt;
    loop {
        let mut line = String::new();
        if lines.read_line(&mut line).await? == 0 {
            return Err(Error("The server closed the connection.".into()));
        }
        if done(&line) {
            return if ok(&line) { Ok(()) } else { Err(Error(format!("The server refused STARTTLS: {}", line.trim()))) };
        }
    }
}

/// Asks a plain connection to switch to TLS, the IMAP or the SMTP way.
async fn start_tls(tcp: tokio::net::TcpStream, outgoing: bool) -> Result<tokio::net::TcpStream> {
    use tokio::io::AsyncWriteExt;
    let mut lines = tokio::io::BufReader::new(tcp);
    if outgoing {
        let last = |l: &str| l.as_bytes().get(3) != Some(&b'-');
        reply(&mut lines, last, |l| l.starts_with("220")).await?;
        lines.get_mut().write_all(b"EHLO hankomail\r\n").await?;
        reply(&mut lines, last, |l| l.starts_with("250")).await?;
        lines.get_mut().write_all(b"STARTTLS\r\n").await?;
        reply(&mut lines, last, |l| l.starts_with("220")).await?;
    } else {
        reply(&mut lines, |_| true, |l| l.starts_with("* OK")).await?;
        lines.get_mut().write_all(b"h1 STARTTLS\r\n").await?;
        reply(&mut lines, |l| l.starts_with("h1 "), |l| l.starts_with("h1 OK")).await?;
    }
    Ok(lines.into_inner())
}

/// The certificate `settings`' server presents, if the public roots do not vouch for it.
/// `outgoing` says how to ask for STARTTLS: SMTP rather than IMAP.
pub async fn presented(
    settings: &crate::model::ServerSettings,
    outgoing: bool,
) -> Result<Option<ServerCertificate>> {
    use crate::model::Security;
    let open = async {
        let tcp = tokio::net::TcpStream::connect((settings.host.trim(), settings.port)).await?;
        match settings.security {
            Security::Tls => untrusted(&settings.host, tcp).await,
            Security::Starttls => untrusted(&settings.host, start_tls(tcp, outgoing).await?).await,
            Security::None => Ok(None),
        }
    };
    tokio::time::timeout(std::time::Duration::from_secs(20), open)
        .await
        .unwrap_or_else(|_| Err(Error(format!("Connecting to {} timed out.", settings.host.trim()))))
}

/// TLS settings for sending mail through a server whose certificate the user trusted, and that
/// certificate. The handshake itself accepts any certificate, because the mail library refuses
/// one marked as an authority, as Proton Mail Bridge's is, even when it is the trusted one. The
/// caller must compare what the server presented before it sends anything private.
pub(crate) fn smtp_tls(
    host: &str,
    trusted: &str,
) -> Result<(lettre::transport::smtp::client::TlsParameters, Vec<u8>)> {
    use lettre::transport::smtp::client::{CertificateStore, TlsParameters};
    let trusted = decode(trusted)?;
    let parameters = TlsParameters::builder(host.trim().to_string())
        .certificate_store(CertificateStore::None)
        .dangerous_accept_invalid_certs(true)
        .dangerous_accept_invalid_hostnames(true)
        .build_rustls()?;
    Ok((parameters, trusted))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio_rustls::rustls::{pki_types::PrivateKeyDer, ServerConfig};

    /// A TLS server on 127.0.0.1 with a self-signed certificate for `names`; it echoes one
    /// byte. Returns its port and certificate.
    async fn self_signed_server(names: &[&str]) -> (u16, ServerCertificate) {
        let cert = rcgen::generate_simple_self_signed(
            names.iter().map(|n| n.to_string()).collect::<Vec<_>>(),
        )
        .unwrap();
        let key = PrivateKeyDer::Pkcs8(cert.key_pair.serialize_der().into());
        let server = ServerConfig::builder_with_provider(provider())
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![cert.cert.der().clone()], key)
            .unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            while let Ok((socket, _)) = listener.accept().await {
                let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(server.clone()));
                tokio::spawn(async move {
                    if let Ok(mut tls) = acceptor.accept(socket).await {
                        let mut b = [0u8; 1];
                        if tls.read_exact(&mut b).await.is_ok() {
                            let _ = tls.write_all(&b).await;
                        }
                    }
                });
            }
        });
        (port, ServerCertificate::of(cert.cert.der()))
    }

    async fn connect(port: u16, host: &str, trusted: Option<&str>) -> Result<()> {
        let tcp = tokio::net::TcpStream::connect(("127.0.0.1", port)).await?;
        let mut tls = tls(host, tcp, trusted).await?;
        tls.write_all(b"x").await?;
        let mut b = [0u8; 1];
        tls.read_exact(&mut b).await?;
        Ok(())
    }

    #[tokio::test]
    async fn imap_recovery_does_not_retry_a_rejected_certificate() {
        let (port, _) = self_signed_server(&["mail.own.test"]).await;
        let settings = crate::model::ImapSettings {
            host: "127.0.0.1".into(), port, security: crate::model::Security::Tls,
            username: "sam@example.test".into(), trusted_certificate: None,
        };
        let secret = crate::model::Secret::OAuthToken("example".into());
        let result = crate::imap::connect_once(&settings, &secret).await;
        assert!(matches!(result, Err(crate::imap::LoginFailure::Other(e)) if e.0.to_lowercase().contains("certificate")));
    }

    #[tokio::test]
    async fn a_self_signed_certificate_is_refused_unless_the_user_trusted_it() {
        let (port, cert) = self_signed_server(&["mail.own.test"]).await;
        let refused = connect(port, "127.0.0.1", None).await.unwrap_err();
        assert!(refused.0.to_lowercase().contains("certificate"), "{}", refused.0);
        // The trusted certificate is accepted although it names another host.
        connect(port, "127.0.0.1", Some(&cert.der)).await.unwrap();
    }

    #[tokio::test]
    async fn trusting_one_certificate_does_not_trust_another() {
        let (port, _) = self_signed_server(&["mail.own.test"]).await;
        let (_, other) = self_signed_server(&["mail.own.test"]).await;
        assert!(connect(port, "127.0.0.1", Some(&other.der)).await.is_err());
    }

    #[tokio::test]
    async fn the_refused_certificate_is_shown_to_the_user() {
        let (port, cert) = self_signed_server(&["localhost"]).await;
        let tcp = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        let shown = untrusted("localhost", tcp).await.unwrap().unwrap();
        assert_eq!(shown, cert);
        assert_eq!(shown.fingerprint.len(), 32 * 3 - 1);
    }

    #[tokio::test]
    async fn an_smtp_server_s_certificate_is_read_after_starttls() {
        use tokio::io::AsyncBufReadExt;
        let (tls_port, cert) = self_signed_server(&["localhost"]).await;
        // A plain SMTP front that hands the connection to the TLS server after STARTTLS.
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (socket, _) = listener.accept().await.unwrap();
            let mut lines = tokio::io::BufReader::new(socket);
            lines.get_mut().write_all(b"220-hello\r\n220 ready\r\n").await.unwrap();
            let mut l = String::new();
            lines.read_line(&mut l).await.unwrap();
            lines.get_mut().write_all(b"250-x\r\n250 STARTTLS\r\n").await.unwrap();
            lines.read_line(&mut l).await.unwrap();
            lines.get_mut().write_all(b"220 go\r\n").await.unwrap();
            let mut plain = lines.into_inner();
            let mut tls = tokio::net::TcpStream::connect(("127.0.0.1", tls_port)).await.unwrap();
            let _ = tokio::io::copy_bidirectional(&mut plain, &mut tls).await;
        });
        let settings = crate::model::ServerSettings {
            host: "localhost".into(),
            port,
            security: crate::model::Security::Starttls,
            username: "a".into(),
            trusted_certificate: None,
        };
        assert_eq!(presented(&settings, true).await.unwrap(), Some(cert));
    }

    #[test]
    fn a_damaged_stored_certificate_is_reported() {
        assert!(smtp_tls("mail.own.test", "not base64!").is_err());
        assert!(checked(Some("not base64!")).is_err());
    }
}
