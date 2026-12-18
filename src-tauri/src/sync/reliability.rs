use super::*;
use tokio::io::{AsyncBufReadExt,AsyncWriteExt,BufReader};
use std::sync::{Arc,Mutex};

async fn server() -> (Session,Arc<Mutex<Vec<String>>>) {
    snapshot_server(1, "OK", "* SEARCH 7\r\n").await
}

async fn snapshot_server(count: u32, result: &'static str, search: &'static str) -> (Session,Arc<Mutex<Vec<String>>>) {
    let (client, remote) = tokio::io::duplex(8192);
    let log = Arc::new(Mutex::new(Vec::new()));
    let heard = log.clone();
    tokio::spawn(async move {
        let (r,mut w) = tokio::io::split(remote);
        let mut lines = BufReader::new(r).lines();
        w.write_all(b"* OK ready\r\n").await.unwrap();
        while let Ok(Some(line)) = lines.next_line().await {
            let (tag,cmd) = line.split_once(' ').unwrap();
            if !cmd.starts_with("LOGIN") { heard.lock().unwrap().push(cmd.into()); }
            let mut data = String::new();
            let mut status = "OK";
            if cmd.starts_with("UID MOVE") { data="* OK [COPYUID 43 7 125] moved\r\n".into(); }
            if cmd.starts_with("LIST") { status="NO"; }
            if cmd.starts_with("SELECT") { data=format!("* {count} EXISTS\r\n* OK [UIDVALIDITY 99] changed\r\n"); }
            if cmd.starts_with("UID SEARCH") { status=result; data=search.into(); }
            if cmd.starts_with("UID FETCH") {
                if cmd.contains("HEADER") {
                    let h = "Message-ID: <21@example.test>\r\n\r\n";
                    data=format!("* 1 FETCH (UID 7 BODY[HEADER] {{{}}}\r\n{h})\r\n",h.len());
                } else { status="BAD"; }
            }
            w.write_all(format!("{data}{tag} {status} done\r\n").as_bytes()).await.unwrap();
        }
    });
    let mut c = async_imap::Client::new(Box::new(client) as Box<dyn imap::IoStream>);
    c.read_response().await.unwrap();
    (c.login("test","test").await.map_err(|e|e.0).unwrap(),log)
}

