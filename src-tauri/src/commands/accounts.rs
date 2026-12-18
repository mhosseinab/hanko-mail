//! The account and browser sign-in commands. A command reads its inputs, calls one plain
//! function below it and reports; the functions take the state and the app handle they need.

use std::time::Duration;

use tauri::{AppHandle, Manager, State};

use crate::error::{Error, Result};
use crate::events::Events;
use crate::imap::Session;
use crate::model::*;
use crate::sessions::{
    forget_password, load_password, oauth_config, return_session, save_password,
};
use crate::signin::{
    mailbox_address_known, open_mailbox, provider_servers, save_signed_in, signed_in_mailbox,
};
use crate::state::AppState;
use crate::sync_loop::{retry_now, spawn_account};
use crate::{db, imap, oauth, smtp};

/// The providers whose browser sign-in can be used right now.
#[tauri::command]
pub async fn sign_in_providers(state: State<'_, AppState>) -> Result<Vec<Provider>> {
    let mut usable = Vec::new();
    for provider in [Provider::Google, Provider::Microsoft] {
        if oauth_config(&state, provider).await.is_ok() {
            usable.push(provider);
        }
    }
    Ok(usable)
}

#[tauri::command]
pub async fn list_accounts(state: State<'_, AppState>) -> Result<Vec<Account>> {
    state.read(db::list_accounts).await
}

/// Put the accounts in the order the user chose; the sidebar and Settings list them so.
#[tauri::command]
pub async fn reorder_accounts(state: State<'_, AppState>, ids: Vec<i64>) -> Result<()> {
    state.write(move |conn| db::reorder_accounts(conn, &ids)).await
}

/// The certificate a server presents when it is not publicly trusted (self-signed or the
/// user's own), for the user to accept or refuse; `None` when it is publicly trusted.
#[tauri::command]
pub async fn server_certificate(
    server: ServerSettings,
    outgoing: bool,
) -> Result<Option<crate::certificate::ServerCertificate>> {
    crate::certificate::presented(&server, outgoing).await
}

/// Check the servers accept the sign-in, then save the account and start syncing it.
#[tauri::command]
pub async fn add_account(
    app: AppHandle,
    state: State<'_, AppState>,
    account: NewAccount,
) -> Result<Account> {
    prove_and_save_account(app, &state, account).await
}

async fn prove_and_save_account(
    app: AppHandle,
    state: &AppState,
    account: NewAccount,
) -> Result<Account> {
    let address = account.address.trim().to_lowercase();
    if address.is_empty() || !address.contains('@') {
        return Err(Error("Enter a full email address.".into()));
    }
    if state.read(db::list_accounts).await?
        .iter()
        .any(|a| a.address == address)
    {
        return Err(Error("That account is already added.".into()));
    }
    // Prove the sign-in works before saving anything.
    let (settings, session) = prove_incoming(&account).await?;
    if let Some(smtp) = &account.smtp {
        smtp::check(smtp, &smtp::Secret::Password(account.password.clone())).await?;
    }
    save_password(address.clone(), account.password.clone()).await?;
    let kind = settings.stored_kind();
    let display_name = account.display_name.trim().to_string();
    let (saved_address, saved_name, saved) = (address.clone(), display_name.clone(), settings.clone());
    let id = state
        .write(move |conn| db::insert_account(conn, &saved_address, &saved_name, kind, &saved))
        .await?;
    match session {
        Some(session) => return_session(state, id, session).await,
        None => state.write(move |conn| db::add_pop3_folders(conn, id)).await?,
    }
    spawn_account(app, id);
    Ok(Account {
        id,
        name: db::default_account_name(kind, &address, &display_name),
        address,
        display_name,
        kind: kind.into(),
        auth_server: None,
        oauth: false,
        imap: settings.imap,
        smtp: settings.smtp,
    })
}

