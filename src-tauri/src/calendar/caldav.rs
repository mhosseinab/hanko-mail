//! CalDAV (RFC 4791) for password accounts: finding the calendar home (RFC 6764), the calendars
//! in it, and their instances in the window, expanded by the server. Read only.
//!
//! The password goes only over a connection whose certificate was accepted (the mail check in
//! certificate.rs), and only to a server the user typed, to the address's own domain or a
//! subdomain of it, or to this computer. Redirects and hrefs never leave the server's origin.

use std::time::Duration;

use reqwest::header::{CONTENT_TYPE, LOCATION};
use reqwest::{Method, StatusCode, Url};

use super::dav_xml::{self, Response, APPLE, CALDAV, CALENDARSERVER, DAV};
use super::remote::{colour_index, read_capped, send_failed, Fetched};
use crate::db::{CalendarRow, EventRow};
use crate::error::{Error, Result};
use crate::model::{Security, ServerSettings};

mod objects;

use objects::{utc, Read};

/// The account's own sign-in, sent to its calendar server with every request (basic auth).
pub struct Login {
    pub user: String,
    pub password: String,
}

/// What the account's status says when the server leaves repeating events unexpanded.
pub const NOT_EXPANDED: &str = "This calendar server does not expand repeating events; they are not shown.";

const MAX_REDIRECTS: usize = 3;
const LOGIN_IN_ADDRESS: &str = "An address with a name or password in it is not used.";
const XML: &str = "application/xml; charset=utf-8";
const PRINCIPAL: &str = r#"<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:"><d:prop><d:current-user-principal/></d:prop></d:propfind>"#;
const HOME_SET: &str = r#"<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><c:calendar-home-set/></d:prop></d:propfind>"#;
const CALENDARS: &str = r#"<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:cs="http://calendarserver.org/ns/" xmlns:ic="http://apple.com/ns/ical/"><d:prop><d:resourcetype/><d:displayname/><ic:calendar-color/><cs:getctag/><d:sync-token/><d:current-user-privilege-set/><c:supported-calendar-component-set/></d:prop></d:propfind>"#;

/// An account's calendar server, at its calendar home.
pub struct Dav {
    client: reqwest::Client,
    /// The same, following no redirect: for the writes.
    writer: reqwest::Client,
    home: Url,
    login: Login,
    /// The account's address and username, lower case, to find the user among the attendees.
    me: Vec<String>,
}

/// The instances of one calendar, and what could not be shown.
pub struct Instances {
    pub(crate) fetched: Fetched,
    /// Events that could not be read, or that have no time in UTC or as a date.
    pub skipped: usize,
    /// An event still carried its repeat rule: the server did not expand it.
    pub not_expanded: bool,
}

impl Instances {
    pub fn rows(&self) -> &[EventRow] {
        match &self.fetched {
            Fetched::Rows { rows, .. } => rows,
            Fetched::Unchanged => &[],
        }
    }

    /// What the account's status says about this calendar, if anything was left out.
    pub fn notice(&self) -> Option<String> {
        let unread = match self.skipped {
            0 => None,
            1 => Some("1 event could not be read and is not shown.".to_string()),
            n => Some(format!("{n} events could not be read and are not shown.")),
        };
        let parts: Vec<String> = self.not_expanded.then(|| NOT_EXPANDED.to_string()).into_iter().chain(unread).collect();
        (!parts.is_empty()).then(|| parts.join(" "))
    }
}

fn host(url: &Url) -> String {
    url.host_str().unwrap_or_default().to_ascii_lowercase()
}

/// An address with a name or password in it, which this app never sends.
fn has_login(url: &Url) -> bool {
    !url.username().is_empty() || url.password().is_some()
}

fn same_origin(a: &Url, b: &Url) -> bool {
    a.scheme() == b.scheme() && host(a) == host(b) && a.port_or_known_default() == b.port_or_known_default()
}

/// https, or plain http to this computer only: the rule of `ServerSettings::check_security`.
fn allowed(url: &Url) -> Result<()> {
    if url.host_str().is_none() || !matches!(url.scheme(), "https" | "http") {
        return Err(Error("The calendar server's address is not valid.".into()));
    }
    let settings = ServerSettings {
        host: url.host_str().unwrap_or_default().to_string(),
        port: url.port_or_known_default().unwrap_or(0),
        security: Security::None,
        username: String::new(),
        trusted_certificate: None,
    };
    if url.scheme() == "http" && !settings.is_on_this_computer() {
        return Err(Error(format!(
            "HankoMail reaches {} only over https. Plain http is for a test server on this computer.",
            host(url)
        )));
    }
    Ok(())
}

/// A client for `url`'s host. The mail server's trusted certificate counts only when this is
/// the mail server's own host. `follow` lets it follow redirects within the origin, at most 3.
fn client(url: &Url, mail: Option<&ServerSettings>, follow: bool) -> Result<reqwest::Client> {
    let trusted = mail
        .filter(|m| m.host.trim().eq_ignore_ascii_case(&host(url)))
        .and_then(|m| m.trusted_certificate.as_deref());
    let origin = url.clone();
    let policy = match follow {
        false => reqwest::redirect::Policy::none(),
        true => reqwest::redirect::Policy::custom(move |attempt| {
            if attempt.previous().len() > MAX_REDIRECTS || !same_origin(attempt.url(), &origin) {
                attempt.stop()
            } else {
                attempt.follow()
            }
        }),
    };
    // Direct, as the mail connections: a password over plain http to this computer must never
    // go through a proxy.
    let builder = reqwest::Client::builder()
        .tls_backend_preconfigured(crate::certificate::client_config(trusted)?)
        .redirect(policy)
        .no_proxy()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30));
    Ok(routed(builder).build()?)
}

