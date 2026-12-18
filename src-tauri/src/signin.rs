//! One pending browser sign-in, owned by the dialog that started it.
//!
//! Cancellation is acknowledged only before persistence starts. Old dialogs cannot
//! cancel newer attempts, and dropping an attempt always releases its slot.

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};
use tokio::sync::oneshot;

use crate::error::{Error, Result};
use crate::imap::{self, LoginFailure, Session};
use crate::model::{
    Account, AccountSettings, ImapSettings, Provider, Secret, Security, ServerSettings,
};
use crate::{db, sessions::save_password, state::AppState};

/// The account's address and the name its mail server knows it by, from the provider's
/// validated identity. A new account (`typed` none) takes both from it. A reconnect keeps its
/// address and must sign in to the same mailbox. Microsoft's main name can be an address from
/// elsewhere, with the Outlook address as its alias: that name is the login, the alias the address.
pub(crate) fn signed_in_mailbox(
    provider: Provider,
    typed: Option<&str>,
    signed_in: Option<&str>,
) -> Result<(String, String)> {
    let name = match provider {
        Provider::Google => "Google",
        Provider::Microsoft => "Microsoft",
    };
    match (typed, signed_in) {
        (None, Some(user)) => Ok((user.to_string(), user.to_string())),
        (None, None) if provider == Provider::Microsoft => Err(Error("Microsoft did not say which address this account has. Enter its Outlook address and continue.".into())),
        (None, None) => Err(Error("Google did not say which account you signed in with. Nothing was added. Try again.".into())),
        (Some(typed), None) => Ok((typed.to_string(), typed.to_string())),
        (Some(typed), Some(user)) => {
            let other = match provider {
                Provider::Google => !typed.eq_ignore_ascii_case(user),
                Provider::Microsoft => other_mailbox(typed, user),
            };
            if other {
                return Err(Error(format!(
                    "You signed in to {name} as {user}, not as {typed}. Nothing was changed. Choose {typed} in the browser."
                )));
            }
            Ok((typed.to_string(), user.to_string()))
        }
    }
}

/// True when the name Microsoft signed the user in with shows that the mailbox is not the
/// one at the typed address. Microsoft reports the account's main name, never the alias that
/// was typed, so the two differ honestly in one case: an account whose main name is an address
/// from elsewhere (say Gmail), with its Outlook address as an alias. An account whose main
/// name is itself an Outlook address has its mailbox there.
pub(crate) fn other_mailbox(typed: &str, signed_in: &str) -> bool {
    !typed.eq_ignore_ascii_case(signed_in)
        && (microsoft_address(signed_in) || !microsoft_address(typed))
}

/// An address on one of Microsoft's own mail domains (outlook, hotmail, live, msn).
fn microsoft_address(address: &str) -> bool {
    let domain = address.rsplit('@').next().unwrap_or("").to_lowercase();
    let labels: Vec<&str> = domain.split('.').collect();
    let country = |l: &str| l.len() == 2 && l.bytes().all(|b| b.is_ascii_lowercase());
    domain == "msn.com"
        || matches!(labels.as_slice(), [name, rest @ ..] if ["outlook", "hotmail", "live"].contains(name)
            && match rest { [one] => *one == "com" || country(one), [a, b] => ["com", "co"].contains(a) && country(b), _ => false })
}

/// The set-up screen looks for this sentence and asks for the Outlook address (src/state/setup.ts).
pub(crate) const OUTLOOK_ADDRESS_NEEDED: &str = "This Microsoft account signs in with an address that is not its Outlook mailbox. Enter its Outlook address and continue.";

/// A personal Microsoft account signed in under an address from elsewhere has its mailbox at an
/// Outlook alias the provider does not name. Without a typed address, it must be asked for.
pub(crate) fn mailbox_address_known(
    provider: Provider,
    typed: Option<&str>,
    personal: bool,
    user: &str,
) -> Result<()> {
    if provider == Provider::Microsoft && typed.is_none() && personal && !microsoft_address(user) {
        return Err(Error(OUTLOOK_ADDRESS_NEEDED.into()));
    }
    Ok(())
}