/// Sign in to the incoming server: the settings it gives the account, and for IMAP the
/// connection, kept for the first sync.
async fn prove_incoming(account: &NewAccount) -> Result<(AccountSettings, Option<Session>)> {
    if let Some(pop3) = &account.pop3 {
        crate::pop3_sync::connect(pop3, &account.password).await?.quit().await?;
        let settings = AccountSettings {
            pop3: Some(pop3.clone()),
            smtp: account.smtp.clone(),
            ..Default::default()
        };
        return Ok((settings, None));
    }
    let imap = account
        .imap
        .clone()
        .ok_or(Error("Enter the incoming mail server.".into()))?;
    let session = imap::connect(&imap, &account.password).await?;
    let settings = AccountSettings {
        imap: Some(imap),
        smtp: account.smtp.clone(),
        ..Default::default()
    };
    Ok((settings, Some(session)))
}

/// What an edit changes, worked out before anything is saved or asked of a server.
#[derive(Debug)]
struct AccountChange {
    settings: AccountSettings,
    /// The password that was typed; None keeps the saved one.
    password: Option<String>,
    /// True when the servers or a typed password must be tried before anything is saved.
    verify: bool,
}

/// Work out what an edit changes. The address and the incoming server's name and login are
/// the mailbox the local mail came from, so an edit keeps them: another one is another account.
fn plan_account_change(saved: &AccountSettings, update: &AccountUpdate) -> Result<AccountChange> {
    // A browser sign-in brings its own servers and token: only the name is ours to change.
    if saved.provider().is_some() {
        return Ok(AccountChange {
            settings: saved.clone(),
            password: None,
            verify: false,
        });
    }
    // A POP3 account's incoming server is the mailbox; only the outgoing one is edited.
    if saved.pop3.is_some() {
        let settings = AccountSettings {
            smtp: update.smtp.clone(),
            ..saved.clone()
        };
        let password = (!update.password.is_empty()).then(|| update.password.clone());
        return Ok(AccountChange {
            verify: password.is_some() || settings != *saved,
            settings,
            password,
        });
    }
    let imap = update
        .imap
        .clone()
        .ok_or(Error("Enter the incoming mail server.".into()))?;
    let mailbox = |s: &ServerSettings| {
        (
            s.host.trim().to_ascii_lowercase(),
            s.username.trim().to_ascii_lowercase(),
        )
    };
    if saved.imap.as_ref().map(mailbox) != Some(mailbox(&imap)) {
        return Err(Error("The incoming server and its login cannot be changed. To use another, remove the account and add it again.".into()));
    }
    let settings = AccountSettings {
        imap: Some(imap),
        smtp: update.smtp.clone(),
        ..saved.clone()
    };
    let password = (!update.password.is_empty()).then(|| update.password.clone());
    Ok(AccountChange {
        verify: password.is_some() || settings != *saved,
        settings,
        password,
    })
}

/// Change an account's name, password, ports or outgoing server, proving a changed sign-in
/// first. Its address, mail, folders and place in the list stay.
#[tauri::command]
pub async fn update_account(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
    account: AccountUpdate,
) -> Result<Account> {
    prove_and_save_update(&app, &state, id, account).await
}

async fn prove_and_save_update(
    app: &AppHandle,
    state: &AppState,
    id: i64,
    account: AccountUpdate,
) -> Result<Account> {
    let (address, saved) = state.read(move |conn| db::account_settings(conn, id)).await?;
    let change = plan_account_change(&saved, &account)?;
    // Only a changed sign-in asks the servers: a change of name alone never touches the keyring.
    let mut session = None;
    if change.verify {
        let password = match &change.password {
            Some(typed) => typed.clone(),
            None => load_password(address.clone()).await?,
        };
        if let Some(pop3) = &change.settings.pop3 {
            crate::pop3_sync::connect(pop3, &password).await?.quit().await?;
        } else {
            let imap = change
                .settings
                .imap
                .as_ref()
                .ok_or(Error("This account has no IMAP server.".into()))?;
            session = Some(imap::connect(imap, &password).await?);
        }
        if let Some(smtp) = &change.settings.smtp {
            smtp::check(smtp, &smtp::Secret::Password(password)).await?;
        }
    }
    {
        // Removal waits for this lock too: a removed account's password must not come back.
        let _saving = state.credentials.lock().await;
        if !state.read(move |conn| db::account_exists(conn, id)).await? {
            return Err(Error("This account was removed.".into()));
        }
        if let Some(password) = change.password {
            save_password(address, password).await?;
        }
        let (name, settings) = (account.display_name.trim().to_string(), change.settings.clone());
        state
            .write(move |conn| db::update_account(conn, id, &name, settings.stored_kind(), &settings))
            .await?;
    }
    if let Some(session) = session {
        // Connections opened earlier reach the same mailbox, so they stay. An account that was
        // failing tries again now, with what was just proved.
        return_session(state, id, session).await;
        retry_now(state, id);
    } else if change.verify && change.settings.pop3.is_some() {
        // A POP3 account that was failing tries again now, with what was just proved.
        retry_now(state, id);
    }
    Events::new(app).mail_changed(id);
    state.read(db::list_accounts).await?
        .into_iter()
        .find(|a| a.id == id)
        .ok_or(Error("This account was removed.".into()))
}

