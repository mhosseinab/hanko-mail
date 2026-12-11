//! One pending browser sign-in, owned by the dialog that started it.
//!
//! Cancellation is acknowledged only before persistence starts. Old dialogs cannot
//! cancel newer attempts, and dropping an attempt always releases its slot.

use std::{
    collections::HashMap,
    fmt::Debug,
    sync::Mutex,
    time::{Duration, Instant},
};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::oneshot;

use crate::error::{Error, Result};
use crate::imap::{self, Session};
use crate::model::{AccountSettings, ImapSettings, Provider, Secret, Security, ServerSettings};
use crate::{db, sessions::save_password, state::AppState};

/// Some providers accept AUTHENTICATE before reporting that no mailbox is available.
/// Prove read-only mailbox access before saving the account or its refresh token.
pub async fn check_mailbox<T: AsyncRead + AsyncWrite + Unpin + Debug + Send>(
    session: &mut async_imap::Session<T>,
) -> Result<()> {
    tokio::time::timeout(Duration::from_secs(20), session.examine("INBOX"))
        .await
        .map_err(|_| Error("Checking access to the inbox timed out. Try again.".into()))??;
    Ok(())
}

/// True when the name Microsoft signed the user in with shows that the mailbox is not the
/// one at the typed address. Microsoft reports the account's main name, never the alias that
/// was typed, so the two differ honestly in one case: an account whose main name is an address
/// from elsewhere (say Gmail), with its Outlook address as an alias. An account whose main
/// name is itself an Outlook address has its mailbox there.
pub(crate) fn other_mailbox(typed: &str, signed_in: &str) -> bool {
    let domain = |address: &str| address.rsplit('@').next().unwrap_or("").to_lowercase();
    let microsoft = |domain: &str| {
        let labels: Vec<&str> = domain.split('.').collect();
        let country = |l: &str| l.len() == 2 && l.bytes().all(|b| b.is_ascii_lowercase());
        domain == "msn.com"
            || matches!(labels.as_slice(), [name, rest @ ..] if ["outlook", "hotmail", "live"].contains(name)
                && match rest { [one] => *one == "com" || country(one), [a, b] => ["com", "co"].contains(a) && country(b), _ => false })
    };
    !typed.eq_ignore_ascii_case(signed_in)
        && (microsoft(&domain(signed_in)) || !microsoft(&domain(typed)))
}

/// The incoming and outgoing servers a provider's accounts use, logged in as `user`.
pub(crate) fn provider_servers(provider: Provider, user: &str) -> (ServerSettings, ServerSettings) {
    let server = |host: &str, port: u16, security: Security| ServerSettings {
        host: host.into(),
        port,
        security,
        username: user.to_string(),
    };
    match provider {
        Provider::Google => (
            server("imap.gmail.com", 993, Security::Tls),
            server("smtp.gmail.com", 465, Security::Tls),
        ),
        Provider::Microsoft => (
            server("outlook.office365.com", 993, Security::Tls),
            server("smtp.office365.com", 587, Security::Starttls),
        ),
    }
}

/// Open the mailbox with the new access token, which proves access before anything is saved.
pub(crate) async fn open_mailbox(
    provider: Provider,
    imap: &ImapSettings,
    access_token: &str,
    user: &str,
) -> Result<Session> {
    let connect = async {
        let mut session =
            imap::connect_with(imap, &Secret::OAuthToken(access_token.to_string())).await?;
        check_mailbox(&mut session).await?;
        Ok::<_, Error>(session)
    };
    connect.await.map_err(|e| match provider {
        Provider::Microsoft if e.0.contains("not connected") => Error(format!(
            "Microsoft signed you in as {user}, but its mail server would not open a mailbox for that name. The account may have no Outlook mailbox, or IMAP may be switched off in Outlook's settings. ({})",
            e.0
        )),
        _ => e,
    })
}

/// Save the account before its token: a token in the keyring without an account would stay
/// there unseen. Returns the new account's id.
pub(crate) async fn save_oauth_account(
    state: &AppState,
    address: &str,
    display_name: &str,
    settings: &AccountSettings,
    refresh: String,
) -> Result<i64> {
    let id = db::insert_account(
        &state.conn(),
        address,
        display_name,
        settings.stored_kind(),
        settings,
    )?;
    if let Err(e) = save_password(address.to_string(), refresh).await {
        let _ = db::delete_account(&state.conn(), id);
        return Err(e);
    }
    Ok(id)
}

