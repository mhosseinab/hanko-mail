use super::*;

async fn answering(mut reply: impl FnMut(&str) -> (String,&'static str) + Send + 'static) -> (Session,Arc<Mutex<Vec<String>>>) {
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
            let (data,status) = reply(cmd);
            w.write_all(format!("{data}{tag} {status} done\r\n").as_bytes()).await.unwrap();
        }
    });
    let mut c = async_imap::Client::new(Box::new(client) as Box<dyn imap::IoStream>);
    c.read_response().await.unwrap();
    (c.login("test","test").await.map_err(|e|e.0).unwrap(),log)
}

fn same_generation(cmd: &str) -> Option<(String,&'static str)> {
    cmd.starts_with("SELECT").then(|| ("* OK [UIDVALIDITY 42] same\r\n".into(),"OK"))
}

fn queued(db: &Db) -> i64 {
    db::lock(db).query_row("SELECT count(*) FROM pending_ops",[],|r| r.get(0)).unwrap()
}

#[tokio::test]
async fn delivery_removal_works_without_uid_expunge() {
    let db = mailbox();
    db::enqueue_op(&db::lock(&db),1,"expunge",&serde_json::json!({"srcPath":"Trash","uid":7}),0).unwrap();
    let (mut session,log) = answering(|cmd| same_generation(cmd).unwrap_or_else(|| {
        if cmd.starts_with("UID EXPUNGE") { return (String::new(),"BAD"); }
        (String::new(),"OK")
    })).await;
    run_ops(&db,&mut session,1).await.unwrap();
    assert!(log.lock().unwrap().iter().any(|cmd| cmd == "EXPUNGE"));
    assert_eq!(queued(&db),0);
}

#[tokio::test]
async fn delivery_copy_is_not_repeated_when_removal_fails() {
    let db = mailbox();
    db::lock(&db).execute_batch("INSERT INTO folders(id,account_id,path,name,role,uid_validity) VALUES(2,1,'INBOX','Inbox','inbox',43);").unwrap();
    crate::actions::move_to_folder(&db,1,2,0).unwrap();
    let mut stores = 0;
    let (mut session,log) = answering(move |cmd| same_generation(cmd).unwrap_or_else(|| {
        if cmd.starts_with("UID MOVE") { return (String::new(),"BAD"); }
        if cmd.starts_with("UID COPY") { return ("* OK [COPYUID 43 7 125] copied\r\n".into(),"OK"); }
        if cmd.starts_with("UID STORE") { stores += 1; if stores == 1 { return (String::new(),"NO"); } }
        (String::new(),"OK")
    })).await;
    run_ops(&db,&mut session,1).await.unwrap();
    run_ops(&db,&mut session,1).await.unwrap();
    let log = log.lock().unwrap();
    assert_eq!(log.iter().filter(|cmd| cmd.starts_with("UID COPY")).count(),1);
    assert_eq!(log.iter().filter(|cmd| cmd.starts_with("UID STORE")).count(),2);
    assert_eq!(db::placement(&db::lock(&db),1).unwrap().unwrap().4,Some(125));
    assert_eq!(queued(&db),0);
}

#[tokio::test]
async fn delivery_legacy_operation_is_not_reported_as_done() {
    let db = mailbox();
    db::lock(&db).execute("INSERT INTO pending_ops(id,account_id,kind,payload,not_before)
        VALUES(50,1,'expunge','{\"srcPath\":\"Trash\",\"uid\":7}',0)",[]).unwrap();
    let (mut session,log) = answering(|cmd| same_generation(cmd).unwrap_or_else(|| (String::new(),"OK"))).await;
    run_ops(&db,&mut session,1).await.unwrap();
    assert!(log.lock().unwrap().iter().all(|cmd| !cmd.contains("STORE") && !cmd.contains("EXPUNGE")));
    let error: Option<String> = db::lock(&db).query_row("SELECT last_error FROM pending_ops WHERE id=50",[],|r| r.get(0)).unwrap();
    assert!(error.is_some());
}

#[tokio::test]
async fn delivery_one_moved_message_does_not_block_its_batch() {
    let db = mailbox();
    db::lock(&db).execute_batch("INSERT INTO messages(id,account_id,date) VALUES(2,1,2);
        INSERT INTO message_folders(message_id,folder_id,date,uid) VALUES(2,1,2,8);").unwrap();
    let body = |seq: u32, uid: u32| { let m = "Subject: made up\r\n\r\nhello\r\n"; format!("* {seq} FETCH (UID {uid} BODY[] {{{}}}\r\n{m})\r\n", m.len()) };
    let (mut session,_) = answering(move |cmd| if cmd.starts_with("UID FETCH") { (body(1,99)+&body(2,8),"OK") } else { (String::new(),"OK") }).await;
    let _ = fetch_selected(&db,&mut session,("Trash",Some(42)),&[(1,99),(2,8)],&Silent,None).await;
    assert!(!db::has_body(&db::lock(&db),1).unwrap());
    assert!(db::has_body(&db::lock(&db),2).unwrap());
}