fn mailbox() -> Db {
    let c = crate::store::open_in_memory().unwrap();
    c.execute_batch("INSERT INTO accounts(id,address,kind) VALUES(1,'a@example.test','imap');
        INSERT INTO folders(id,account_id,path,name,role,uid_validity) VALUES(1,1,'Trash','Trash','trash',42);
        INSERT INTO messages(id,account_id,date) VALUES(1,1,1);
        INSERT INTO message_folders(message_id,folder_id,date,uid) VALUES(1,1,1,7);").unwrap();
    Arc::new(Mutex::new(c))
}

#[tokio::test]
async fn refused_list_keeps_folders() {
    let db = mailbox();
    let (mut session,_) = server().await;
    assert!(sync_headers(&db,&mut session,1,&Silent).await.is_err());
    assert!(db::location(&db::lock(&db),1).unwrap().is_some());
}

#[tokio::test]
async fn refused_fetch_is_retryable() {
    let db = mailbox();
    let (mut session,_) = server().await;
    let _ = fetch_selected(&db,&mut session,("Trash",Some(42)),&[(1,7)],&Silent,None).await;
    assert!(!db::has_body(&db::lock(&db),1).unwrap());
}

#[tokio::test]
async fn no_expunge_after_rebuild() {
    let db = mailbox();
    db::enqueue_op(&db::lock(&db),1,"expunge",&serde_json::json!({"srcPath":"Trash","uid":7}),0).unwrap();
    let (mut session,log) = server().await;
    run_ops(&db,&mut session,1).await.unwrap();
    assert!(log.lock().unwrap().iter().all(|cmd| !cmd.contains("STORE") && !cmd.contains("EXPUNGE")));
}

#[tokio::test]
async fn no_draft_cleanup_on_substring_match() {
    let (mut session,log) = server().await;
    crate::drafts::remove_copies(&mut session,"Drafts","1@example.test",None).await.unwrap();
    assert!(log.lock().unwrap().iter().all(|cmd| !cmd.contains("STORE")));
}

#[tokio::test]
async fn incomplete_search_cannot_be_used_to_prune() {
    let (mut session,_) = server().await;
    assert!(imap::search_all(&mut session,3).await.is_err());
    assert_eq!(imap::search_all(&mut session,1).await.unwrap().len(),1);
}

#[tokio::test]
async fn stale_generation_fails_before_download() {
    let db = mailbox();
    let (mut session,log) = server().await;
    let _ = ensure_body(&db,&mut session,1).await;
    assert!(!log.lock().unwrap().iter().any(|cmd|cmd.contains("FETCH")));
}

#[tokio::test]
async fn move_uses_only_the_server_reported_destination() {
    let db = mailbox();
    {
        let c = db::lock(&db);
        c.execute_batch("UPDATE folders SET uid_validity=99;
            INSERT INTO folders(id,account_id,path,name,role,uid_validity) VALUES(2,1,'INBOX','Inbox','inbox',43);
            UPDATE messages SET message_id='same';
            INSERT INTO messages(id,account_id,date,message_id) VALUES(2,1,1,'same');
            INSERT INTO message_folders(message_id,folder_id,date,uid) VALUES(2,2,1,123);").unwrap();
    }
    crate::actions::move_to_folder(&db,1,2,0).unwrap();
    let (mut session,_) = server().await;
    run_ops(&db,&mut session,1).await.unwrap();
    let c = db::lock(&db);
    assert_eq!(db::placement(&c,1).unwrap().unwrap().4,Some(125));
    assert_eq!(db::placement(&c,2).unwrap().unwrap().4,Some(123));
}

#[tokio::test]
async fn empty_folder_needs_a_complete_search_before_pruning() {
    let db = mailbox();
    for (status, data) in [("NO", ""), ("OK", "")] {
        let (mut session,_) = snapshot_server(0,status,data).await;
        assert!(sync_folder(&db,&mut session,(1,false),1,"Trash","Trash",&Silent).await.is_err());
        assert!(db::location(&db::lock(&db),1).unwrap().is_some());
    }
    let (mut session,_) = snapshot_server(0,"OK","* SEARCH\r\n").await;
    sync_folder(&db,&mut session,(1,false),1,"Trash","Trash",&Silent).await.unwrap();
    assert!(db::location(&db::lock(&db),1).unwrap().is_none());
}

async fn scripted(mut reply: impl FnMut(&str) -> String + Send + 'static) -> (Session,Arc<Mutex<Vec<String>>>) {
    let (client, remote) = tokio::io::duplex(8192);
    let log = Arc::new(Mutex::new(Vec::new()));
    let heard = log.clone();
    tokio::spawn(async move {
        let (r,mut w) = tokio::io::split(remote);
        let mut lines = BufReader::new(r).lines();
        w.write_all(b"* OK ready\r\n").await.unwrap();
        while let Ok(Some(line)) = lines.next_line().await {
            let (tag,cmd) = line.split_once(' ').unwrap();
            if !cmd.starts_with("LOGIN") { heard.lock().unwrap().push(cmd.into()); }
            let data = reply(cmd);
            w.write_all(format!("{data}{tag} OK done\r\n").as_bytes()).await.unwrap();
        }
    });
    let mut c = async_imap::Client::new(Box::new(client) as Box<dyn imap::IoStream>);
    c.read_response().await.unwrap();
    (c.login("test","test").await.map_err(|e|e.0).unwrap(),log)
}

fn header(uid: u32) -> String {
    let h = "Message-ID: <same@example.test>\r\n\r\n";
    format!("* 1 FETCH (UID {uid} BODY[HEADER] {{{}}}\r\n{h})\r\n", h.len())
}

#[tokio::test]
async fn identical_message_ids_are_not_proof_of_draft_ownership() {
    let (mut session,log) = scripted(|cmd| {
        if cmd.starts_with("UID SEARCH") { return "* SEARCH 1 2\r\n".into(); }
        if cmd.starts_with("UID FETCH") { return header(1) + &header(2); }
        String::new()
    }).await;
    crate::drafts::remove_copies(&mut session,"Drafts","same@example.test",None).await.unwrap();
    assert!(log.lock().unwrap().iter().all(|cmd| !cmd.contains("STORE")));
}

#[tokio::test]
async fn partial_fetch_saves_the_verified_subset() {
    let db = mailbox();
    let (mut session,_) = snapshot_server(2,"OK","* SEARCH 7 8\r\n").await;
    assert!(sync_folder(&db,&mut session,(1,false),1,"Trash","Trash",&Silent).await.is_err());
    let c = db::lock(&db);
    assert!(db::local_uids(&c,1).unwrap().contains(&7));
    assert!(!db::folder_imported(&c,1).unwrap());
}

async fn listing(include_trash: bool) -> (Session,Arc<Mutex<Vec<String>>>) {
    scripted(move |cmd| {
        if cmd.starts_with("LIST") {
            let mut list = "* LIST () \"/\" \"INBOX\"\r\n".to_string();
            if include_trash { list.push_str("* LIST (\\Trash) \"/\" \"Trash\"\r\n"); }
            return list;
        }
        if cmd.starts_with("SELECT") { return "* 0 EXISTS\r\n* OK [UIDVALIDITY 42] same\r\n".into(); }
        if cmd.starts_with("UID SEARCH") { return "* SEARCH\r\n".into(); }
        if cmd.starts_with("CAPABILITY") { return "* CAPABILITY IMAP4rev1\r\n".into(); }
        String::new()
    }).await
}

#[tokio::test]
async fn one_successful_short_list_keeps_cached_mail() {
    let db = mailbox();
    let (mut session,_) = listing(false).await;
    let _ = sync_headers(&db,&mut session,1,&Silent).await;
    assert!(db::location(&db::lock(&db),1).unwrap().is_some());
    let (mut session,_) = listing(true).await;
    sync_headers(&db,&mut session,1,&Silent).await.unwrap();
    assert!(db::location(&db::lock(&db),1).unwrap().is_none());
}

#[tokio::test]
async fn vanished_body_cannot_prevent_later_folder_reconciliation() {
    let db = mailbox();
    let (mut session,log) = listing(true).await;
    let _ = sync_headers(&db,&mut session,1,&Silent).await;
    assert_eq!(log.lock().unwrap().iter().filter(|c| c.starts_with("UID SEARCH")).count(),2);
    assert!(db::location(&db::lock(&db),1).unwrap().is_none());
}

#[tokio::test]
async fn undo_during_select_cannot_acknowledge_a_move_that_runs() {
    let db = mailbox();
    let dst = db::upsert_folder(&db::lock(&db),1,"INBOX","Inbox","inbox").unwrap();
    let op = crate::actions::move_to_folder(&db,1,dst,0).unwrap().unwrap();
    let other = db.clone();
    let (mut session,log) = scripted(move |cmd| {
        if cmd.starts_with("SELECT") {
            assert!(!crate::actions::undo(&other,op).unwrap());
            return "* OK [UIDVALIDITY 42] same\r\n".into();
        }
        String::new()
    }).await;
    run_ops(&db,&mut session,1).await.unwrap();
    assert!(log.lock().unwrap().iter().any(|cmd| cmd.starts_with("UID MOVE")));
}

#[tokio::test]
async fn gmail_labels_never_touch_a_reused_uid() {
    let db = mailbox();
    db::enqueue_op(&db::lock(&db),1,db::GMAIL_LABELS,&serde_json::json!({"id":1,"srcPath":"Trash","uid":7}),0).unwrap();
    let (mut session,log) = scripted(|cmd| {
        if cmd.starts_with("SELECT") { return "* OK [UIDVALIDITY 99] changed\r\n".into(); }
        if cmd.starts_with("UID FETCH") { return "* 1 FETCH (UID 7 X-GM-LABELS (Private))\r\n".into(); }
        String::new()
    }).await;
    run_ops(&db,&mut session,1).await.unwrap();
    assert!(log.lock().unwrap().iter().all(|cmd| !cmd.contains("STORE")));
}

#[tokio::test]
async fn undo_while_a_previous_command_runs_cancels_the_snapshot_move() {
    let db = mailbox();
    let dst = db::upsert_folder(&db::lock(&db),1,"INBOX","Inbox","inbox").unwrap();
    db::enqueue_op(&db::lock(&db),1,"flag",&serde_json::json!({"srcPath":"Trash","uid":9,"flag":"\\Seen","on":true}),0).unwrap();
    let op = crate::actions::move_to_folder(&db,1,dst,0).unwrap().unwrap();
    let other = db.clone();
    let (mut session,log) = scripted(move |cmd| {
        if cmd.starts_with("UID STORE") { assert!(crate::actions::undo(&other,op).unwrap()); }
        if cmd.starts_with("SELECT") { return "* OK [UIDVALIDITY 42] same\r\n".into(); }
        String::new()
    }).await;
    run_ops(&db,&mut session,1).await.unwrap();
    assert!(log.lock().unwrap().iter().all(|cmd| !cmd.starts_with("UID MOVE")));
    assert_eq!(db::location(&db::lock(&db),1).unwrap().unwrap().uid,7);
}

#[tokio::test]
async fn direct_flags_never_touch_a_reused_uid() {
    let (mut session,log) = server().await;
    store_flag_checked(&mut session,"Trash",7,Some(42),"\\Seen",true).await.unwrap();
    assert!(log.lock().unwrap().iter().all(|cmd| !cmd.contains("STORE")));
}

#[tokio::test]
async fn a_large_read_queue_yields_to_headers_without_expanding_uid_sets() {
    let db = mailbox();
    for i in 1..=6 {
        let p = serde_json::json!({"srcPath":"Trash","uid":i,"uids":[i,i+100],"flag":"\\Seen","on":true});
        db::enqueue_op(&db::lock(&db),1,"flag",&p,0).unwrap();
    }
    let (mut session,log) = scripted(|cmd| {
        if cmd.starts_with("SELECT") { return "* OK [UIDVALIDITY 42] same\r\n".into(); }
        String::new()
    }).await;
    assert!(run_before_headers(&db,&mut session,1).await.unwrap());
    let log = log.lock().unwrap();
    assert!(log.iter().any(|cmd| cmd.starts_with("UID STORE 1,101 ")));
    assert_eq!(log.iter().filter(|cmd| cmd.starts_with("SELECT")).count(),4);
}

#[tokio::test]
async fn draft_cleanup_requires_the_marker_even_on_an_exact_header_hit() {
    let owner = "0123456789abcdef0123456789abcdef";
    let (mut session,log) = scripted(move |cmd| {
        if cmd.starts_with("UID SEARCH") { return "* SEARCH 1 2\r\n".into(); }
        if cmd.starts_with("UID FETCH") {
            let h = format!("X-HankoMail-Draft: {owner}\r\nMessage-ID: <same@example.test>\r\n\r\n");
            return header(1) + &format!("* 2 FETCH (UID 2 BODY[HEADER] {{{}}}\r\n{h})\r\n",h.len());
        }
        String::new()
    }).await;
    crate::drafts::remove_copies(&mut session,"Drafts","same@example.test",Some((owner,None))).await.unwrap();
    let log = log.lock().unwrap();
    assert!(log.iter().any(|cmd| cmd == "UID EXPUNGE 2"));
    assert!(log.iter().all(|cmd| !cmd.starts_with("UID STORE 1")));
}

mod safeguards;
mod delivery;
mod draft_cleanup;