/// The account a sign-in for `address` reconnects, if any. Only a typed address (a reconnect,
/// or a second try with the Outlook address) may reach an added account, and only when it signs
/// in to the same mailbox as before.
pub(crate) fn sign_in_target(
    accounts: &[Account],
    address: &str,
    typed: bool,
    user: &str,
) -> Result<Option<i64>> {
    let Some(account) = accounts.iter().find(|a| a.address.eq_ignore_ascii_case(address)) else {
        return Ok(None);
    };
    let login = account.imap.as_ref().map_or("", |s| s.username.as_str());
    if !typed || !account.oauth {
        return Err(Error("That account is already added.".into()));
    }
    if !login.eq_ignore_ascii_case(user) {
        return Err(Error(format!(
            "{address} signs in as {login}, but you signed in as {user}. Nothing was changed."
        )));
    }
    Ok(Some(account.id))
}

fn target_before_save(
    accounts: &[Account], address: &str, typed: bool, user: &str, reconnect_id: Option<i64>,
) -> Result<Option<i64>> {
    let target = sign_in_target(accounts, address, typed, user)?;
    if reconnect_id.is_some() && target != reconnect_id {
        return Err(Error("This account was removed. Nothing was changed.".into()));
    }
    Ok(target)
}

/// The incoming and outgoing servers a provider's accounts use, logged in as `user`.
pub(crate) fn provider_servers(provider: Provider, user: &str) -> (ServerSettings, ServerSettings) {
    let server = |host: &str, port: u16, security: Security| ServerSettings {
        host: host.into(),
        port,
        security,
        username: user.to_string(),
        trusted_certificate: None,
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

async fn verify_inbox(
    session: &mut async_imap::Session<impl imap::IoStream>,
) -> std::result::Result<(), LoginFailure> {
    use async_imap::error::Error as ImapError;
    // examine() can return a partial mailbox on EOF. Require the tagged OK.
    let check = session.run_command_and_check_ok("EXAMINE \"INBOX\"");
    match tokio::time::timeout(Duration::from_secs(20), check).await {
        Err(_) => Err(LoginFailure::InboxTimeout),
        Ok(Err(ImapError::No(reply))) if reply.contains("not connected") => Err(LoginFailure::NoMailbox),
        Ok(result) => result.map_err(LoginFailure::from),
    }
}

/// Open the mailbox with the new access token, which proves access before anything is saved.
pub(crate) async fn open_mailbox(
    provider: Provider,
    imap: &ImapSettings,
    access_token: &str,
    user: &str,
) -> Result<Session> {
    let secret = Secret::OAuthToken(access_token.to_string());
    imap::retry_login(&secret, || async {
        let mut session = imap::connect_once(imap, &secret).await?;
        verify_inbox(&mut session).await?;
        Ok(session)
    }).await.map_err(|failure| match failure {
        LoginFailure::NoMailbox if provider == Provider::Microsoft => Error(format!(
            "Microsoft signed you in as {user}, but its mail server would not open a mailbox for that name. The account may have no Outlook mailbox, or IMAP may be switched off in Outlook's settings."
        )),
        _ => failure.into(),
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
    let (new, name, kept) = (address.to_string(), display_name.to_string(), settings.clone());
    let id = state
        .write(move |conn| db::insert_account(conn, &new, &name, kept.stored_kind(), &kept))
        .await?;
    if let Err(e) = save_password(address.to_string(), refresh).await {
        let _ = state.write(move |conn| db::delete_account(conn, id)).await;
        return Err(e);
    }
    Ok(id)
}

/// Save a browser sign-in under the credentials lock: a new account, or the fresh refresh and
/// access tokens of the added account it reconnects. True when it reconnected.
pub(crate) async fn save_signed_in(
    state: &AppState,
    (typed, reconnect_id): (bool, Option<i64>),
    address: String,
    display_name: Option<String>,
    tokens: crate::oauth::Tokens,
    refresh: String,
    settings: AccountSettings,
) -> Result<(Account, bool)> {
    // Looked up only now: the account may have been added or removed during the browser wait.
    let accounts = state.read(db::list_accounts).await?;
    let user = settings.imap.as_ref().map_or("", |s| s.username.as_str());
    let target = target_before_save(&accounts, &address, typed, user, reconnect_id)?;
    let (account, reconnect) = match accounts.into_iter().find(|a| Some(a.id) == target) {
        Some(mut account) => {
            save_password(account.address.clone(), refresh).await?;
            // An account added before its sign-in gave a name takes it now.
            let name = display_name
                .or_else(|| tokens.signed_in_name())
                .unwrap_or_default();
            let id = account.id;
            state.cache_browser_sign_in(id, tokens);
            if state.write(move |conn| db::fill_sender_name(conn, id, &name)).await? {
                account = state
                    .read(db::list_accounts)
                    .await?
                    .into_iter()
                    .find(|a| a.id == account.id)
                    .unwrap_or(account);
            }
            (account, true)
        }
        None => {
            let name = display_name
                .map(|n| n.trim().to_string())
                .filter(|n| !n.is_empty());
            let name = name.or_else(|| tokens.signed_in_name()).unwrap_or_default();
            let id = save_oauth_account(state, &address, &name, &settings, refresh).await?;
            state.cache_browser_sign_in(id, tokens);
            let account = Account {
                id,
                name: db::default_account_name(settings.kind(), &address, &name),
                address,
                display_name: name,
                kind: settings.kind().into(),
                auth_server: None,
                oauth: true,
                imap: settings.imap,
                smtp: settings.smtp,
            };
            (account, false)
        }
    };
    Ok((account, reconnect))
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

    async fn check_mailbox(session: &mut async_imap::Session<impl imap::IoStream>) -> Result<()> {
        verify_inbox(session).await.map_err(Error::from)
    }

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
    fn a_new_sign_in_takes_its_address_from_the_provider() {
        use super::signed_in_mailbox;
        for provider in [Provider::Google, Provider::Microsoft] {
            assert_eq!(
                signed_in_mailbox(provider, None, Some("katy@gmail.com")).unwrap(),
                ("katy@gmail.com".to_string(), "katy@gmail.com".to_string())
            );
            assert!(signed_in_mailbox(provider, None, None).is_err());
        }
    }

    // A passkey sign-in can leave Microsoft's answer without an address: the address is asked
    // for, and the mailbox check proves it.
    #[test]
    fn a_microsoft_sign_in_without_an_address_asks_for_it() {
        use super::{signed_in_mailbox, OUTLOOK_ADDRESS_NEEDED};
        let error = signed_in_mailbox(Provider::Microsoft, None, None).unwrap_err();
        assert!(error.0.contains("Enter its Outlook address"), "{}", error.0);
        assert_ne!(error.0, OUTLOOK_ADDRESS_NEEDED);
    }

    #[test]
    fn a_reconnect_must_sign_in_to_the_same_mailbox() {
        use super::signed_in_mailbox;
        let same = signed_in_mailbox(
            Provider::Google,
            Some("katy@gmail.com"),
            Some("katy@gmail.com"),
        );
        assert_eq!(same.unwrap().0, "katy@gmail.com");
        assert!(signed_in_mailbox(
            Provider::Google,
            Some("katy@gmail.com"),
            Some("tom@gmail.com")
        )
        .is_err());
        // Microsoft's main name may be an address from elsewhere; the mailbox stays the typed alias.
        assert_eq!(
            signed_in_mailbox(
                Provider::Microsoft,
                Some("katy@outlook.com"),
                Some("katy.k@gmail.com")
            )
            .unwrap(),
            (
                "katy@outlook.com".to_string(),
                "katy.k@gmail.com".to_string()
            )
        );
        assert!(signed_in_mailbox(
            Provider::Microsoft,
            Some("katy@outlook.com"),
            Some("tom@outlook.com")
        )
        .is_err());
        // Without an identity, the typed address is the login, as before.
        assert_eq!(
            signed_in_mailbox(Provider::Microsoft, Some("katy@outlook.com"), None)
                .unwrap()
                .1,
            "katy@outlook.com"
        );
    }

    #[test]
    fn a_personal_microsoft_account_named_elsewhere_must_give_its_outlook_address() {
        let known = |provider, typed, personal, user| {
            mailbox_address_known(provider, typed, personal, user)
        };
        let err = known(Provider::Microsoft, None, true, "katy.k@gmail.com").unwrap_err();
        assert_eq!(err.0, OUTLOOK_ADDRESS_NEEDED);
        // The same sentence the set-up screen looks for (src/state/setup.ts).
        assert!(OUTLOOK_ADDRESS_NEEDED.contains("Enter its Outlook address"));
        assert!(known(Provider::Microsoft, None, true, "katy@outlook.com").is_ok());
        assert!(known(Provider::Microsoft, None, true, "katy@hotmail.co.uk").is_ok());
        // A work or school account on its own domain has its mailbox there.
        assert!(known(Provider::Microsoft, None, false, "katy@contoso.com").is_ok());
        // Typed on the second try: the alias, or the sign-in name itself for a custom domain.
        assert!(known(
            Provider::Microsoft,
            Some("katy@outlook.com"),
            true,
            "katy.k@gmail.com"
        )
        .is_ok());
        assert!(known(
            Provider::Microsoft,
            Some("katy@katy.dev"),
            true,
            "katy@katy.dev"
        )
        .is_ok());
        assert!(signed_in_mailbox(
            Provider::Microsoft,
            Some("katy@katy.dev"),
            Some("katy@katy.dev")
        )
        .is_ok());
        assert!(known(Provider::Google, None, false, "katy@gmail.com").is_ok());
    }

    fn added(id: i64, address: &str, login: &str, oauth: bool) -> Account {
        let (imap, smtp) = provider_servers(Provider::Microsoft, login);
        Account {
            id,
            address: address.into(),
            name: "Outlook".into(),
            display_name: "Katy".into(),
            kind: "outlook".into(),
            auth_server: None,
            oauth,
            imap: Some(imap),
            smtp: Some(smtp),
        }
    }

    #[test]
    fn late_browser_reconnect_cannot_create_or_retarget_an_account() {
        let address = "katy@outlook.com";
        let target = |accounts: &[Account]| target_before_save(accounts, address, true, address, Some(7));
        assert_eq!(target(&[added(7, address, address, true)]).unwrap(), Some(7));
        assert!(target(&[]).is_err(), "a reconnect would recreate a removed account");
        assert!(target(&[added(8, address, address, true)]).is_err());
        assert_eq!(target_before_save(&[], address, true, address, None).unwrap(), None);
    }

    #[test]
    fn a_typed_address_of_an_added_account_reconnects_it() {
        let accounts = [added(7, "katy@outlook.com", "katy.k@gmail.com", true)];
        let target = |address, typed, user| sign_in_target(&accounts, address, typed, user);
        assert_eq!(
            target("tom@outlook.com", false, "tom@outlook.com").unwrap(),
            None
        );
        assert_eq!(
            target("tom@outlook.com", true, "tom@outlook.com").unwrap(),
            None
        );
        assert_eq!(
            target("katy@outlook.com", true, "katy.k@gmail.com").unwrap(),
            Some(7)
        );
        assert_eq!(
            target("Katy@Outlook.com", true, "Katy.K@Gmail.com").unwrap(),
            Some(7)
        );
        // A new sign-in never takes over an account that is already there.
        assert_eq!(
            target("katy@outlook.com", false, "katy@outlook.com")
                .unwrap_err()
                .0,
            "That account is already added."
        );
        // A different login must not attach another mailbox to this account's mail.
        assert!(target("katy@outlook.com", true, "stranger@gmail.com").is_err());
        let password = [added(8, "katy@outlook.com", "katy@outlook.com", false)];
        assert!(sign_in_target(&password, "katy@outlook.com", true, "katy@outlook.com").is_err());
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
