pub mod actions;
mod arrivals;
pub mod ai;
pub mod app;
pub mod attachments;
pub mod autostart;
pub mod blocked;
pub mod calendar;
pub mod certificate;
pub mod commands;
pub mod db;
pub mod drafts;
pub mod error;
pub mod events;
pub mod extract;
mod graph;
pub mod guard;
pub(crate) mod ical;
pub mod imap;
pub mod labels;
pub mod model;
pub mod network;
pub mod oauth;
pub mod outbox;
pub mod parse;
pub mod pop3;
mod pop3_sync;
pub mod rules;
pub mod sample_data;
pub mod search;
mod server_search;
pub mod sessions;
pub mod settings;
mod signin;
pub mod smtp;
pub mod state;
pub mod store;
pub mod sync;
pub mod sync_loop;
pub mod unsubscribe;
pub mod updates;

#[cfg(test)]
use db::Db;

pub use app::mark_start;
pub use sessions::{database_key, new_database_key};
#[cfg(test)]
use sync_loop::RETRY_DELAYS;

const KEYRING_SERVICE: &str = "HankoMail";

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

#[cfg(test)]
mod tests {
    use crate::model::{AccountSettings, Provider, Security, ServerSettings};

    #[test]
    fn unencrypted_connections_go_only_to_this_computer() {
        let on = |host: &str, security: Security| ServerSettings {
            host: host.into(),
            port: 143,
            security,
            username: "a".into(),
            trusted_certificate: None,
        };
        for local in [
            "localhost",
            "127.0.0.1",
            "127.4.5.6",
            "::1",
            "[::1]",
            " LocalHost ",
        ] {
            assert!(
                on(local, Security::None).check_security().is_ok(),
                "{local}"
            );
        }
        for remote in [
            "imap.example.com",
            "192.168.1.10",
            "10.0.0.1",
            "localhost.evil.example",
            "::ffff:127.0.0.1x",
        ] {
            assert!(
                on(remote, Security::None).check_security().is_err(),
                "{remote}"
            );
        }
        assert!(on("imap.example.com", Security::Tls)
            .check_security()
            .is_ok());
        assert!(on("imap.example.com", Security::Starttls)
            .check_security()
            .is_ok());
    }

    #[test]
    fn local_certificate_errors_point_to_none() {
        let on = |host: &str| ServerSettings {
            host: host.into(),
            port: 1143,
            security: Security::Starttls,
            username: "a".into(),
            trusted_certificate: None,
        };
        let bad = || "invalid peer certificate: UnknownIssuer".to_string();
        assert!(on("127.0.0.1")
            .explain_certificate_error(bad())
            .0
            .contains("None (not secure)"));
        assert!(!on("imap.example.com")
            .explain_certificate_error(bad())
            .0
            .contains("None (not secure)"));
        assert_eq!(
            on("127.0.0.1")
                .explain_certificate_error("connection refused".into())
                .0,
            "connection refused"
        );
    }

