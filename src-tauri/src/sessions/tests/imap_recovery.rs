use super::*;

#[tokio::test]
async fn retries_when_the_server_closes_before_the_greeting() {
    let (listener, settings) = local_imap().await;
    let server = tokio::spawn(async move {
        drop(listener.accept().await.unwrap());
        answer_login(listener.accept().await.unwrap().0, Some("OK authenticated")).await;
    });
    let secret = Secret::OAuthToken("example".into());
    assert!(imap::connect_with(&settings, &secret).await.is_ok());
    server.await.unwrap();
}

#[tokio::test]
async fn a_stalled_authentication_is_an_interruption() {
    use tokio::io::{AsyncBufReadExt, BufReader};
    let _one = crate::network::tests::SERIAL.lock().await;
    let (listener, settings) = local_imap().await;
    let server = async {
        let mut socket = BufReader::new(listener.accept().await.unwrap().0);
        socket.get_mut().write_all(b"* OK ready\r\n").await.unwrap();
        let mut line = String::new();
        socket.read_line(&mut line).await.unwrap();
        assert!(line.contains("AUTHENTICATE XOAUTH2"));
        // The socket stays open. Skip the wait only once authentication has begun.
        tokio::time::pause();
        socket
    };
    let secret = Secret::OAuthToken("example".into());
    let (result, _socket) = tokio::join!(imap::connect_once(&settings, &secret), server);
    assert!(matches!(result, Err(imap::LoginFailure::Interrupted)));
}

const TEMPORARY: &str = "NO [UNAVAILABLE] Authentication failed temporarily";

#[tokio::test]
async fn a_temporary_failure_does_not_blame_the_password() {
    for reply in [TEMPORARY, "NO [UNAVAILABLE] Authentication failed"] {
        let (listener, settings) = local_imap().await;
        tokio::spawn(async move { answer_login(listener.accept().await.unwrap().0, Some(reply)).await });
        let error = imap::connect(&settings, "example").await.err().unwrap();
        assert!(error.0.contains("Try again later"));
    }
}

#[tokio::test]
async fn a_temporary_failure_on_retry_keeps_the_cached_token() {
    let (listener, settings) = local_imap().await;
    let state = cached_mailbox(settings);
    let server = tokio::spawn(async move {
        answer_login(listener.accept().await.unwrap().0, None).await;
        answer_login(listener.accept().await.unwrap().0, Some(TEMPORARY)).await;
    });
    let error = connect_account(&state, 1).await.err().unwrap();
    server.await.unwrap();
    assert!(token_in(&state.tokens).is_some());
    assert!(error.0.contains("Try again later"));
}

#[tokio::test]
async fn a_disconnect_during_tls_setup_is_an_interruption() {
    let (listener, mut settings) = local_imap().await;
    settings.security = Security::Tls;
    tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut hello = [0; 4096];
        socket.read(&mut hello).await.unwrap();
    });
    let result = imap::connect_once(&settings, &Secret::OAuthToken("example".into())).await;
    assert!(matches!(result, Err(imap::LoginFailure::Interrupted)));
}

#[tokio::test]
async fn retry_never_connects_to_an_account_reusing_the_id() {
    let (listener, settings) = local_imap().await;
    let state = cached_mailbox(settings);
    let server = async {
        let first = listener.accept().await.unwrap().0;
        let (_, settings) = state.read(|c| db::account_settings(c, 1)).await.unwrap();
        remove_account(&state, 1).await;
        let id = db::insert_account(&state.conn(), "other@example.test", "Other", settings.stored_kind(), &settings).unwrap();
        assert_eq!(id, 1);
        state.cache_browser_sign_in(id, renewed("other", "other-refresh"));
        answer_login(first, None).await;
        if let Ok(Ok((socket, _))) = tokio::time::timeout(std::time::Duration::from_secs(2), listener.accept()).await {
            answer_login(socket, Some("OK authenticated")).await;
            panic!("the removed account retried with its replacement");
        }
    };
    let (result, ()) = tokio::join!(connect_account(&state, 1), server);
    assert!(result.is_err());
    assert!(token_in(&state.tokens).as_deref() == Some("other"));
}

#[tokio::test]
async fn an_interruption_does_not_spend_the_token_renewal_attempt() {
    let (listener, settings) = local_imap().await;
    let state = cached_mailbox(settings);
    let server = async {
        answer_login(listener.accept().await.unwrap().0, None).await;
        answer_login(listener.accept().await.unwrap().0, Some("NO AUTHENTICATE failed.")).await;
        // A concurrent renewal makes a fresh token available once the refused one is gone.
        while token_in(&state.tokens).is_some() {
            tokio::task::yield_now().await;
        }
        state.tokens.lock().unwrap().insert(1, ("fresh".into(), crate::now() + 3600));
        answer_login(listener.accept().await.unwrap().0, Some("OK authenticated")).await;
    };
    let client = async { assert!(connect_account(&state, 1).await.is_ok()) };
    tokio::time::timeout(std::time::Duration::from_secs(6), async {
        tokio::join!(client, server);
    }).await.unwrap();
}

