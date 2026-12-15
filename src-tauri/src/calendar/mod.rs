//! Calendars: the shapes shared with the interface, switching Calendar on and off per account,
//! and the task that keeps each account's calendars fresh.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use tokio::sync::Notify;

use crate::db::CalendarRow;
use crate::error::Result;
use remote::{Fetched, Window};

pub mod caldav;
pub mod caldav_write;
pub(crate) mod connect;
mod dav_xml;
pub(crate) mod google;
pub(crate) mod graph_calendar;
pub mod model;
pub(crate) mod reminders;
pub(crate) mod remote;
pub(crate) mod sync;
pub(crate) mod task;
pub(crate) mod write;

/// Calendar state kept while the app runs, managed apart from `AppState`.
#[derive(Default)]
pub struct Runtime {
    /// Calendar access tokens per account (Google and Microsoft), with their expiry (Unix
    /// seconds). Never the mail ones in `AppState::tokens`.
    pub(crate) tokens: crate::sessions::TokenCache,
    /// Wakes an account's calendar task (`task.rs`) for a refresh now.
    pub(crate) wakers: Mutex<HashMap<i64, Arc<Notify>>>,
    /// Wakes the reminder task (`task.rs`) when calendars or their events changed.
    pub(crate) reminders_wake: Notify,
    /// The event whose details were shown last, as they were then (`write::opened`).
    pub(crate) opened: write::Opened,
}

impl Runtime {
    /// Wake one account's calendar task, or every one.
    pub(crate) fn wake(&self, account_id: Option<i64>) {
        for (id, wake) in self.wakers.lock().unwrap().iter() {
            if account_id.is_none_or(|wanted| wanted == *id) {
                wake.notify_one();
            }
        }
    }
}

/// Where an account's calendars come from.
pub(crate) enum Source {
    Google,
    Microsoft,
    CalDav(caldav::Dav),
}

/// A calendar as its provider lists it, with what reading its instances needs.
pub(crate) struct Listed {
    pub row: CalendarRow,
    /// Google: the calendar's default popup reminder, in minutes.
    pub reminder: Option<i64>,
    /// CalDAV: the calendar's ctag or sync token now.
    pub ctag: Option<String>,
}

impl Source {
    /// The account's calendars. `base` and `token` are for Google and Microsoft; a CalDAV
    /// server carries its own address and sign-in.
    pub(crate) async fn calendars(&self, client: &reqwest::Client, base: &str, token: &str) -> Result<Vec<Listed>> {
        let listed = |row, reminder, ctag| Listed { row, reminder, ctag };
        Ok(match self {
            Source::Google => {
                let list = google::calendars(client, base, token).await?;
                list.into_iter().map(|(row, reminder)| listed(row, reminder, None)).collect()
            }
            Source::Microsoft => {
                let list = graph_calendar::calendars(client, base, token).await?;
                list.into_iter().map(|row| listed(row, None, None)).collect()
            }
            Source::CalDav(dav) => dav.calendars().await?.into_iter().map(|(row, ctag)| listed(row, None, ctag)).collect(),
        })
    }

    /// The calendar's instances in the window, unless `marker` (the one the last listing
    /// returned, opaque here) says nothing changed; and what the account's status should say
    /// about what was left out.
    pub(crate) async fn instances(
        &self,
        client: &reqwest::Client,
        (base, token): (&str, &str),
        calendar: &Listed,
        window: &Window,
        marker: Option<&str>,
    ) -> Result<(Fetched, Option<String>)> {
        let id = calendar.row.remote_id.as_str();
        match self {
            Source::Google => Ok((google::instances(client, base, token, id, window, calendar.reminder, marker).await?, None)),
            Source::Microsoft => Ok((graph_calendar::instances(client, base, token, id, window).await?, None)),
            Source::CalDav(dav) => {
                let found = dav.instances(id, window.from, window.to, marker, calendar.ctag.as_deref()).await?;
                let notice = found.notice();
                Ok((found.fetched, notice))
            }
        }
    }
}