/// A failed request names the host only: the path can hold the address.
fn send_error(url: &Url, error: reqwest::Error) -> Error {
    let mut source: Option<&dyn std::error::Error> = Some(&error);
    while let Some(e) = source {
        if e.to_string().to_ascii_lowercase().contains("certificate") {
            return Error(format!("{}'s certificate was not accepted, so nothing was sent to it.", host(url)));
        }
        source = e.source();
    }
    send_failed(&host(url), error)
}

/// Finds the calendar home: at the server the user typed, or else through the address's
/// domain (`/.well-known/caldav`, asked without the password). Then, with the password, the
/// current user's principal and its calendar home.
pub async fn discover(address: &str, typed: Option<&str>, login: Login, mail: Option<&ServerSettings>) -> Result<Dav> {
    let context = match typed.map(str::trim).filter(|t| !t.is_empty()) {
        Some(typed) => typed_url(typed)?,
        None => well_known(address, mail).await?,
    };
    let mut dav = Dav::at(context.as_str(), address, login, mail)?;
    let principal = dav.find_href(&context, PRINCIPAL, DAV, "current-user-principal").await?;
    let principal = principal.unwrap_or(context);
    let home = dav.find_href(&principal, HOME_SET, CALDAV, "calendar-home-set").await?;
    dav.home = home.ok_or(Error(format!("{} did not say where the calendars are.", host(&principal))))?;
    Ok(dav)
}

/// What the user typed in the server field: a URL, or a host name for https.
fn typed_url(typed: &str) -> Result<Url> {
    let text = if typed.contains("://") { typed.to_string() } else { format!("https://{typed}") };
    let url = Url::parse(&text).map_err(|_| Error("The calendar server's address is not valid.".into()))?;
    if !url.username().is_empty() || url.password().is_some() {
        return Err(Error("Type the calendar server's address without a name or password in it.".into()));
    }
    allowed(&url)?;
    Ok(url)
}

/// The well-known URL of the address's domain, or where it redirects within that domain. A 401
/// or a 207 there means the server is found. No password is sent.
async fn well_known(address: &str, mail: Option<&ServerSettings>) -> Result<Url> {
    let domain = address.rsplit_once('@').map(|(_, d)| d.trim().to_ascii_lowercase()).unwrap_or_default();
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '-';
    // A bare top-level domain (`sam@ai`) is no organisation's own: it must not be asked.
    let labels = domain.split('.').collect::<Vec<_>>();
    if labels.len() < 2 || labels.iter().any(|l| l.is_empty()) || !domain.chars().all(plain) {
        return Err(Error("Type the calendar server's address in the server field.".into()));
    }
    let mut url = Url::parse(&format!("https://{domain}/.well-known/caldav"))
        .map_err(|_| Error("Type the calendar server's address in the server field.".into()))?;
    for _ in 0..=MAX_REDIRECTS {
        let response = client(&url, mail, false)?
            .request(Method::from_bytes(b"PROPFIND").unwrap(), url.clone())
            .header("Depth", "0")
            .header(CONTENT_TYPE, XML)
            .body(PRINCIPAL)
            .send()
            .await
            .map_err(|e| send_error(&url, e))?;
        let status = response.status();
        if status == StatusCode::UNAUTHORIZED || status == StatusCode::MULTI_STATUS {
            return Ok(url);
        }
        let location = response.headers().get(LOCATION).and_then(|l| l.to_str().ok());
        let Some(next) = location.filter(|_| status.is_redirection()).and_then(|l| url.join(l).ok()) else {
            return Err(Error(format!("No calendar server answered at {domain} ({status}). Type its address in the server field.")));
        };
        let to = host(&next);
        if to != domain && !to.ends_with(&format!(".{domain}")) {
            return Err(Error(format!("Your calendar server is at {to}. Type it in the server field to use it.")));
        }
        allowed(&next)?;
        url = next;
    }
    Err(Error(format!("{domain} redirected too many times. Type the calendar server's address in the server field.")))
}

impl Dav {
    /// The server at a known calendar home, as stored when Calendar was switched on.
    pub fn at(home: &str, address: &str, login: Login, mail: Option<&ServerSettings>) -> Result<Dav> {
        let home = Url::parse(home).map_err(|_| Error("The calendar server's address is not valid.".into()))?;
        allowed(&home)?;
        let me = [address, login.user.as_str()].iter().map(|a| a.trim().to_lowercase()).filter(|a| !a.is_empty()).collect();
        Ok(Dav { client: client(&home, mail, true)?, writer: client(&home, mail, false)?, home, login, me })
    }

    pub fn home(&self) -> &str {
        self.home.as_str()
    }

    /// The account's address and username, lower case.
    pub(crate) fn me(&self) -> &[String] {
        &self.me
    }

    /// `href` read against the calendar home, refused unless it is on this server.
    pub(crate) fn on_server(&self, href: &str) -> Result<Url> {
        self.resolve(&self.home, href)
    }

    /// `href` read against `base`, refused unless it is on this server.
    fn resolve(&self, base: &Url, href: &str) -> Result<Url> {
        let url = base.join(href.trim()).map_err(|_| Error(format!("{} sent an address this app cannot read.", host(base))))?;
        if has_login(&url) {
            return Err(Error(LOGIN_IN_ADDRESS.into()));
        }
        if !same_origin(&url, &self.home) {
            return Err(Error(format!("{} pointed to another server ({}), which this app does not follow.", host(&self.home), host(&url))));
        }
        Ok(url)
    }

    /// Sends a request with the password, to this server only. `follow` lets it follow
    /// redirects within the server; a write never does.
    pub(crate) async fn request(&self, method: Method, url: &Url, headers: &[(&str, &str)], body: String, follow: bool) -> Result<reqwest::Response> {
        if !same_origin(url, &self.home) {
            return Err(Error(format!("{} is not this account's calendar server.", host(url))));
        }
        if has_login(url) {
            return Err(Error(LOGIN_IN_ADDRESS.into()));
        }
        let client = if follow { &self.client } else { &self.writer };
        let mut request = client.request(method, url.clone()).basic_auth(&self.login.user, Some(&self.login.password));
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        request.body(body).send().await.map_err(|e| send_error(url, e))
    }

