use super::*;
use rusqlite::Connection;

fn setup() -> Connection {
    let c = crate::store::open_in_memory().unwrap();
    c.execute_batch("INSERT INTO accounts (id,address,kind) VALUES (1,'a@example.test','imap');
        INSERT INTO folders(id,account_id,path,name,role,uid_validity) VALUES
        (1,1,'INBOX','Inbox','inbox',42),(2,1,'Trash','Trash','trash',43),(3,1,'Sent','Sent','sent',44);
        INSERT INTO messages(id,account_id,date,unread,from_address,pinned,message_id) VALUES
        (1,1,1,1,'a@example.test',0,'one'),(2,1,2,0,'a@example.test',1,'two'),(3,1,3,1,'b@example.test',0,'three');
        INSERT INTO message_folders(message_id,folder_id,date,uid) VALUES (1,1,1,7),(2,1,2,8),(3,3,3,9);").unwrap();
    c
}

#[test]
fn confirmation_cannot_be_upgraded_to_permanent_deletion() {
    let c = setup();
    move_local(&c,1,2,Some(12)).unwrap();
    assert!(crate::actions::delete_checked(&c,1,1,false,0).is_err());
    assert!(placement(&c,1).unwrap().is_some());
}

#[test]
fn claiming_excludes_cancellation_and_filing_excludes_resending() {
    let c = setup();
    let id = queue(&c);
    assert!(!restore_outgoing(&c,id,999).unwrap());
    assert_eq!(claim_outgoing(&c,id).unwrap(), Some(false));
    assert!(!take_back_outgoing(&c,id).unwrap());
    awaiting_filing(&c,id,20).unwrap();
    assert!(list_outbox(&c).unwrap().is_empty());
    assert!(due_outgoing(&c,19).unwrap().is_empty());
    assert_eq!(claim_outgoing(&c,id).unwrap(), Some(true));
    assert!(!send_outgoing_now(&c,id,0).unwrap());
}

fn queue(c: &Connection) -> i64 {
    queue_outgoing(c, 1, b"mail", "a@example.test", &[], "", "", 0).unwrap()
}

#[test]
fn old_delivery_cannot_remove_a_replacement() {
    let c = setup();
    let old = queue(&c);
    assert!(take_back_outgoing(&c, old).unwrap());
    let new = queue(&c);
    assert!(!remove_outgoing(&c, old).unwrap());
    assert_eq!(list_outbox(&c).unwrap()[0].id, new);
}

#[test]
fn old_upload_cannot_finish_the_next_draft_edit() {
    let c = setup();
    queue_draft_upload(&c, 1, 7, 0).unwrap();
    let old = due_ops(&c, 1, 0).unwrap()[0].id;
    queue_draft_upload(&c, 1, 7, 0).unwrap();
    assert!(!remove_op(&c, old).unwrap());
    assert_eq!(due_ops(&c, 1, 0).unwrap().len(), 1);
}

#[test]
fn queued_expunge_binds_source_generation() {
    let c = setup();
    enqueue_op(&c, 1, "expunge", &serde_json::json!({"srcPath":"Trash","uid":7}), 0).unwrap();
    assert_eq!(due_ops(&c, 1, 0).unwrap()[0].payload["uidValidity"], 43);
    set_folder_uid_validity(&c, 2, Some(99)).unwrap();
    assert!(pending_move_uids(&c, 1, "Trash").unwrap().is_empty());
}

#[test]
fn pending_move_cannot_capture_an_unrelated_arrival() {
    let c = setup();
    move_local(&c, 1, 2, None).unwrap();
    enqueue_op(&c, 1, "move", &serde_json::json!({"messageId":1,"srcPath":"INBOX","uid":7}), 0).unwrap();
    bind_moved(&c, 1, "Trash", 44, 123).unwrap();
    assert_eq!(placement(&c,1).unwrap().unwrap().4,None);
    bind_moved(&c, 1, "Trash", 43, 125).unwrap();
    assert_eq!(placement(&c,1).unwrap().unwrap().4,Some(125));
}

#[test]
fn marking_sent_read_leaves_inbox_and_future_arrivals_unread() {
    let c = setup();
    mark_folder_read(&c, ALL_SENT).unwrap();
    assert_eq!(list_ids(&c, 1,None,Some("unread"),100).unwrap(), [1]);
    assert!(list_ids(&c, 3,None,Some("unread"),100).unwrap().is_empty());
    let ops = due_ops(&c, 1, 100).unwrap();
    assert_eq!(ops[0].payload["uid"], 9);
}

#[test]
fn screened_pin_is_excluded_from_inbox() {
    let c = setup();
    assert!(filtered_pins(&c,1,None,Some("unread")).unwrap().is_empty());
    c.execute("UPDATE messages SET screened=1 WHERE id=2", []).unwrap();
    assert!(list_pinned(&c, 1, None).unwrap().is_empty());
}

#[test]
fn search_can_reach_older_matches() {
    let c = setup();
    c.execute_batch("WITH RECURSIVE n(i) AS (SELECT 10 UNION ALL SELECT i+1 FROM n WHERE i<310)
        INSERT INTO messages(id,account_id,date,unread) SELECT i,1,i,1 FROM n;
        INSERT INTO message_folders(message_id,folder_id,date) SELECT id,1,date FROM messages WHERE id>=10;").unwrap();
    let page = |offset| search_page(&c, "in:inbox is:unread", &Default::default(), offset)
        .unwrap().into_iter().take(300);
    let found: Vec<_> = page(0).chain(page(300)).collect();
    assert_eq!(found.len(), 302);
}

#[test]
fn incoming_mail_cannot_reuse_an_in_flight_message_id() {
    let c = setup();
    delete_message(&c, 3).unwrap();
    let h = crate::parse::parse_header(b"Subject: New\r\n\r\n");
    let id = insert_message(&c, &NewMessage {account_id:1,folder_id:1,uid:Some(10),header:&h,fallback_date:3,size:10,unread:true,flagged:false}).unwrap();
    assert_ne!(id, 3);
}


#[test]
fn pop_deletion_respects_disabled_preference() {
    let c = setup();
    c.execute_batch("UPDATE accounts SET kind='pop3'; UPDATE message_folders SET folder_id=2 WHERE message_id=1;
        INSERT INTO pop3_messages(account_id,uid,message_id) VALUES(1,'u',1)").unwrap();
    set_delete_from_server(&c,1,true).unwrap();
    assert_eq!(server_deletions(&c,1).unwrap(), ["u"]);
    set_delete_from_server(&c,1,false).unwrap();
    assert!(server_deletions(&c,1).unwrap().is_empty());
}

#[test]
fn reused_pop_uid_preserves_both_originals() {
    let mut c = setup();
    let raw = b"Subject: Old\r\n\r\nold";
    let header = crate::parse::parse_header(raw);
    let old = store_pop3_download(&mut c,1,1,"u",raw,&header,1).unwrap();
    mark_off_server(&c,1,&["u".into()]).unwrap();
    let new = store_pop3_download(&mut c,1,1,"u",b"new",&header,2).unwrap();
    assert_eq!(pop3_original(&mut c,old).unwrap().unwrap(), raw);
    assert_eq!(pop3_original(&mut c,new).unwrap().unwrap(), b"new");
}

#[test]
fn edit_or_cancel_cannot_lose_the_only_copy() {
    let c = setup();
    let mail = crate::smtp::Built { raw: b"body".to_vec(), mail_from:"a@example.test".into(), recipients:vec![] };
    assert!(queue_editable(&c,1,&mail,"","",1,None,"invalid").is_err());
    assert!(list_outbox(&c).unwrap().is_empty());
    let (id,copy) = queue_editable(&c,1,&mail,"","",1,None,r#"{"html":"content"}"#).unwrap();
    assert!(restore_outgoing(&c,id,copy).unwrap());
    assert!(list_outbox(&c).unwrap().is_empty());
    assert_eq!(draft(&c,copy).unwrap().unwrap().1,r#"{"html":"content"}"#);
    save_draft(&c,Some(copy),1,"{}","edited@example.test",1).unwrap();
    assert_eq!(draft(&c,copy).unwrap().unwrap().2.as_deref(),Some("edited@example.test"));
}