/// A POP3 account's incoming server and whether deleting here deletes on the server.
/// None for other accounts.
#[tauri::command]
pub async fn pop3_settings(state: State<'_, AppState>, id: i64) -> Result<Option<Pop3Settings>> {
    let (_, settings) = state.read(move |conn| db::account_settings(conn, id)).await?;
    Ok(settings.pop3.map(|server| Pop3Settings {
        server,
        delete_from_server: settings.delete_from_server,
    }))
}

/// Choose whether a POP3 message put in Trash here is also deleted on the server.
/// Turned on, it applies to what is in Trash already, at the next check for mail.
#[tauri::command]
pub async fn set_delete_from_server(state: State<'_, AppState>, id: i64, on: bool) -> Result<()> {
    state.write(move |conn| db::set_delete_from_server(conn, id, on)).await?;
    crate::sync_loop::wake_account(&state, id);
    Ok(())
}

/// Try one account again now, after a failed sync.
#[tauri::command]
pub fn retry_account(state: State<'_, AppState>, id: i64) {
    retry_now(&state, id);
}

/// Remove an account, its local mail and its saved password. Nothing changes on the server.
#[tauri::command]
pub async fn remove_account(app: AppHandle, state: State<'_, AppState>, id: i64) -> Result<()> {
    discard_account(&app, &state, id).await
}

async fn discard_account(app: &AppHandle, state: &AppState, id: i64) -> Result<()> {
    let (address, _, _) = state.read(move |conn| db::account_identity(conn, id)).await?;
    let (_, settings) = state.read(move |conn| db::account_settings(conn, id)).await?;
    state.interactive.lock().await.remove(&id);
    // A Google account's refresh token stays valid at Google until it is revoked. Ask
    // Google to cancel it before the keyring copy goes; a failure does not stop the removal.
    // Microsoft has no such request.
    if let Some(provider) = settings.provider() {
        if let Ok(token) = load_password(address.clone()).await {
            let _ = oauth::revoke(provider, &token).await;
        }
    }
    // A large mailbox takes a while to delete. It goes in steps on a thread of its own, so the
    // rest of the app keeps answering meanwhile.
    // Deleting the messages must not read, to a POP3 round still running, as the user
    // deleting them: with the option off, their server copies stay.
    state.write(move |conn| db::set_delete_from_server(conn, id, false)).await?;
    state
        .write_in_turns(move |db| {
            while db::Turns::from(db).turn(|conn| db::delete_account_messages(conn, id, 250))? > 0 {}
            Ok(())
        })
        .await?;
    // The account and its token go together, with no token renewal in between.
    {
        let _removing = state.credentials.lock().await;
        state.write(move |conn| db::delete_account(conn, id)).await?;
        crate::sessions::forget_tokens(state, &app.state::<crate::calendar::Runtime>(), id);
        forget_password(address).await;
    }
    // Its background task notices the account is gone and stops, even from a wait after a failure.
    for wakes in [&state.wakers, &state.retries] {
        if let Some(wake) = wakes.lock().unwrap().remove(&id) {
            wake.notify_one();
        }
    }
    Events::new(app).mail_changed(id);
    Ok(())
}

// ---------- browser sign-in ----------