    /// Sends a request with the password and returns the 207 reply's body.
    async fn send(&self, method: &[u8], url: &Url, depth: &str, body: String) -> Result<Vec<u8>> {
        let headers = [("Depth", depth), (CONTENT_TYPE.as_str(), XML)];
        let response = self.request(Method::from_bytes(method).unwrap(), url, &headers, body, true).await?;
        match response.status() {
            StatusCode::MULTI_STATUS => read_capped(response, dav_xml::MAX_BYTES).await,
            StatusCode::UNAUTHORIZED => Err(Error(format!("{} did not accept this account's password.", host(url)))),
            status => Err(Error(format!("{} refused the request ({status}).", host(url)))),
        }
    }

    /// The href in a property of `url` (Depth 0), such as the principal or the calendar home.
    async fn find_href(&self, url: &Url, body: &str, ns: &str, name: &str) -> Result<Option<Url>> {
        let reply = self.send(b"PROPFIND", url, "0", body.to_string()).await?;
        let responses = dav_xml::multistatus(&reply)?;
        let href = responses.iter().find_map(|r| r.prop(ns, name)?.child(DAV, "href")).map(|h| h.text.clone());
        href.map(|h| self.resolve(url, &h)).transpose()
    }

    /// The calendars in the home that hold events, each with its change marker (the ctag, or
    /// else the sync token). `remote_id` is the calendar's path on the server.
    pub async fn calendars(&self) -> Result<Vec<(CalendarRow, Option<String>)>> {
        let reply = self.send(b"PROPFIND", &self.home, "1", CALENDARS.to_string()).await?;
        let scheduling = self.schedules().await?;
        let mut list = Vec::new();
        for response in dav_xml::multistatus(&reply)? {
            let is_calendar = response.prop(DAV, "resourcetype").is_some_and(|t| t.child(CALDAV, "calendar").is_some());
            if !is_calendar || !holds_events(&response) {
                continue;
            }
            let url = self.resolve(&self.home, &response.href)?;
            list.push(calendar(&response, url.path(), scheduling));
        }
        Ok(list)
    }

    /// Whether the server sends invitations itself (RFC 6638 `calendar-auto-schedule`).
    async fn schedules(&self) -> Result<bool> {
        let response = self
            .client
            .request(Method::OPTIONS, self.home.clone())
            .basic_auth(&self.login.user, Some(&self.login.password))
            .send()
            .await
            .map_err(|e| send_error(&self.home, e))?;
        let dav = response.headers().get_all("DAV").iter().filter_map(|v| v.to_str().ok());
        let tokens: Vec<String> = dav.flat_map(|v| v.split(',')).map(|t| t.trim().to_ascii_lowercase()).collect();
        Ok(response.status().is_success() && tokens.iter().any(|t| t == "calendar-auto-schedule"))
    }

    /// Every instance of the calendar at `href` between `from` and `to` (Unix seconds), each
    /// repeating event expanded by the server. `marker` is the one the last listing returned,
    /// and `ctag` the calendar's marker now: when they match, nothing is asked.
    pub async fn instances(&self, href: &str, from: i64, to: i64, marker: Option<&str>, ctag: Option<&str>) -> Result<Instances> {
        let now = ctag.map(|c| format!("{from}|{c}"));
        if now.is_some() && now.as_deref() == marker {
            return Ok(Instances { fetched: Fetched::Unchanged, skipped: 0, not_expanded: false });
        }
        let url = self.resolve(&self.home, href)?;
        let reply = self.send(b"REPORT", &url, "1", query(from, to)).await?;
        let mut read = Read::default();
        for response in dav_xml::multistatus(&reply)? {
            // An object gone since the server listed it comes with its own 404 and no data.
            let gone = response.status.is_some_and(|s| !(200..300).contains(&s));
            let Some(data) = response.prop(CALDAV, "calendar-data").filter(|_| !gone) else { continue };
            let object = self.resolve(&url, &response.href)?;
            let etag = response.prop(DAV, "getetag").map(|e| e.text.trim()).unwrap_or_default();
            read.object(&data.text, object.path(), etag, &self.me);
        }
        Ok(Instances { fetched: Fetched::Rows { rows: read.rows, marker: now }, skipped: read.skipped, not_expanded: read.not_expanded })
    }
}

fn holds_events(response: &Response) -> bool {
    // Without the property a calendar takes every kind of component (RFC 4791 §5.2.3).
    let Some(set) = response.prop(CALDAV, "supported-calendar-component-set") else { return true };
    set.all(CALDAV, "comp").any(|c| c.attr("name").is_some_and(|n| n.eq_ignore_ascii_case("VEVENT")))
}

fn calendar(response: &Response, id: &str, scheduling: bool) -> (CalendarRow, Option<String>) {
    let text = |ns: &str, name: &str| response.prop(ns, name).map(|p| p.text.trim().to_string()).filter(|t| !t.is_empty());
    let fallback = id.trim_end_matches('/').rsplit('/').next().unwrap_or(id);
    let name = text(DAV, "displayname").unwrap_or_else(|| fallback.to_string());
    // Apple's colour is #RRGGBB or #RRGGBBAA.
    let colour = text(APPLE, "calendar-color").map(|c| c.chars().take(7).collect::<String>());
    let privileges = response.prop(DAV, "current-user-privilege-set");
    let writable = privileges.is_some_and(|set| {
        set.all(DAV, "privilege").any(|p| p.child(DAV, "write").is_some() || p.child(DAV, "write-content").is_some())
    });
    let row = CalendarRow {
        remote_id: id.to_string(),
        name,
        color: colour_index(colour.as_deref(), id),
        read_only: !writable,
        can_invite: writable && scheduling,
    };
    (row, text(CALENDARSERVER, "getctag").or_else(|| text(DAV, "sync-token")))
}

