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