#[derive(serde::Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts"))]
#[serde(rename_all = "camelCase")]
pub struct SignedInAccount {
    #[serde(flatten)]
    account: Account,
    #[cfg_attr(test, ts(optional))]
    sign_in_generation: Option<u64>,
}

/// Sign in to Gmail or Outlook in the system browser and add the account. A new account
/// gives no address or name: both come from the provider. A reconnect gives its own.
#[tauri::command]
pub async fn oauth_sign_in(
    app: AppHandle,
    state: State<'_, AppState>,
    provider: Provider,
    address: Option<String>,
    display_name: Option<String>,
    request_id: String,
) -> Result<SignedInAccount> {
    sign_in_and_save(app, &state, provider, address, display_name, request_id).await
}

async fn sign_in_and_save(
    app: AppHandle,
    state: &AppState,
    provider: Provider,
    address: Option<String>,
    display_name: Option<String>,
    request_id: String,
) -> Result<SignedInAccount> {
    let typed = address.map(|a| a.trim().to_lowercase());
    if let Some(typed) = &typed {
        if !typed.contains('@') || typed.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(Error("Enter your full email address.".into()));
        }
    }
    let config = oauth_config(state, provider).await?;
    let mut attempt = state.sign_ins.begin(request_id)?;
    let sign_in = authorize_in_browser(&app, &config, provider, typed.as_deref());
    // Dropping the losing future closes its listener or in-flight connection. No account
    // or credentials are persisted until cancellation has been checked one final time.
    let (address, tokens, refresh, settings, session) = tokio::select! {
        biased;
        _ = attempt.cancelled() => return Err(Error("Sign-in was cancelled.".into())),
        result = sign_in => result?,
    };
    let _saving = tokio::select! {
        biased;
        _ = attempt.cancelled() => return Err(Error("Sign-in was cancelled.".into())),
        guard = state.credentials.lock() => guard,
    };
    attempt.start_saving()?;
    let (account, reconnect) = save_signed_in(
        state, typed.is_some(), address, display_name, tokens, refresh, settings,
    ).await?;
    let generation = state.sign_in_generation(account.id);
    let id = account.id;
    drop(_saving);
    return_session(state, id, session).await;
    // A reconnected account's loop is still waiting out its failure: wake it, do not start another.
    if reconnect {
        retry_now(state, id)
    } else {
        spawn_account(app, id)
    }
    Ok(SignedInAccount { account, sign_in_generation: Some(generation) })
}

/// The browser half of a sign-in: open the provider's page, wait for the code, trade it for
/// tokens and prove the mailbox opens. Nothing is saved here. Returns the account's address.
async fn authorize_in_browser(
    app: &AppHandle,
    config: &oauth::Config,
    provider: Provider,
    typed: Option<&str>,
) -> Result<(String, oauth::Tokens, String, AccountSettings, Session)> {
    use tauri_plugin_opener::OpenerExt;
    let loopback = oauth::Loopback::bind(config).await?;
    let redirect = loopback.redirect_uri.clone();
    let verifier = oauth::random_token()?;
    let csrf = oauth::random_token()?;
    let nonce = oauth::random_token()?;
    let url = oauth::authorize_url(
        config,
        &redirect,
        &oauth::challenge_for(&verifier),
        &csrf,
        &nonce,
        typed.unwrap_or(""),
    )?;
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| Error(format!("Could not open the browser: {e}")))?;
    let code = oauth::wait_for_code(loopback, &csrf, Duration::from_secs(300)).await?;
    let tokens = oauth::exchange_code(config, &code, &verifier, &redirect, &nonce).await?;
    let refresh = tokens.refresh_token.clone().ok_or(Error(match provider {
        Provider::Google => "Google did not return a refresh token. Remove HankoMail under \"Third-party access\" in your Google account and try again.".into(),
        Provider::Microsoft => "Microsoft did not return a refresh token. Try again.".into(),
    }))?;
    // The validated identity names the mailbox; the mailbox check below proves access to it
    // before anything is saved.
    let (address, user) = signed_in_mailbox(provider, typed, tokens.signed_in_as().as_deref())?;
    let (imap, smtp) = provider_servers(provider, &user);
    let session = open_mailbox(provider, &imap, &tokens.access_token, &user).await?;
    // Asked only once the mailbox is known to open: a sign-in without one says so instead.
    mailbox_address_known(provider, typed, tokens.signed_in_personal(), &user)?;
    let settings = AccountSettings {
        imap: Some(imap),
        smtp: Some(smtp),
        oauth: true,
        provider: Some(provider),
        ..Default::default()
    };
    Ok((address, tokens, refresh, settings, session))
}