    #[test]
    fn a_gmail_mailbox_is_recognised_however_it_signs_in() {
        let on = |host: &str| AccountSettings {
            imap: Some(ServerSettings {
                host: host.into(),
                port: 993,
                security: Security::Tls,
                username: "a@b.c".into(),
                trusted_certificate: None,
            }),
            ..Default::default()
        };
        assert!(on("imap.gmail.com").is_gmail(), "app password");
        assert!(on(" IMAP.Gmail.com ").is_gmail());
        assert!(on("imap.googlemail.com").is_gmail());
        assert!(!on("imap.fastmail.com").is_gmail());
        assert!(!on("imap.gmail.com.evil.example").is_gmail());
        assert!(
            AccountSettings {
                oauth: true,
                ..on("imap.example.org")
            }
            .is_gmail(),
            "Google sign-in"
        );
        // An account saved before Microsoft sign-in existed has no provider and is Google's.
        let old: AccountSettings = serde_json::from_str(r#"{"oauth":true}"#).unwrap();
        assert_eq!(old.provider(), Some(Provider::Google));
        assert!(old.is_gmail() && old.files_sent_mail());
    }

    #[test]
    fn an_outlook_account_is_not_taken_for_gmail() {
        let outlook = AccountSettings {
            oauth: true,
            provider: Some(Provider::Microsoft),
            ..Default::default()
        };
        assert_eq!(
            serde_json::from_str::<AccountSettings>(&serde_json::to_string(&outlook).unwrap())
                .unwrap()
                .provider(),
            Some(Provider::Microsoft)
        );
        assert!(
            !outlook.is_gmail(),
            "its mail is not confirmed by Google's server"
        );
        assert!(
            outlook.files_sent_mail(),
            "Microsoft files the sent copy itself"
        );
        assert_eq!(
            AccountSettings::default().provider(),
            None,
            "a password account"
        );
    }

    // ---------- S1: the pure functions that later steps move ----------

    use super::now;
    use crate::commands::actions::accounts_of;

    #[test]
    fn now_is_the_current_unix_time_in_seconds() {
        let before = chrono::Utc::now().timestamp();
        let t = now();
        let after = chrono::Utc::now().timestamp();
        assert!(before <= t && t <= after);
        // Seconds, not milliseconds.
        assert!(t > 1_700_000_000 && t < 10_000_000_000);
    }

    #[test]
    fn accounts_of_lists_each_account_once_in_order_and_skips_unknown_messages() {
        use crate::db;
        use crate::parse::Header;
        let conn = crate::store::open_in_memory().unwrap();
        let settings = AccountSettings::default();
        let first = db::insert_account(&conn, "a@example.test", "A", "imap", &settings).unwrap();
        let second = db::insert_account(&conn, "b@example.test", "B", "imap", &settings).unwrap();
        let header = Header::default();
        let add = |account_id: i64, uid: u32| {
            let folder = db::upsert_folder(&conn, account_id, "INBOX", "Inbox", "inbox").unwrap();
            db::insert_message(
                &conn,
                &db::NewMessage {
                    account_id,
                    folder_id: folder,
                    uid: Some(uid),
                    header: &header,
                    fallback_date: 0,
                    size: 1,
                    unread: true,
                    flagged: false,
                },
            )
            .unwrap()
        };
        let in_second = add(second, 1);
        let in_first = add(first, 1);
        let also_in_second = add(second, 2);
        let shared: super::Db = std::sync::Arc::new(std::sync::Mutex::new(conn));
        assert_eq!(
            accounts_of(&shared, &[in_second, in_first, also_in_second, in_second]),
            vec![first, second]
        );
        assert_eq!(accounts_of(&shared, &[also_in_second, 9999]), vec![second]);
        assert_eq!(accounts_of(&shared, &[9999, -1]), Vec::<i64>::new());
        assert_eq!(accounts_of(&shared, &[]), Vec::<i64>::new());
    }
}

pub fn run() {
    app::builder()
        .invoke_handler(tauri::generate_handler![
            commands::system::app_info,
            commands::system::files_progress,
            commands::accounts::list_accounts,
            commands::folders::list_folders,
            commands::messages::list_messages,
            commands::folders::set_favorite,
            commands::calendar::list_calendars,
            commands::calendar::list_events,
            commands::calendar::set_calendar_shown,
            commands::calendar::get_event,
            commands::calendar::respond_to_event,
            commands::calendar::create_event,
            commands::calendar::update_event,
            commands::calendar::delete_event,
            commands::calendar::connect_calendar,
            commands::calendar::disconnect_calendar,
            commands::calendar::calendar_status,
            commands::calendar::refresh_calendars,
            commands::calendar::set_calendar_reminders,
            commands::actions::block_sender,
            commands::folders::mark_folder_read,
            commands::compose::save_draft,
            commands::compose::list_drafts,
            commands::compose::delete_draft,
            commands::messages::unsubscribe,
            commands::messages::list_pinned,
            commands::messages::search_messages,
            commands::messages::get_message,
            commands::actions::set_flags,
            commands::accounts::add_account,
            commands::accounts::update_account,
            commands::accounts::retry_account,
            commands::accounts::pop3_settings,
            commands::accounts::set_delete_from_server,
            commands::accounts::remove_account,
            commands::accounts::server_certificate,
            commands::accounts::reorder_accounts,
            commands::account_names::rename_account,
            commands::account_names::set_sender_name,
            commands::system::sync_now,
            commands::compose::send_message,
            commands::compose::cancel_send,
            commands::compose::list_outbox,
            commands::compose::send_now,
            commands::messages::list_message_ids,
            commands::actions::set_flags_many,
            commands::signatures::list_signatures,
            commands::signatures::save_signature,
            commands::signatures::delete_signature,
            commands::signatures::signature_defaults,
            commands::signatures::set_signature_defaults,
            commands::signatures::suggest_contacts,
            commands::kinds::message_kinds,
            commands::send_to::send_to_preview,
            commands::send_to::send_to,
            commands::screening::set_screening,
            commands::screening::allow_sender,
            commands::screening::screened_senders,
            commands::deadlines::set_deadline,
            commands::deadlines::list_deadlines,
            commands::follow_ups::set_follow_up,
            commands::follow_ups::follow_up_of,
            commands::follow_ups::follow_ups_waiting,
            commands::templates::list_templates,
            commands::templates::save_template,
            commands::templates::delete_template,
            commands::actions::move_messages,
            commands::actions::delete_messages,
            commands::actions::undo_moves,
            commands::messages::thread_messages,
            commands::actions::set_categories,
            commands::actions::list_labels,
            commands::actions::create_label,
            commands::actions::rename_label,
            commands::actions::set_label_colour,
            commands::actions::snooze,
            commands::messages::search_server,
            commands::accounts::oauth_sign_in,
            commands::accounts::oauth_cancel_sign_in,
            commands::accounts::sign_in_providers,
            commands::settings::get_setting,
            commands::settings::set_setting,
            commands::rules::list_rules,
            commands::rules::save_rule,
            commands::rules::delete_rule,
            commands::actions::sweep,
            commands::actions::message_metadata,
            commands::actions::set_sender_focus,
            commands::messages::save_attachment,
            commands::messages::message_source,
            commands::system::open_link,
            commands::system::update_status,
            commands::system::check_update,
            commands::system::download_update,
            commands::system::install_update,
            app::mark_ready,
            commands::messages::pick_attachments,
            commands::messages::open_picked_file,
            commands::messages::open_attachment,
            commands::messages::attachment_page,
            commands::messages::attachment_text,
            commands::messages::close_attachment,
            commands::messages::save_message,
            ai::ai_status,
            ai::ai_set_key,
            ai::ai_provider_has_key,
            ai::ai_set_provider_key,
            ai::ai_switch_key,
            ai::ai_test,
            ai::ai_preview,
            ai::ai_run,
            ai::ai_ask,
            ai::ai_paused,
            ai::ai_allow,
            ai::ai_scan_decide,
            ai::ai_stop,
            ai::ai_summary,
            ai::ai_suggestion,
            ai::discard_ai_suggestion,
            ai::ai_requests,
            ai::ai_request,
            ai::set_contact_notes,
            ai::contacts_with_notes,
            ai::ai_pending_notes,
            ai::ai_keep_note,
            ai::ai_dismiss_note,
            ai::ai_undo_memory
        ])
        .build(tauri::generate_context!())
        .expect("error while starting HankoMail")
        .run(app::on_run_event);
}