#[derive(Default)]
pub struct SignIns(Mutex<SignInState>);

const MAX_EARLY_CANCELLATIONS: usize = 256;
/// A queued sign-in command starts within moments of its cancellation. An early cancellation
/// still unclaimed after this long belongs to an attempt that already ended, and is dropped.
const EARLY_CANCELLATION_LIFETIME: Duration = Duration::from_secs(10 * 60);

#[derive(Default)]
struct SignInState {
    pending: Option<Pending>,
    /// A sync cancellation command can run before its queued async sign-in command.
    /// Keep that cancellation until the corresponding command tries to register, or until
    /// it expires: a late cancel for an attempt that already ended is never claimed.
    cancelled_before_start: HashMap<String, Instant>,
}

struct Pending {
    id: String,
    phase: Phase,
    cancel: Option<oneshot::Sender<()>>,
}

#[derive(PartialEq)]
enum Phase {
    Waiting,
    Cancelled,
    Saving,
}

pub struct Attempt<'a> {
    owner: &'a SignIns,
    id: String,
    cancel: oneshot::Receiver<()>,
}

impl SignIns {
    pub fn begin(&self, id: String) -> Result<Attempt<'_>> {
        check_request_id(&id)?;
        let mut state = self.0.lock().unwrap();
        state.forget_expired(Instant::now());
        if state.cancelled_before_start.remove(&id).is_some() {
            return Err(Error("Sign-in was cancelled.".into()));
        }
        if state.pending.is_some() {
            return Err(Error(
                "A browser sign-in is already in progress. Finish or cancel it first.".into(),
            ));
        }
        let (send, receive) = oneshot::channel();
        state.pending = Some(Pending {
            id: id.clone(),
            phase: Phase::Waiting,
            cancel: Some(send),
        });
        Ok(Attempt {
            owner: self,
            id,
            cancel: receive,
        })
    }

    pub fn cancel(&self, id: &str) -> Result<()> {
        check_request_id(id)?;
        let mut state = self.0.lock().unwrap();
        let now = Instant::now();
        state.forget_expired(now);
        let Some(pending) = state.pending.as_mut().filter(|pending| pending.id == id) else {
            // Do not evict an acknowledged cancellation before it expires: a delayed command
            // with that ID must still fail. Each frontend attempt uses a fresh random ID.
            if !state.cancelled_before_start.contains_key(id)
                && state.cancelled_before_start.len() >= MAX_EARLY_CANCELLATIONS
            {
                return Err(Error(
                    "Could not cancel sign-in. Please wait for the pending request and try again."
                        .into(),
                ));
            }
            state.cancelled_before_start.insert(id.into(), now);
            return Ok(());
        };
        if pending.phase == Phase::Saving {
            return Err(Error(
                "Sign-in is finishing. Please wait for the account to be added.".into(),
            ));
        }
        pending.phase = Phase::Cancelled;
        if let Some(cancel) = pending.cancel.take() {
            let _ = cancel.send(());
        }
        Ok(())
    }
}

impl SignInState {
    fn forget_expired(&mut self, now: Instant) {
        self.cancelled_before_start
            .retain(|_, at| now.saturating_duration_since(*at) < EARLY_CANCELLATION_LIFETIME);
    }
}

fn check_request_id(id: &str) -> Result<()> {
    if id.is_empty()
        || id.len() > 128
        || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        return Err(Error(
            "Invalid sign-in request. Close this dialog and try again.".into(),
        ));
    }
    Ok(())
}

impl Attempt<'_> {
    pub async fn cancelled(&mut self) {
        let _ = (&mut self.cancel).await;
    }

    /// The final cancellation check, immediately before saving account credentials.
    pub fn start_saving(&self) -> Result<()> {
        let mut state = self.owner.0.lock().unwrap();
        let pending = state
            .pending
            .as_mut()
            .filter(|pending| pending.id == self.id)
            .ok_or(Error("Sign-in was cancelled.".into()))?;
        if pending.phase != Phase::Waiting {
            return Err(Error("Sign-in was cancelled.".into()));
        }
        pending.phase = Phase::Saving;
        Ok(())
    }
}