#[tokio::test]
async fn browser_retries_a_disconnect_during_inbox_verification() {
    use tokio::io::{AsyncBufReadExt, BufReader};
    let (listener, settings) = local_imap().await;
    let server = async {
        let mut socket = BufReader::new(listener.accept().await.unwrap().0);
        socket.get_mut().write_all(b"* OK ready\r\n").await.unwrap();
        let mut line = String::new();
        socket.read_line(&mut line).await.unwrap();
        let tag = line.split_whitespace().next().unwrap().to_string();
        socket.get_mut().write_all(b"+ \r\n").await.unwrap();
        line.clear();
        socket.read_line(&mut line).await.unwrap();
        socket.get_mut().write_all(format!("{tag} OK authenticated\r\n").as_bytes()).await.unwrap();
        line.clear();
        socket.read_line(&mut line).await.unwrap();
        assert!(line.contains(" EXAMINE \"INBOX\""));
        drop(socket);
        answer_login(listener.accept().await.unwrap().0, Some("OK check inbox")).await;
    };
    let client = async {
        let opened = crate::signin::open_mailbox(Provider::Microsoft, &settings, "example", &settings.username).await;
        assert!(opened.is_ok());
    };
    tokio::time::timeout(std::time::Duration::from_secs(6), async {
        tokio::join!(client, server);
    }).await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn lookup_failure_retries_once_for_oauth_only_and_keeps_the_diagnostic() {
    use tokio::time::Instant;
    let (_, mut settings) = local_imap().await;
    // An embedded NUL makes lookup_host fail locally, without a DNS request.
    settings.host = "mail\0.invalid".into();
    settings.security = Security::Tls;
    let diagnostic = "could not be looked up";

    let started = Instant::now();
    let password = imap::connect(&settings, "example").await.err().unwrap();
    assert!(password.0.contains(diagnostic));
    assert_eq!(started.elapsed().as_secs(), 0);

    let started = Instant::now();
    let browser = crate::signin::open_mailbox(Provider::Microsoft, &settings, "example", &settings.username).await;
    assert!(browser.err().unwrap().0.contains(diagnostic));
    assert_eq!(started.elapsed().as_secs(), 1, "one browser retry");

    let state = cached_mailbox(settings);
    let started = Instant::now();
    let account = connect_account(&state, 1).await.err().unwrap();
    assert!(account.0.contains(diagnostic));
    assert_eq!(started.elapsed().as_secs(), 1, "one account retry");
    assert!(token_in(&state.tokens).is_some());
}

#[tokio::test]
async fn plain_credential_refusals_reject_the_password() {
    let _one = crate::network::tests::SERIAL.lock().await;
    for reply in ["NO Invalid username or password", "NO LOGIN incorrect"] {
        let (listener, settings) = local_imap().await;
        tokio::spawn(async move { answer_login(listener.accept().await.unwrap().0, Some(reply)).await });
        let error = imap::connect(&settings, "example").await.err().unwrap();
        assert!(error.0.contains("did not accept the sign-in"), "{reply}");
    }
}

#[tokio::test]
async fn plain_credential_refusals_reject_the_token_unless_the_server_is_unavailable() {
    let _one = crate::network::tests::SERIAL.lock().await;
    let secret = Secret::OAuthToken("example".into());
    for (reply, refused) in [
        ("NO LOGIN incorrect", true),
        ("NO Invalid username or password", true),
        ("NO [UNAVAILABLE] LOGIN incorrect", false),
        ("NO Invalid username or password, try again later", false),
    ] {
        let (listener, settings) = local_imap().await;
        tokio::spawn(async move { answer_login(listener.accept().await.unwrap().0, Some(reply)).await });
        let failure = imap::connect_once(&settings, &secret).await.err().unwrap();
        assert!(matches!((failure, refused),
            (imap::LoginFailure::TokenRefused, true) | (imap::LoginFailure::Other(_), false)
        ), "{reply}");
    }
}

#[tokio::test]
async fn late_session_return_cannot_overwrite_a_replacement_mailbox() {
    let state = mailbox(1).await;
    let (old, heard_old) = server(1..=1).await;
    state.interactive.lock().await.insert(1, old);
    let borrowed = take_session(&state, 1).await.unwrap();
    remove_account(&state, 1).await;
    add_account(&state, 1, "other@example.test").await;
    let (replacement, heard_new) = server(2..=2).await;
    state.interactive.lock().await.insert(1, replacement);

    return_session(&state, 1, borrowed).await;
    take_session(&state, 1).await.unwrap().select("INBOX").await.unwrap();
    assert!(heard_new.lock().unwrap().iter().any(|cmd| cmd.starts_with("SELECT")));
    assert!(!heard_old.lock().unwrap().iter().any(|cmd| cmd.starts_with("SELECT")));
}

#[tokio::test]
async fn late_session_return_cannot_repopulate_a_removed_mailbox() {
    let state = mailbox(1).await;
    state.interactive.lock().await.insert(1, server(1..=1).await.0);
    let borrowed = take_session(&state, 1).await.unwrap();
    state.interactive.lock().await.insert(1, server(2..=2).await.0);
    let _removing = state.credentials.lock().await;
    db::delete_account(&state.conn(), 1).unwrap();
    retire_account(&state, &Runtime::default(), 1).await;
    return_session(&state, 1, borrowed).await;
    assert!(!state.interactive.lock().await.contains_key(&1));
}