/// A calendar-query for the events in the window, expanded into instances (RFC 4791 §9.6.5).
fn query(from: i64, to: i64) -> String {
    let (start, end) = (utc(from), utc(to));
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?><c:calendar-query xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><d:getetag/><c:calendar-data><c:expand start="{start}" end="{end}"/></c:calendar-data></d:prop><c:filter><c:comp-filter name="VCALENDAR"><c:comp-filter name="VEVENT"><c:time-range start="{start}" end="{end}"/></c:comp-filter></c:comp-filter></c:filter></c:calendar-query>"#
    )
}

/// The app resolves host names as usual; the tests lead made-up ones to a stand-in.
#[cfg(not(test))]
fn routed(builder: reqwest::ClientBuilder) -> reqwest::ClientBuilder {
    builder
}

#[cfg(test)]
use tests::routed;

#[cfg(test)]
pub(crate) mod tests {
    use std::net::SocketAddr;
    use std::sync::{Arc, Mutex};

    use base64::Engine;
    use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
    use tokio_rustls::rustls::{crypto::ring, pki_types::PrivateKeyDer, ServerConfig};

    use super::*;
    use crate::calendar::remote::stand_in::{serve, status, Reply};
    use crate::calendar::model::EventResponse;
    use crate::calendar::remote::Window;

    const PRINCIPAL_XML: &str = include_str!("../../tests/fixtures/calendar/caldav/principal.xml");
    const HOME_SET_XML: &str = include_str!("../../tests/fixtures/calendar/caldav/home_set.xml");
    const CALENDARS_XML: &str = include_str!("../../tests/fixtures/calendar/caldav/calendars.xml");
    const EXPANDED: &str = include_str!("../../tests/fixtures/calendar/caldav/events_expanded.xml");
    const NOT_EXPANDED_XML: &str = include_str!("../../tests/fixtures/calendar/caldav/events_not_expanded.xml");
    const UNREADABLE: &str = include_str!("../../tests/fixtures/calendar/caldav/events_unreadable.xml");
    const PASSWORD: &str = "made-up-pass";
    const NOW: i64 = 1_797_263_232; // 2026-12-14 15:47:12 UTC

    /// Made-up host names that lead to a stand-in on 127.0.0.1; each test uses its own.
    static ROUTES: Mutex<Vec<(String, SocketAddr)>> = Mutex::new(Vec::new());

    pub(crate) fn routed(mut builder: reqwest::ClientBuilder) -> reqwest::ClientBuilder {
        for (host, address) in ROUTES.lock().unwrap().iter() {
            builder = builder.resolve(host, *address);
        }
        builder
    }

    fn route(host: &str, port: u16) {
        ROUTES.lock().unwrap().push((host.to_string(), SocketAddr::from(([127, 0, 0, 1], port))));
    }

    fn login() -> Login {
        Login { user: "sam@example.test".into(), password: PASSWORD.into() }
    }

    fn mail(host: &str, trusted: &str) -> ServerSettings {
        ServerSettings {
            host: host.into(),
            port: 993,
            security: Security::Tls,
            username: "sam@example.test".into(),
            trusted_certificate: Some(trusted.into()),
        }
    }

    fn multi(body: &str) -> Reply {
        status("207 Multi-Status", body)
    }

    fn redirect(to: &str) -> Reply {
        Reply { status: "301 Moved Permanently", headers: format!("Location: {to}\r\n"), body: String::new() }
    }

    fn options(dav: &str) -> Reply {
        Reply { status: "200 OK", headers: format!("DAV: {dav}\r\n"), body: String::new() }
    }

    fn authorization(request: &str) -> Option<&str> {
        request.lines().find_map(|l| l.split_once(':').filter(|(k, _)| k.eq_ignore_ascii_case("authorization")).map(|(_, v)| v.trim()))
    }