/// Cancel only the attempt started by this dialog, never a later sign-in.
#[tauri::command]
pub fn oauth_cancel_sign_in(state: State<'_, AppState>, request_id: String) -> Result<()> {
    state.sign_ins.cancel(&request_id)
}

#[cfg(test)]
mod tests {
    use super::plan_account_change;
    use crate::model::{AccountSettings, AccountUpdate, Provider, Security, ServerSettings};

    /// An account as the database holds it, for the tests that plan an edit.
    fn saved_account() -> AccountSettings {
        let server = |host: &str, port: u16| ServerSettings {
            host: host.into(),
            port,
            security: Security::Tls,
            username: "ann@example.test".into(),
            trusted_certificate: None,
        };
        AccountSettings {
            imap: Some(server("imap.example.test", 993)),
            smtp: Some(server("smtp.example.test", 465)),
            ..Default::default()
        }
    }

    /// A password the user typed. Any value will do: nothing here reaches a server.
    const TYPED: &str = "not-the-saved-one";

    /// The form sends an account back as it was given it, with the parts the user changed.
    fn unchanged() -> AccountUpdate {
        let saved = saved_account();
        AccountUpdate {
            display_name: "Ann".into(),
            password: String::new(),
            imap: saved.imap,
            smtp: saved.smtp,
        }
    }

    #[test]
    fn a_new_name_alone_is_saved_without_asking_the_servers() {
        let change = plan_account_change(
            &saved_account(),
            &AccountUpdate {
                display_name: "Ann B".into(),
                ..unchanged()
            },
        )
        .unwrap();
        assert!(!change.verify, "nothing that affects the sign-in changed");
        assert!(
            change.password.is_none(),
            "the saved password is kept when none was typed"
        );
        assert_eq!(change.settings, saved_account());
    }

    #[test]
    fn a_new_password_port_or_outgoing_server_is_tried_before_it_is_saved() {
        let saved = saved_account();
        let typed = AccountUpdate {
            password: TYPED.into(),
            ..unchanged()
        };
        let change = plan_account_change(&saved, &typed).unwrap();
        assert!(change.verify && change.password.as_deref() == Some(TYPED));
        let other_port = AccountUpdate {
            imap: Some(ServerSettings {
                port: 143,
                security: Security::Starttls,
                ..saved.imap.clone().unwrap()
            }),
            ..unchanged()
        };
        let change = plan_account_change(&saved, &other_port).unwrap();
        assert!(change.verify && change.settings.imap.unwrap().port == 143);
        let other_smtp = AccountUpdate {
            smtp: Some(ServerSettings {
                host: "mail.example.test".into(),
                ..saved.smtp.clone().unwrap()
            }),
            ..unchanged()
        };
        assert!(plan_account_change(&saved, &other_smtp).unwrap().verify);
        // An account can stop sending: no outgoing server is a change too.
        assert!(
            plan_account_change(
                &saved,
                &AccountUpdate {
                    smtp: None,
                    ..unchanged()
                }
            )
            .unwrap()
            .verify
        );
    }

    #[test]
    fn an_edit_keeps_the_mailbox() {
        let saved = saved_account();
        // The mail kept here came from this server and login: another is another account.
        let moved = AccountUpdate {
            imap: Some(ServerSettings {
                host: "imap.elsewhere.test".into(),
                ..saved.imap.clone().unwrap()
            }),
            ..unchanged()
        };
        assert!(plan_account_change(&saved, &moved).is_err());
        let other_login = AccountUpdate {
            imap: Some(ServerSettings {
                username: "bob".into(),
                trusted_certificate: None,
                ..saved.imap.clone().unwrap()
            }),
            ..unchanged()
        };
        assert!(plan_account_change(&saved, &other_login).is_err());
        assert!(plan_account_change(
            &saved,
            &AccountUpdate {
                imap: None,
                ..unchanged()
            }
        )
        .is_err());
        // The same server in another spelling is the same server.
        let respelt = AccountUpdate {
            imap: Some(ServerSettings {
                host: "IMAP.Example.Test".into(),
                ..saved.imap.clone().unwrap()
            }),
            ..unchanged()
        };
        assert!(plan_account_change(&saved, &respelt).is_ok());
    }

