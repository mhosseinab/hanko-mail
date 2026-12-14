use crate::model::Provider;

/// Full access to Gmail over IMAP and SMTP.
pub const GMAIL_SCOPE: &str = "https://mail.google.com/";
/// Outlook's categories, which IMAP does not carry: set on messages over Microsoft Graph
/// (Mail.ReadWrite), their names read from the mailbox settings (MailboxSettings.Read).
pub(crate) const GRAPH_SCOPE: &str =
    "https://graph.microsoft.com/Mail.ReadWrite https://graph.microsoft.com/MailboxSettings.Read";
/// Outlook over IMAP and SMTP, its categories over Graph, and a refresh token to stay
/// signed in. OpenID Connect adds the identity the user signed in with. One consent covers
/// both services; each token is then asked for one of them.
pub const OUTLOOK_SCOPE: &str = "https://outlook.office.com/IMAP.AccessAsUser.All https://outlook.office.com/SMTP.Send https://graph.microsoft.com/Mail.ReadWrite https://graph.microsoft.com/MailboxSettings.Read offline_access openid email profile";
/// What a Microsoft renewal asks for: only the mail access and refresh token, which every
/// account has approved, including accounts added before "profile" joined OUTLOOK_SCOPE.
/// Asking for less than the sign-in did never needs new consent.
/// The code exchange keeps `openid email profile`, so the reply still names who signed in.
pub(super) const OUTLOOK_EXCHANGE_SCOPE: &str = "https://outlook.office.com/IMAP.AccessAsUser.All https://outlook.office.com/SMTP.Send offline_access openid email profile";
pub(super) const OUTLOOK_REFRESH_SCOPE: &str = "https://outlook.office.com/IMAP.AccessAsUser.All https://outlook.office.com/SMTP.Send offline_access";
/// Google Calendar: read and write the events on the user's calendars (calendar.events) and
/// read the list of calendars they have (calendar.calendarlist.readonly). Asked for only when
/// the user switches Calendar on for an account, never at mail sign-in.
pub const GOOGLE_CALENDAR_SCOPE: &str = "https://www.googleapis.com/auth/calendar.events https://www.googleapis.com/auth/calendar.calendarlist.readonly";
/// Outlook calendars over Microsoft Graph: read and write the events on the user's calendars
/// (Calendars.ReadWrite). Asked for only when the user switches Calendar on for an account.
pub const MICROSOFT_CALENDAR_SCOPE: &str = "https://graph.microsoft.com/Calendars.ReadWrite";
/// Google's calendar consent: a refresh token, asked for again, added to the grant the mail
/// sign-in already holds so the new token still reads and sends mail. Used only when the user
/// switches Calendar on.
pub(super) const GOOGLE_CALENDAR_EXTRA: &[(&str, &str)] = &[
    ("access_type", "offline"),
    ("prompt", "consent"),
    ("include_granted_scopes", "true"),
];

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