    fn basic() -> String {
        let pair = format!("sam@example.test:{PASSWORD}");
        format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(pair))
    }

    /// A self-signed certificate, base64 DER as stored for an account.
    fn self_signed() -> (rcgen::CertifiedKey, String) {
        let cert = rcgen::generate_simple_self_signed(vec!["calendar.stand-in.test".to_string()]).unwrap();
        let der = base64::engine::general_purpose::STANDARD.encode(cert.cert.der());
        (cert, der)
    }

    /// A TLS stand-in with a self-signed certificate: it answers each request that got past the
    /// handshake with the next reply, and records it. Returns its port, its certificate and
    /// the requests.
    async fn tls_server(replies: Vec<Reply>) -> (u16, String, Arc<Mutex<Vec<String>>>) {
        let (cert, der) = self_signed();
        let key = PrivateKeyDer::Pkcs8(cert.key_pair.serialize_der().into());
        let config = ServerConfig::builder_with_provider(Arc::new(ring::default_provider()))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![cert.cert.der().clone()], key)
            .unwrap();
        let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(config));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let record = seen.clone();
        tokio::spawn(async move {
            let mut replies = replies.into_iter();
            while let Ok((socket, _)) = listener.accept().await {
                let Ok(mut tls) = acceptor.accept(socket).await else { continue };
                let request = read_request(&mut tls).await;
                if request.is_empty() {
                    continue;
                }
                record.lock().unwrap().push(request);
                let Some(reply) = replies.next() else { return };
                let head = format!("HTTP/1.1 {}\r\nContent-Length: {}\r\n{}Connection: close\r\n\r\n", reply.status, reply.body.len(), reply.headers);
                let _ = tls.write_all(format!("{head}{}", reply.body).as_bytes()).await;
                let _ = tls.shutdown().await;
            }
        });
        (port, der, seen)
    }

    async fn read_request<S: AsyncRead + Unpin>(stream: &mut S) -> String {
        let mut buffer = vec![0u8; 8192];
        let mut request = String::new();
        loop {
            let n = stream.read(&mut buffer).await.unwrap_or(0);
            if n == 0 {
                return request;
            }
            request.push_str(&String::from_utf8_lossy(&buffer[..n]));
            if let Some((head, body)) = request.split_once("\r\n\r\n") {
                let length: usize = head
                    .lines()
                    .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse().unwrap()))
                    .unwrap_or(0);
                if body.len() >= length {
                    return request;
                }
            }
        }
    }

    fn seen(requests: &Arc<Mutex<Vec<String>>>) -> Vec<String> {
        requests.lock().unwrap().clone()
    }

    /// The well-known probe redirects within the domain, then asks for the password (401).
    fn discovery_replies(domain: &str) -> Vec<Reply> {
        vec![
            redirect(&format!("https://{domain}/dav/")),
            status("401 Unauthorized", ""),
            multi(PRINCIPAL_XML),
            multi(HOME_SET_XML),
        ]
    }

    #[tokio::test]
    async fn discovery_follows_well_known_to_the_calendar_home() {
        let (port, der, requests) = tls_server(discovery_replies("disc.test")).await;
        route("disc.test", port);
        let dav = discover("sam@Disc.Test", None, login(), Some(&mail("disc.test", &der))).await.unwrap();
        assert_eq!(dav.home(), "https://disc.test/dav/calendars/sam/");
        let requests = seen(&requests);
        let lines: Vec<&str> = requests.iter().map(|r| r.lines().next().unwrap()).collect();
        assert_eq!(
            lines,
            [
                "PROPFIND /.well-known/caldav HTTP/1.1",
                "PROPFIND /dav/ HTTP/1.1",
                "PROPFIND /dav/ HTTP/1.1",
                "PROPFIND /dav/principals/sam/ HTTP/1.1"
            ]
        );
        assert!(requests[2].contains("current-user-principal"));
        assert!(requests[3].contains("calendar-home-set"));
        for request in &requests[2..] {
            assert_eq!(authorization(request), Some(basic().as_str()));
            assert!(request.to_ascii_lowercase().contains("\r\ndepth: 0\r\n"), "{request}");
        }
    }

    #[tokio::test]
    async fn the_well_known_probe_carries_no_password() {
        let (port, der, requests) = tls_server(discovery_replies("probe.test")).await;
        route("probe.test", port);
        discover("sam@probe.test", None, login(), Some(&mail("probe.test", &der))).await.unwrap();
        let requests = seen(&requests);
        assert_eq!(requests.len(), 4);
        for probe in &requests[..2] {
            assert_eq!(authorization(probe), None, "{probe}");
            assert!(!probe.contains(&base64::engine::general_purpose::STANDARD.encode(format!("sam@example.test:{PASSWORD}"))));
        }
        assert_eq!(authorization(&requests[2]), Some(basic().as_str()));
    }

    #[tokio::test]
    async fn a_redirect_to_another_domain_needs_the_typed_address() {
        for elsewhere in ["https://dav.elsewhere.test/caldav/", "https://evilhome.test/caldav/", "https://home.test.elsewhere.test/"] {
            let (port, der, requests) = tls_server(vec![redirect(elsewhere)]).await;
            route("home.test", port);
            let error = discover("sam@home.test", None, login(), Some(&mail("home.test", &der))).await.err().unwrap();
            let to = Url::parse(elsewhere).unwrap();
            assert_eq!(error.0, format!("Your calendar server is at {}. Type it in the server field to use it.", host(&to)));
            let requests = seen(&requests);
            assert_eq!(requests.len(), 1, "nothing was asked of {elsewhere}");
            assert_eq!(authorization(&requests[0]), None);
            ROUTES.lock().unwrap().retain(|(h, _)| h != "home.test");
        }
        // A subdomain is followed. Its certificate is checked on its own: the mail server's
        // trusted one counts only for the mail host, so nothing is sent there.
        let (port, der, requests) = tls_server(vec![redirect("https://cal.sub.test/dav/")]).await;
        route("sub.test", port);
        route("cal.sub.test", port);
        let error = discover("sam@sub.test", None, login(), Some(&mail("sub.test", &der))).await.err().unwrap();
        assert!(error.0.starts_with("cal.sub.test's certificate was not accepted"), "{}", error.0);
        assert_eq!(seen(&requests).len(), 1);
        // Once the user types the server, it is used as given, and the domain is not asked.
        let (base, server) = serve(vec![multi(PRINCIPAL_XML), multi(HOME_SET_XML)]).await;
        let typed = format!("{base}/dav/");
        let dav = discover("sam@home.test", Some(&typed), login(), None).await.unwrap();
        assert_eq!(dav.home(), format!("{base}/dav/calendars/sam/"));
        let requests = server.await.unwrap();
        assert!(requests[0].starts_with("PROPFIND /dav/ "), "{}", requests[0]);
        assert_eq!(authorization(&requests[0]), Some(basic().as_str()));
    }

    #[tokio::test]
    async fn the_password_is_not_sent_past_a_refused_certificate() {
        let (port, _, requests) = tls_server(vec![multi(PRINCIPAL_XML)]).await;
        route("refuse.test", port);
        let (_, other) = self_signed();
        for mail_server in [None, Some(mail("refuse.test", &other))] {
            let result = discover("sam@refuse.test", Some("https://refuse.test/dav/"), login(), mail_server.as_ref()).await;
            let error = result.err().unwrap();
            assert_eq!(error.0, "refuse.test's certificate was not accepted, so nothing was sent to it.");
            assert!(!error.0.contains(PASSWORD));
        }
        // The handshake failed before any request: the server read no HTTP bytes at all.
        assert!(seen(&requests).is_empty());
    }

    #[tokio::test]
    async fn a_trusted_mail_certificate_counts_only_for_the_mail_host() {
        let (port, der, requests) = tls_server(vec![multi(PRINCIPAL_XML), multi(HOME_SET_XML)]).await;
        route("mail.trust.test", port);
        route("cal.trust.test", port);
        let trusted = mail("mail.trust.test", &der);
        let other_host = discover("sam@trust.test", Some("https://cal.trust.test/dav/"), login(), Some(&trusted)).await;
        assert!(other_host.err().unwrap().0.contains("certificate was not accepted"));
        assert!(seen(&requests).is_empty());
        let dav = discover("sam@trust.test", Some("MAIL.trust.test/dav/"), login(), Some(&trusted)).await.unwrap();
        assert_eq!(dav.home(), "https://mail.trust.test/dav/calendars/sam/");
        assert_eq!(seen(&requests).len(), 2);
        assert_eq!(authorization(&seen(&requests)[0]), Some(basic().as_str()));
    }

    #[tokio::test]
    async fn hrefs_on_another_host_are_refused() {
        let foreign = PRINCIPAL_XML.replace("<href>/dav/principals/sam/</href>", "<href>https://elsewhere.test/dav/principals/sam/</href>");
        let (base, server) = serve(vec![multi(&foreign)]).await;
        let error = discover("sam@example.test", Some(&format!("{base}/dav/")), login(), None).await.err().unwrap();
        assert!(error.0.contains("another server (elsewhere.test)"), "{}", error.0);
        assert_eq!(server.await.unwrap().len(), 1, "nothing went to the other host");
        // The same host on another port is another server too.
        let (base, _server) = serve(vec![multi(&PRINCIPAL_XML.replace("/dav/principals/sam/", "http://127.0.0.1:9/dav/principals/sam/"))]).await;
        assert!(discover("sam@example.test", Some(&format!("{base}/dav/")), login(), None).await.is_err());
        // A calendar, or an event, at another host.
        let listing = CALENDARS_XML.replace("<d:href>/dav/calendars/sam/work/</d:href>", "<d:href>https://elsewhere.test/work/</d:href>");
        let (base, _server) = serve(vec![multi(&listing), options("1, calendar-access")]).await;
        let dav = Dav::at(&format!("{base}/dav/calendars/sam/"), "sam@example.test", login(), None).unwrap();
        assert!(dav.calendars().await.err().unwrap().0.contains("elsewhere.test"));
        let events = EXPANDED.replace("<d:href>/dav/calendars/sam/work/trip.ics</d:href>", "<d:href>//elsewhere.test/trip.ics</d:href>");
        let (base, _server) = serve(vec![multi(&events)]).await;
        let dav = Dav::at(&format!("{base}/dav/calendars/sam/"), "sam@example.test", login(), None).unwrap();
        let window = Window::around(NOW);
        let error = dav.instances("/dav/calendars/sam/work/", window.from, window.to, None, None).await.err().unwrap();
        assert!(error.0.contains("elsewhere.test"), "{}", error.0);
        // A redirect within the server is followed with the password; one to another origin is not.
        let (base, server) = serve(vec![redirect("/dav/moved/"), multi(PRINCIPAL_XML), multi(HOME_SET_XML)]).await;
        discover("sam@example.test", Some(&format!("{base}/dav/")), login(), None).await.unwrap();
        let requests = server.await.unwrap();
        assert!(requests[1].starts_with("PROPFIND /dav/moved/ "), "{}", requests[1]);
        assert_eq!(authorization(&requests[1]), Some(basic().as_str()));
        let (base, server) = serve(vec![redirect("http://localhost:9/dav/")]).await;
        let error = discover("sam@example.test", Some(&format!("{base}/dav/")), login(), None).await.err().unwrap();
        assert!(error.0.contains("refused the request (301"), "{}", error.0);
        assert_eq!(server.await.unwrap().len(), 1);
        // An href handed in from outside is checked as well.
        let error = dav.instances("https://elsewhere.test/work/", window.from, window.to, None, None).await.err().unwrap();
        assert!(error.0.contains("elsewhere.test"), "{}", error.0);
    }

    #[test]
    fn every_line_before_the_tests_is_counted_by_the_size_check() {
        // scripts/check-engine.mjs counts a file's lines up to its first test-only line.
        let source = include_str!("caldav.rs");
        let first = source.find("#[cfg(test)]").unwrap();
        assert!(source[..first].contains("fn query("), "a test-only line sits inside the code");
    }

    #[tokio::test]
    async fn an_address_on_a_bare_top_level_domain_needs_the_typed_address() {
        let (port, der, requests) = tls_server(discovery_replies("ai")).await;
        route("ai", port);
        for address in ["sam@ai", "sam@.ai", "sam@ai.", "sam@a..ai"] {
            let error = discover(address, None, login(), Some(&mail("ai", &der))).await.err().unwrap();
            assert_eq!(error.0, "Type the calendar server's address in the server field.", "{address}");
        }
        assert!(seen(&requests).is_empty(), "the top-level domain was not asked");
    }

    #[tokio::test]
    async fn a_request_goes_only_to_the_calendar_server() {
        let (port, _, requests) = tls_server(vec![multi(PRINCIPAL_XML), status("204 No Content", "")]).await;
        route("elsewhere.guard.test", port);
        let (base, server) = serve(vec![]).await;
        let dav = Dav::at(&format!("{base}/dav/calendars/sam/"), "sam@example.test", login(), None).unwrap();
        let foreign = Url::parse("https://elsewhere.guard.test/dav/").unwrap();
        let error = dav.send(b"PROPFIND", &foreign, "0", PRINCIPAL.to_string()).await.err().unwrap();
        assert_eq!(error.0, "elsewhere.guard.test is not this account's calendar server.");
        let write = dav.request(Method::PUT, &foreign.join("x.ics").unwrap(), &[], "BEGIN:VCALENDAR".into(), false).await;
        assert_eq!(write.err().unwrap().0, "elsewhere.guard.test is not this account's calendar server.");
        let port_url = Url::parse(&format!("{base}/dav/")).unwrap();
        let other_port = Url::parse(&format!("http://127.0.0.1:{}/dav/", port_url.port().unwrap() + 1)).unwrap();
        assert!(dav.request(Method::DELETE, &other_port, &[], String::new(), false).await.is_err());
        assert!(seen(&requests).is_empty(), "nothing reached the other server");
        assert!(server.await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_request_carries_no_name_or_password_in_its_address() {
        let (base, server) = serve(vec![]).await;
        let dav = Dav::at(&format!("{base}/dav/calendars/sam/"), "sam@example.test", login(), None).unwrap();
        for login in ["x:y@", "x@", ":y@"] {
            let url = Url::parse(&base.replace("http://", &format!("http://{login}"))).unwrap().join("/dav/calendars/sam/work/x.ics").unwrap();
            let error = dav.request(Method::DELETE, &url, &[], String::new(), false).await.err().unwrap();
            assert_eq!(error.0, "An address with a name or password in it is not used.", "{login}");
            assert!(dav.on_server(url.as_str()).is_err(), "{login}");
        }
        assert!(server.await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn plain_http_only_to_this_computer() {
        for remote in ["http://cal.example.test/dav/", "cal.example.test:80/dav/ignored", "http://192.0.2.7/"] {
            let typed = if remote.contains("://") { remote.to_string() } else { format!("http://{remote}") };
            let error = discover("sam@example.test", Some(&typed), login(), None).await.err().unwrap();
            assert!(error.0.contains("only over https"), "{typed}: {}", error.0);
            assert!(Dav::at(&typed, "sam@example.test", login(), None).is_err());
        }
        for local in ["http://localhost:1/", "http://127.0.0.1:1/", "http://[::1]:1/", "https://cal.example.test/"] {
            assert!(Dav::at(local, "sam@example.test", login(), None).is_ok(), "{local}");
        }
        assert!(Dav::at("ftp://127.0.0.1/", "sam@example.test", login(), None).is_err());
        assert!(typed_url("https://sam:secret@cal.example.test/").is_err());
        // The well-known probe may not move to plain http either, even on its own domain.
        let (port, der, requests) = tls_server(vec![redirect("http://plain.test/dav/")]).await;
        route("plain.test", port);
        let error = discover("sam@plain.test", None, login(), Some(&mail("plain.test", &der))).await.err().unwrap();
        assert!(error.0.contains("only over https"), "{}", error.0);
        assert_eq!(seen(&requests).len(), 1);
    }

    #[tokio::test]
    async fn calendars_read_name_colour_marker_write_access_and_scheduling() {
        let (base, server) = serve(vec![multi(CALENDARS_XML), options("1, 2, access-control, calendar-access, calendar-auto-schedule")]).await;
        let dav = Dav::at(&format!("{base}/dav/calendars/sam/"), "sam@example.test", login(), None).unwrap();
        let calendars = dav.calendars().await.unwrap();
        let summary: Vec<(&str, &str, u8, bool, bool, Option<&str>)> = calendars
            .iter()
            .map(|(c, m)| (c.remote_id.as_str(), c.name.as_str(), c.color, c.read_only, c.can_invite, m.as_deref()))
            .collect();
        let holidays = "/dav/calendars/sam/holidays/";
        assert_eq!(
            summary,
            [
                ("/dav/calendars/sam/work/", "Work & Projects", 0, false, true, Some("ctag-work-1")),
                (holidays, "Holidays <Lantern> \u{e9}", colour_index(None, holidays), true, false, Some("http://example.test/ns/sync/42")),
            ]
        );
        let requests = server.await.unwrap();
        assert!(requests[0].starts_with("PROPFIND /dav/calendars/sam/ "));
        assert!(requests[0].to_ascii_lowercase().contains("\r\ndepth: 1\r\n"));
        assert!(requests[1].starts_with("OPTIONS /dav/calendars/sam/ "));
        assert_eq!(authorization(&requests[1]), Some(basic().as_str()));
        // Without scheduling, guests cannot be invited, though the calendar can be written.
        let (base, _server) = serve(vec![multi(CALENDARS_XML), options("1, 2, calendar-access")]).await;
        let dav = Dav::at(&format!("{base}/dav/calendars/sam/"), "sam@example.test", login(), None).unwrap();
        let work = &dav.calendars().await.unwrap()[0].0;
        assert!(!work.read_only);
        assert!(!work.can_invite);
    }

    async fn instances_of(reply: &str, marker: Option<&str>) -> (Instances, Vec<String>) {
        let (base, server) = serve(vec![multi(reply)]).await;
        let dav = Dav::at(&format!("{base}/dav/calendars/sam/"), "sam@example.test", login(), None).unwrap();
        let window = Window::around(NOW);
        let instances = dav.instances("/dav/calendars/sam/work/", window.from, window.to, marker, Some("ctag-work-1")).await.unwrap();
        (instances, server.await.unwrap())
    }

    fn seconds(text: &str) -> i64 {
        chrono::DateTime::parse_from_rfc3339(text).unwrap().timestamp()
    }

    #[tokio::test]
    async fn expanded_instances_become_utc_rows() {
        let (instances, requests) = instances_of(EXPANDED, None).await;
        let window = Window::around(NOW);
        let request = &requests[0];
        assert!(request.starts_with("REPORT /dav/calendars/sam/work/ "), "{request}");
        assert!(request.to_ascii_lowercase().contains("\r\ndepth: 1\r\n"));
        let (from, to) = (utc(window.from), utc(window.to));
        assert_eq!((from.as_str(), to.as_str()), ("20261015T000000Z", "20280118T000000Z"));
        assert!(request.contains(&format!(r#"<c:expand start="{from}" end="{to}"/>"#)), "{request}");
        assert!(request.contains(&format!(r#"<c:time-range start="{from}" end="{to}"/>"#)), "{request}");
        assert_eq!((instances.skipped, instances.not_expanded, instances.notice()), (0, false, None));
        let Fetched::Rows { rows, marker } = &instances.fetched else { panic!("rows expected") };
        assert_eq!(marker.as_deref(), Some(format!("{}|ctag-work-1", window.from).as_str()));
        let keys: Vec<&str> = rows.iter().map(|r| r.instance_key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "/dav/calendars/sam/work/planning.ics",
                "/dav/calendars/sam/work/trip.ics",
                "/dav/calendars/sam/work/standup.ics#20261214T100000Z",
                "/dav/calendars/sam/work/standup.ics#20261221T100000Z"
            ],
            "the cancelled instance is left out"
        );
        let planning = &rows[0];
        assert_eq!(planning.remote_id, "/dav/calendars/sam/work/planning.ics");
        assert_eq!((planning.start_utc, planning.end_utc), (Some(seconds("2026-12-15T09:00:00Z")), Some(seconds("2026-12-15T10:00:00Z"))));
        assert_eq!((planning.start_date.as_deref(), planning.zone.as_deref(), planning.series_id.as_deref()), (None, None, None));
        assert_eq!((planning.title.as_str(), planning.location.as_str(), planning.description.as_str()), ("Planning & review", "Room 4", "Bring the <draft>"));
        assert!(!planning.description_is_html);
        assert_eq!((planning.status.as_str(), planning.busy, planning.private), ("tentative", true, true));
        assert_eq!(planning.organizer, "lee@example.test");
        assert_eq!(planning.my_response, Some(EventResponse::Declined), "found case-insensitively");
        assert_eq!(planning.etag, "\"etag-planning\"");
        let people: Vec<(&str, &str, EventResponse, bool)> =
            planning.attendees.iter().map(|a| (a.address.as_str(), a.name.as_str(), a.response, a.organizer)).collect();
        assert_eq!(people, [("lee@example.test", "Lee", EventResponse::Accepted, true), ("Sam@Example.test", "Sam", EventResponse::Declined, false)]);
        assert_eq!((planning.video_url.as_deref(), planning.reminder_minutes), (None, None));
        let trip = &rows[1];
        assert_eq!((trip.start_date.as_deref(), trip.end_date.as_deref(), trip.start_utc), (Some("2026-12-19"), Some("2026-12-21"), None));
        assert_eq!((trip.busy, trip.status.as_str(), trip.my_response), (false, "confirmed", None));
        let moved = &rows[3];
        assert_eq!(moved.series_id.as_deref(), Some("standup-1"));
        assert_eq!(rows[2].series_id.as_deref(), Some("standup-1"));
        assert_eq!(moved.remote_id, "/dav/calendars/sam/work/standup.ics");
        assert_eq!(moved.start_utc, Some(seconds("2026-12-21T11:00:00Z")));
        assert_eq!(moved.title, "Standup (moved)");
    }

    #[tokio::test]
    async fn an_unchanged_calendar_is_not_asked_again() {
        let window = Window::around(NOW);
        let (base, _server) = serve(vec![]).await;
        let dav = Dav::at(&format!("{base}/dav/calendars/sam/"), "sam@example.test", login(), None).unwrap();
        let marker = format!("{}|ctag-work-1", window.from);
        let same = dav.instances("/dav/calendars/sam/work/", window.from, window.to, Some(&marker), Some("ctag-work-1")).await.unwrap();
        assert!(matches!(same.fetched, Fetched::Unchanged));
        // A new ctag, or a window that moved, is asked for again.
        let (moved, requests) = instances_of(EXPANDED, Some(&format!("{}|ctag-work-1", window.from - 86_400))).await;
        assert!(matches!(moved.fetched, Fetched::Rows { .. }));
        assert_eq!(requests.len(), 1);
        let (changed, _) = instances_of(EXPANDED, Some(&format!("{}|ctag-work-0", window.from))).await;
        assert_eq!(changed.rows().len(), 4);
    }

    #[tokio::test]
    async fn a_server_that_does_not_expand_keeps_single_events_and_says_so() {
        let (instances, _) = instances_of(NOT_EXPANDED_XML, None).await;
        let titles: Vec<&str> = instances.rows().iter().map(|r| r.title.as_str()).collect();
        assert_eq!(titles, ["Dentist"], "a time zone's own rules do not count as a repeat");
        assert!(instances.not_expanded);
        assert_eq!(instances.skipped, 0);
        assert_eq!(instances.notice().as_deref(), Some(NOT_EXPANDED));
        assert_eq!(NOT_EXPANDED, "This calendar server does not expand repeating events; they are not shown.");
    }

    #[tokio::test]
    async fn one_unreadable_event_is_skipped_and_counted() {
        let (instances, _) = instances_of(UNREADABLE, None).await;
        let titles: Vec<&str> = instances.rows().iter().map(|r| r.title.as_str()).collect();
        assert_eq!(titles, ["Fine"]);
        assert_eq!(instances.skipped, 2, "the object without a start and the local time");
        assert!(!instances.not_expanded);
        let notice = instances.notice().unwrap();
        assert_eq!(notice, "2 events could not be read and are not shown.");
        assert!(!notice.contains("broken") && !notice.contains("No start"), "no event content in the status");
    }
}