    #[test]
    fn a_browser_sign_in_changes_only_its_name() {
        let server = ServerSettings {
            host: "outlook.office365.com".into(),
            port: 993,
            security: Security::Tls,
            username: "ann@outlook.com".into(),
            trusted_certificate: None,
        };
        let saved = AccountSettings {
            imap: Some(server),
            oauth: true,
            provider: Some(Provider::Microsoft),
            ..Default::default()
        };
        // Whatever the form sends, the servers and the token stay the provider's.
        let change = plan_account_change(
            &saved,
            &AccountUpdate {
                display_name: "Ann B".into(),
                password: TYPED.into(),
                imap: None,
                smtp: None,
            },
        )
        .unwrap();
        assert!(!change.verify && change.password.is_none());
        assert_eq!(change.settings, saved);
    }

    #[test]
    fn an_edit_may_add_an_outgoing_server() {
        let saved = AccountSettings {
            smtp: None,
            ..saved_account()
        };
        let change = plan_account_change(
            &saved,
            &AccountUpdate {
                smtp: saved_account().smtp,
                ..unchanged()
            },
        )
        .unwrap();
        assert!(change.verify, "a new outgoing server is tried first");
        assert_eq!(change.settings.smtp, saved_account().smtp);
        assert!(change.password.is_none());
    }

    #[test]
    fn the_messages_of_an_edit_say_what_to_do() {
        let saved = saved_account();
        let none = plan_account_change(
            &saved,
            &AccountUpdate {
                imap: None,
                ..unchanged()
            },
        )
        .unwrap_err();
        assert_eq!(none.0, "Enter the incoming mail server.");
        let moved = plan_account_change(
            &saved,
            &AccountUpdate {
                imap: Some(ServerSettings {
                    username: "bob".into(),
                    trusted_certificate: None,
                    ..saved.imap.clone().unwrap()
                }),
                ..unchanged()
            },
        )
        .unwrap_err();
        assert!(moved
            .0
            .starts_with("The incoming server and its login cannot be changed."));
        // Spaces and capitals do not make another login; the update's spelling is what is saved.
        let respelt = ServerSettings {
            username: " ANN@Example.test ".into(),
            trusted_certificate: None,
            ..saved.imap.clone().unwrap()
        };
        let change = plan_account_change(
            &saved,
            &AccountUpdate {
                imap: Some(respelt.clone()),
                ..unchanged()
            },
        )
        .unwrap();
        assert_eq!(change.settings.imap, Some(respelt));
        assert!(change.verify, "the settings differ, so they are tried");
    }

    #[test]
    fn a_pop3_account_keeps_its_incoming_server_and_takes_a_new_outgoing_one() {
        let pop3 = ServerSettings {
            host: "pop.example.test".into(),
            port: 995,
            security: Security::Tls,
            username: "ann".into(),
            trusted_certificate: None,
        };
        let saved = AccountSettings {
            pop3: Some(pop3.clone()),
            smtp: saved_account().smtp,
            delete_from_server: true,
            ..Default::default()
        };
        let mut smtp = saved.smtp.clone().unwrap();
        smtp.port = 587;
        // The edit form has no IMAP server for it to send.
        let change = plan_account_change(
            &saved,
            &AccountUpdate {
                display_name: "Ann".into(),
                password: String::new(),
                imap: None,
                smtp: Some(smtp.clone()),
            },
        )
        .unwrap();
        assert!(change.verify);
        assert_eq!(change.settings.pop3, Some(pop3));
        assert_eq!(change.settings.smtp, Some(smtp));
        assert!(change.settings.delete_from_server);
        assert!(change.settings.imap.is_none());
    }
}