impl Drop for Attempt<'_> {
    fn drop(&mut self) {
        let mut state = self.owner.0.lock().unwrap();
        if state
            .pending
            .as_ref()
            .is_some_and(|pending| pending.id == self.id)
        {
            state.pending = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn mailbox_server(
        reply: Option<&'static str>,
    ) -> (
        async_imap::Session<tokio::io::DuplexStream>,
        tokio::task::JoinHandle<()>,
    ) {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        let (client, server) = tokio::io::duplex(8192);
        let task = tokio::spawn(async move {
            let mut server = BufReader::new(server);
            server
                .get_mut()
                .write_all(b"* OK mock mailbox\r\n")
                .await
                .unwrap();
            let mut command = String::new();
            server.read_line(&mut command).await.unwrap();
            let tag = command.split_whitespace().next().unwrap();
            server
                .get_mut()
                .write_all(format!("{tag} OK authenticated\r\n").as_bytes())
                .await
                .unwrap();
            command.clear();
            server.read_line(&mut command).await.unwrap();
            assert!(
                command.contains(" EXAMINE \"INBOX\""),
                "mailbox check must be read-only: {command}"
            );
            let tag = command.split_whitespace().next().unwrap();
            match reply {
                Some(reply) => server
                    .get_mut()
                    .write_all(format!("{tag} {reply}\r\n").as_bytes())
                    .await
                    .unwrap(),
                None => std::future::pending().await,
            }
        });
        let mut client = async_imap::Client::new(client);
        client.read_response().await.unwrap().unwrap();
        let session = client
            .login("mailbox@example.com", "test-password")
            .await
            .unwrap();
        (session, task)
    }

    #[tokio::test]
    async fn mailbox_is_checked_without_changing_messages() {
        let (mut session, server) = mailbox_server(Some("OK [READ-ONLY] inbox opened")).await;
        check_mailbox(&mut session).await.unwrap();
        server.await.unwrap();
    }

    #[tokio::test]
    async fn authentication_without_a_mailbox_is_rejected() {
        let (mut session, server) =
            mailbox_server(Some("NO User is authenticated but not connected")).await;
        assert!(check_mailbox(&mut session)
            .await
            .unwrap_err()
            .0
            .contains("not connected"));
        server.await.unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn a_mailbox_that_never_opens_times_out() {
        let (mut session, server) = mailbox_server(None).await;
        assert!(check_mailbox(&mut session)
            .await
            .unwrap_err()
            .0
            .contains("timed out"));
        server.abort();
    }

    #[test]
    fn cancellation_before_registration_prevents_a_delayed_sign_in() {
        let sign_ins = SignIns::default();
        sign_ins.cancel("queued-request").unwrap();
        assert!(sign_ins.begin("queued-request".into()).is_err());
        assert!(sign_ins.begin("new-request".into()).is_ok());
    }

    #[test]
    fn cancellation_storage_is_bounded_without_forgetting_acknowledged_cancellations() {
        let sign_ins = SignIns::default();
        for id in 0..MAX_EARLY_CANCELLATIONS {
            sign_ins.cancel(&format!("queued-{id}")).unwrap();
        }
        assert!(sign_ins.cancel("one-too-many").is_err());
        assert!(sign_ins.begin("queued-0".into()).is_err());
        sign_ins.cancel("one-too-many").unwrap();
        assert!(sign_ins.begin("one-too-many".into()).is_err());
    }

    #[test]
    fn late_cancellations_for_ended_attempts_expire() {
        let sign_ins = SignIns::default();
        for id in 0..MAX_EARLY_CANCELLATIONS {
            sign_ins.cancel(&format!("ended-{id}")).unwrap();
        }
        assert!(sign_ins.cancel("current").is_err());
        // Age every stored cancellation past its lifetime.
        let long_ago = Instant::now()
            .checked_sub(EARLY_CANCELLATION_LIFETIME)
            .expect("monotonic clock has run long enough");
        sign_ins
            .0
            .lock()
            .unwrap()
            .cancelled_before_start
            .values_mut()
            .for_each(|at| *at = long_ago);
        sign_ins.cancel("current").unwrap();
        assert_eq!(sign_ins.0.lock().unwrap().cancelled_before_start.len(), 1);
        assert!(
            sign_ins.begin("ended-0".into()).is_ok(),
            "an expired cancellation no longer applies"
        );
    }

    #[tokio::test]
    async fn cancellation_wakes_the_attempt_and_prevents_saving() {
        let sign_ins = SignIns::default();
        let mut attempt = sign_ins.begin("first".into()).unwrap();
        sign_ins.cancel("first").unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(1), attempt.cancelled())
            .await
            .unwrap();
        assert!(attempt.start_saving().is_err());
        assert!(sign_ins.begin("second".into()).is_err());
        drop(attempt);
        assert!(sign_ins.begin("second".into()).is_ok());
    }

    #[test]
    fn a_stale_dialog_cannot_cancel_a_new_attempt() {
        let sign_ins = SignIns::default();
        drop(sign_ins.begin("old".into()).unwrap());
        let attempt = sign_ins.begin("new".into()).unwrap();
        sign_ins.cancel("old").unwrap();
        attempt.start_saving().unwrap();
    }

    #[test]
    fn cancellation_cannot_claim_success_after_saving_starts() {
        let sign_ins = SignIns::default();
        let attempt = sign_ins.begin("first".into()).unwrap();
        attempt.start_saving().unwrap();
        assert!(sign_ins.cancel("first").is_err());
        assert!(sign_ins.begin("second".into()).is_err());
        drop(attempt);
        sign_ins.cancel("first").unwrap();
        assert!(sign_ins.begin("second".into()).is_ok());
    }

    #[test]
    fn only_one_attempt_can_own_the_browser_flow() {
        let sign_ins = SignIns::default();
        for id in ["", "contains whitespace", "<untrusted>"] {
            assert!(sign_ins.begin(id.into()).is_err());
        }
        let attempt = sign_ins.begin("first".into()).unwrap();
        assert!(sign_ins.begin("first".into()).is_err());
        assert!(sign_ins.begin("second".into()).is_err());
        drop(attempt);
        assert!(sign_ins.begin("second".into()).is_ok());
    }

    #[test]
    fn signing_in_to_another_microsoft_account_is_noticed() {
        use super::other_mailbox;
        assert!(!other_mailbox("katy@outlook.com", "Katy@Outlook.com"));
        // The account's main name is a Gmail address; the Outlook address is its alias.
        assert!(!other_mailbox("katy@outlook.com", "katy.k@gmail.com"));
        assert!(!other_mailbox("katy@hotmail.co.uk", "katy@example.org"));
        assert!(other_mailbox("katy@outlook.com", "tom@outlook.com"));
        assert!(other_mailbox("katy@outlook.com", "tom@hotmail.co.uk"));
        assert!(other_mailbox("katy@example.org", "tom@example.org"));
        assert!(other_mailbox("katy@example.org", "tom@gmail.com"));
        assert!(other_mailbox("katy@outlook.evil.example", "tom@gmail.com"));
    }

    #[test]
    fn microsoft_mailboxes_are_told_apart_by_domain() {
        use super::other_mailbox;
        // Every Microsoft spelling: the bare names, a country, and the two-label forms.
        for domain in [
            "msn.com",
            "outlook.com",
            "hotmail.com",
            "live.com",
            "outlook.fr",
            "live.nl",
            "hotmail.co.uk",
            "outlook.com.au",
            "OUTLOOK.COM",
        ] {
            // Signed in with a Microsoft address, so a different typed one is another mailbox.
            assert!(
                other_mailbox("katy@example.org", &format!("tom@{domain}")),
                "{domain}"
            );
        }
        // Not Microsoft: wrong label, wrong country shape, too many labels.
        for domain in [
            "outlook.org.uk",
            "outlook.com.aus",
            "outlook.eng",
            "outlook.c.uk",
            "mail.outlook.com",
            "outlook",
            "msn.org",
            "example.com",
        ] {
            // Typed address from Microsoft, signed in from elsewhere: the alias case.
            assert!(
                !other_mailbox("katy@outlook.com", &format!("tom@{domain}")),
                "{domain}"
            );
        }
        // An address without a domain part is its own domain.
        assert!(other_mailbox("katy", "tom"));
        assert!(!other_mailbox("katy", "KATY"));
    }
}
