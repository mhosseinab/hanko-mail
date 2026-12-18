use super::*;

#[test]
fn safeguard_undo_cannot_bind_an_old_uid_after_a_reset() {
    let db = mailbox();
    let dst = db::upsert_folder(&db::lock(&db),1,"INBOX","Inbox","inbox").unwrap();
    let op = crate::actions::move_to_folder(&db,1,dst,0).unwrap().unwrap();
    check_uid_validity(&db,1,Some(99)).unwrap();
    db::lock(&db).execute_batch("INSERT INTO messages(id,account_id,date) VALUES(2,1,2);
        INSERT INTO message_folders(message_id,folder_id,date,uid) VALUES(2,1,2,7);").unwrap();
    assert!(!crate::actions::undo(&db,op).unwrap());
    let c = db::lock(&db);
    assert_eq!(db::placement(&c,1).unwrap().unwrap().4,None);
    assert_eq!(db::location(&c,2).unwrap().unwrap().uid,7);
    assert!(db::get_op(&c,op).unwrap().is_some());
}

#[tokio::test]
async fn safeguard_stale_upload_does_not_read_another_accounts_draft() {
    let db = mailbox();
    let content = r#"{"to":"recipient@example.test","html":"example"}"#;
    let id = {
        let c = db::lock(&db);
        c.execute_batch("INSERT INTO accounts(id,address,kind) VALUES(2,'b@example.test','imap');
            INSERT INTO folders(account_id,path,name,role) VALUES(1,'Drafts','Drafts','drafts'),(2,'Drafts','Drafts','drafts');").unwrap();
        db::enqueue_op(&c,1,"flag",&serde_json::json!({"srcPath":"Trash","uid":9,"flag":"\\Seen","on":true}),0).unwrap();
        let id = db::save_draft(&c,None,1,content,"test@example.test",1).unwrap();
        db::queue_draft_upload(&c,1,id,0).unwrap();
        id
    };
    let other = db.clone();
    let (mut session,log) = scripted(move |cmd| {
        if cmd.starts_with("UID STORE") {
            let c = db::lock(&other);
            db::save_draft(&c,Some(id),2,content,"test@example.test",2).unwrap();
            db::queue_draft_upload(&c,2,id,0).unwrap();
        }
        if cmd.starts_with("SELECT") { return "* OK [UIDVALIDITY 42] same\r\n".into(); }
        String::new()
    }).await;
    run_ops(&db,&mut session,1).await.unwrap();
    assert_eq!(db::due_ops(&db::lock(&db),2,0).unwrap().len(),1);
    assert!(log.lock().unwrap().iter().all(|cmd| !cmd.contains("Drafts")));
}

#[tokio::test]
async fn safeguard_repeated_short_lists_do_not_clear_a_folder() {
    let db = mailbox();
    for _ in 0..3 {
        let (mut session,_) = listing(false).await;
        sync_headers(&db,&mut session,1,&Silent).await.unwrap();
        assert!(db::location(&db::lock(&db),1).unwrap().is_some());
    }
}

#[tokio::test]
async fn safeguard_missing_bodies_do_not_starve_older_mail_or_fail_headers() {
    let db = mailbox();
    db::lock(&db).execute_batch("UPDATE folders SET path='INBOX',role='inbox';
        UPDATE message_folders SET uid=1;
        WITH RECURSIVE n(i) AS (SELECT 2 UNION ALL SELECT i+1 FROM n WHERE i<61)
        INSERT INTO messages(id,account_id,date) SELECT i,1,i FROM n;
        INSERT INTO message_folders(message_id,folder_id,date,uid) SELECT id,1,date,id FROM messages WHERE id>1;").unwrap();
    let (mut session,_) = scripted(|cmd| {
        if cmd.starts_with("LIST") { return "* LIST () \"/\" \"INBOX\"\r\n".into(); }
        if cmd.starts_with("CAPABILITY") { return "* CAPABILITY IMAP4rev1\r\n".into(); }
        if cmd.starts_with("SELECT") { return "* 61 EXISTS\r\n* OK [UIDVALIDITY 42] same\r\n".into(); }
        if cmd.starts_with("UID SEARCH") {
            return format!("* SEARCH {}\r\n",(1..=61).map(|i|i.to_string()).collect::<Vec<_>>().join(" "));
        }
        if cmd.contains("BODY.PEEK[]") { return "* 1 FETCH (UID 1 BODY[] {5}\r\nhello)\r\n".into(); }
        String::new()
    }).await;
    sync_headers(&db,&mut session,1,&Silent).await.unwrap();
    assert_eq!(sync_bodies(&db,&mut session,1,400,0,&Silent).await.unwrap(),0);
    assert!(db::has_body(&db::lock(&db),1).unwrap());
}

#[tokio::test]
async fn safeguard_changed_sender_while_selecting_cancels_the_append() {
    let db = mailbox();
    let id = {
        let c = db::lock(&db);
        c.execute_batch("INSERT INTO accounts(id,address,kind) VALUES(2,'b@example.test','imap');
            INSERT INTO folders(account_id,path,name,role) VALUES(1,'Drafts','Drafts','drafts');").unwrap();
        let id = db::save_draft(&c,None,1,"{}","test@example.test",1).unwrap();
        db::queue_draft_upload(&c,1,id,0).unwrap();
        id
    };
    let other = db.clone();
    let (mut session,log) = scripted(move |cmd| {
        if cmd.starts_with("SELECT") {
            let c = db::lock(&other);
            db::save_draft(&c,Some(id),2,"{}","test@example.test",2).unwrap();
            db::queue_draft_upload(&c,2,id,0).unwrap();
            return "* OK [UIDVALIDITY 42] same\r\n".into();
        }
        String::new()
    }).await;
    run_ops(&db,&mut session,1).await.unwrap();
    assert_eq!(db::due_ops(&db::lock(&db),2,0).unwrap().len(),1);
    assert!(log.lock().unwrap().iter().all(|cmd| !cmd.starts_with("APPEND")));
}

#[test]
fn safeguard_undo_rejects_an_occupied_uid_even_without_a_reset() {
    let db = mailbox();
    let dst = db::upsert_folder(&db::lock(&db),1,"INBOX","Inbox","inbox").unwrap();
    let op = crate::actions::move_to_folder(&db,1,dst,0).unwrap().unwrap();
    db::lock(&db).execute_batch("INSERT INTO messages(id,account_id,date) VALUES(2,1,2);
        INSERT INTO message_folders(message_id,folder_id,date,uid) VALUES(2,1,2,7);").unwrap();
    assert!(!crate::actions::undo(&db,op).unwrap());
    assert_eq!(db::placement(&db::lock(&db),1).unwrap().unwrap().4,None);
}
