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

#[test]
fn same_message_id_does_not_hide_inbox_or_delete_unowned_drafts() {
    let c = setup();
    c.execute_batch("UPDATE folders SET role='drafts' WHERE id=3;
        UPDATE messages SET message_id='one' WHERE id=3;").unwrap();
    let id = save_draft(&c, None, 1, "{}", "one", 0).unwrap();
    assert!(list_ids(&c, 1,None,None,100).unwrap().contains(&1));
    assert!(list_ids(&c, 3,None,None,100).unwrap().contains(&3));
    delete_draft(&c, id).unwrap();
    assert!(placement(&c,3).unwrap().is_some());
}

#[test]
fn undo_recovers_picked_and_forwarded_parts_without_the_originals() {
    let c = setup();
    let built = crate::smtp::build(&crate::smtp::Outgoing {
        from_address:"a@example.test".into(), to:"b@example.test".into(),
        files: ["picked","forwarded"].map(|s| crate::smtp::FilePart {
            name: format!("{s}.txt"), mime_type:"text/plain".into(), data:s.as_bytes().to_vec()
        }).into(), ..Default::default()
    }).unwrap();
    let source = r#"{"attachments":["/gone/picked.txt"],"forwarded":{"messageId":999,"items":[{"index":1}]}}"#;
    let (id,copy) = queue_editable(&c,1,&built,"","",10,None,source).unwrap();
    assert!(restore_outgoing(&c,id,copy).unwrap());
    let json: serde_json::Value = serde_json::from_str(&draft(&c,copy).unwrap().unwrap().1).unwrap();
    assert_eq!(json["attachments"].as_array().unwrap().len(),2);
    assert!(json["forwarded"].is_null());
    for (i,expected) in ["picked","forwarded"].iter().enumerate() {
        let file = draft_file(&c,json["attachments"][i].as_str().unwrap()).unwrap();
        assert_eq!(file.data,expected.as_bytes());
    }
}

#[test]
fn corrupt_mime_keeps_the_last_copy_in_outbox() {
    let c = setup();
    let built = crate::smtp::Built { raw: vec![], mail_from:String::new(), recipients:vec![] };
    let (id,copy) = queue_editable(&c,1,&built,"","",10,None,r#"{"attachments":["gone"]}"#).unwrap();
    assert!(restore_outgoing(&c,id,copy).is_err());
    assert_eq!(list_outbox(&c).unwrap()[0].id,id);
}

#[test]
fn bulk_read_batches_only_target_uids() {
    let c = setup();
    c.execute_batch("WITH RECURSIVE n(i) AS (SELECT 10 UNION ALL SELECT i+1 FROM n WHERE i<1010)
        INSERT INTO messages(id,account_id,date,unread) SELECT i,1,i,1 FROM n;
        INSERT INTO message_folders(message_id,folder_id,date,uid) SELECT id,1,date,id FROM messages WHERE id>=10;").unwrap();
    mark_folder_read(&c,1).unwrap();
    let ops = due_ops(&c,1,100).unwrap();
    assert!(ops.len() <= 6);
    let uids: Vec<_> = ops.iter().flat_map(|op| op.payload["uids"].as_array().unwrap()).collect();
    assert_eq!(uids.len(),1002);
    assert!(!uids.iter().any(|uid| **uid == 8));
}

#[test]
fn offline_retry_keeps_original_generation() {
    let c = setup();
    set_folder_uid_validity(&c,1,Some(99)).unwrap();
    enqueue_op(&c,1,"flag",&serde_json::json!({"srcPath":"INBOX","uid":7,"uidValidity":42}),0).unwrap();
    assert_eq!(due_ops(&c,1,1).unwrap()[0].payload["uidValidity"],42);
}

#[test]
fn filing_retry_is_visible_and_cannot_submit_again() {
    let c = setup();
    let id = queue(&c);
    assert!(!retry_filing(&c,id,0).unwrap());
    awaiting_filing(&c,id,300).unwrap();
    let rows = outbox_with_filing(&c).unwrap();
    assert_eq!(rows[0].filing,Some(true));
    assert!(retry_filing(&c,id,0).unwrap());
    assert_eq!(due_outgoing(&c,0).unwrap()[0].id,id);
    assert_eq!(claim_outgoing(&c,id).unwrap(),Some(true));
}

#[test]
fn replaced_account_cannot_inherit_mail_being_prepared() {
    let state = crate::state::AppState::new(setup());
    let owner = crate::sessions::AccountOwner::new(&state.renewals,1);
    state.renewals.lock().unwrap().remove(&1);
    let c = lock(&state.db);
    let built = crate::smtp::Built { raw: vec![], mail_from:String::new(), recipients:vec![] };
    assert!(queue_for_owner(&c,&owner,&built,"","",10,None,"{}").is_err());
    assert!(list_outbox(&c).unwrap().is_empty());
    assert!(list_drafts(&c).unwrap().is_empty());
}

#[test]
fn label_undo_merges_against_current_storage() {
    let db = std::sync::Arc::new(std::sync::Mutex::new(setup()));
    let patch = |add| crate::actions::patch_label(&db,1,"Work",add).unwrap().1;
    assert_eq!(patch(true),Some(vec!["Work".to_string()]));
    assert_eq!(patch(true),None);
    set_categories(&lock(&db),1,&["Work".into(),"Private".into()]).unwrap();
    assert_eq!(patch(false),Some(vec!["Private".to_string()]));
}

#[test]
fn safeguard_discard_undo_restores_the_only_attachment() {
    let c = setup();
    let built = crate::smtp::build(&crate::smtp::Outgoing {
        from_address:"a@example.test".into(), to:"b@example.test".into(),
        files:vec![crate::smtp::FilePart {
            name:"document.txt".into(), mime_type:"text/plain".into(), data:b"abc".to_vec()
        }], ..Default::default()
    }).unwrap();
    let (job,id) = queue_editable(&c,1,&built,"","",10,None,r#"{"attachments":["/gone/document.txt"]}"#).unwrap();
    assert!(restore_outgoing(&c,job,id).unwrap());
    let content = draft(&c,id).unwrap().unwrap().1;
    let json: serde_json::Value = serde_json::from_str(&content).unwrap();
    let path = json["attachments"][0].as_str().unwrap();
    delete_draft(&c,id).unwrap();
    assert!(list_drafts(&c).unwrap().is_empty());
    assert!(draft_file(&c,path).is_err());
    let new = save_draft(&c,None,1,&content,"new",2).unwrap();
    assert_eq!(draft_file(&c,path).unwrap().data,b"abc");
    assert_eq!(c.query_row("SELECT draft_id FROM draft_files",[],|r|r.get::<_,i64>(0)).unwrap(),new);
}

#[test]
fn safeguard_quarantined_folder_cannot_shadow_current_sent_mail() {
    let c = setup();
    let active = upsert_folder(&c,1,"Sent Items","Sent Items","sent").unwrap();
    quarantine_missing(&c,1,&[1,2,active]).unwrap();
    assert_eq!(folder_by_role(&c,1,"sent").unwrap().unwrap().0,active);
    assert_eq!(folder_by_name(&c,1,"sent").unwrap(),Some(active));
    assert!(location(&c,3).unwrap().is_some());
}
