//! Calendars: the shapes shared with the interface, and switching Calendar on and off per account.

pub mod caldav;
pub(crate) mod connect;
mod dav_xml;
pub(crate) mod google;
pub(crate) mod graph_calendar;
pub mod model;
pub(crate) mod remote;

/// Calendar state kept while the app runs, managed apart from `AppState`.
#[derive(Default)]
pub struct Runtime {
    /// Calendar access tokens per account (Google and Microsoft), with their expiry (Unix
    /// seconds). Never the mail ones in `AppState::tokens`.
    pub(crate) tokens: crate::sessions::TokenCache,
}
