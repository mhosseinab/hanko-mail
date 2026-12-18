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
