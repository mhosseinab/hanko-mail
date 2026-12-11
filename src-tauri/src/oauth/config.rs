use crate::model::Provider;

/// Full access to Gmail over IMAP and SMTP.
pub const GMAIL_SCOPE: &str = "https://mail.google.com/";
/// Outlook over IMAP and SMTP, and a refresh token to stay signed in.
/// OpenID Connect adds the identity the user signed in with.
pub const OUTLOOK_SCOPE: &str = "https://outlook.office.com/IMAP.AccessAsUser.All https://outlook.office.com/SMTP.Send offline_access openid email profile";
/// What a Microsoft renewal asks for: only the mail access and refresh token, which every
/// account has approved, including accounts added before "profile" joined OUTLOOK_SCOPE.
/// Asking for less than the sign-in did never needs new consent.
pub(super) const OUTLOOK_REFRESH_SCOPE: &str = "https://outlook.office.com/IMAP.AccessAsUser.All https://outlook.office.com/SMTP.Send offline_access";

pub(super) const GOOGLE_TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
pub(super) const MICROSOFT_TOKEN_URL: &str =
    "https://login.microsoftonline.com/common/oauth2/v2.0/token";

#[derive(Debug, Clone)]
pub struct Config {
    pub provider: Provider,
    pub client_id: String,
    /// Google issues a "secret" for desktop clients too; it is not confidential.
    /// Empty for Microsoft, which has none for desktop apps.
    pub client_secret: String,
    pub auth_url: String,
    pub token_url: String,
    pub scope: String,
    /// Further parameters of the address opened in the browser.
    pub extra: &'static [(&'static str, &'static str)],
    /// The host in the redirect address. Google wants the loopback IP. Microsoft accepts
    /// any port only for "localhost".
    pub redirect_host: &'static str,
}

impl Config {
    pub fn google(client_id: String, client_secret: String) -> Config {
        Config {
            provider: Provider::Google,
            client_id,
            client_secret,
            auth_url: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            token_url: GOOGLE_TOKEN_URL.into(),
            // The identity scopes give the account's address and name, so none is typed.
            scope: format!("{GMAIL_SCOPE} openid email profile"),
            extra: &[("access_type", "offline"), ("prompt", "consent")],
            redirect_host: "127.0.0.1",
        }
    }

    /// Work, school and personal Microsoft accounts.
    pub fn microsoft(client_id: String) -> Config {
        Config {
            provider: Provider::Microsoft,
            client_id,
            client_secret: String::new(),
            auth_url: "https://login.microsoftonline.com/common/oauth2/v2.0/authorize".into(),
            token_url: MICROSOFT_TOKEN_URL.into(),
            scope: OUTLOOK_SCOPE.into(),
            extra: &[],
            redirect_host: "localhost",
        }
    }
}
