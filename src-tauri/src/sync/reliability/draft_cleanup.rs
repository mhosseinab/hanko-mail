use super::*;
use tokio::io::AsyncReadExt;

const OWNER: &str = "0123456789abcdef0123456789abcdef";

/// A server that also takes APPEND's literal.
async fn drafts_server(mut reply: impl FnMut(&str) -> String + Send + 'static) -> (Session,Arc<Mutex<Vec<String>>>) {
    let (client, remote) = tokio::io::duplex(65536);
    let log = Arc::new(Mutex::new(Vec::new()));
    let heard = log.clone();
    tokio::spawn(async move {
        let (r,mut w) = tokio::io::split(remote);
        let mut r = BufReader::new(r);
        w.write_all(b"* OK ready\r\n").await.unwrap();
        loop {
            let mut line = String::new();
            if r.read_line(&mut line).await.unwrap_or(0) == 0 { break; }
            let (tag,cmd) = line.trim_end().split_once(' ').unwrap();
            let (tag,cmd) = (tag.to_owned(),cmd.to_owned());
            if !cmd.starts_with("LOGIN") { heard.lock().unwrap().push(cmd.clone()); }
            if cmd.starts_with("APPEND") {
                let n: usize = cmd.rsplit('{').next().unwrap().trim_end_matches('}').parse().unwrap();
                w.write_all(b"+ go\r\n").await.unwrap();
                let mut literal = vec![0; n + 2];
                r.read_exact(&mut literal).await.unwrap();
            }
            let data = reply(&cmd);
            w.write_all(format!("{data}{tag} OK done\r\n").as_bytes()).await.unwrap();
        }
    });
    let mut c = async_imap::Client::new(Box::new(client) as Box<dyn imap::IoStream>);
    c.read_response().await.unwrap();
    (c.login("test","test").await.map_err(|e|e.0).unwrap(),log)
}

fn copy(uid: u32, owner: Option<&str>) -> String {
    let marker = owner.map(|o| format!("X-HankoMail-Draft: {o}\r\n")).unwrap_or_default();
    let h = format!("{marker}Message-ID: <d@example.test>\r\n\r\n");
    format!("* 1 FETCH (UID {uid} BODY[HEADER] {{{}}}\r\n{h})\r\n", h.len())
}

fn stored(log: &Arc<Mutex<Vec<String>>>, uid: u32) -> bool {
    log.lock().unwrap().iter().any(|cmd| cmd.starts_with(&format!("UID STORE {uid} ")))
}

#[tokio::test]
async fn delivery_older_draft_copies_are_removed_without_uidnext() {
    let db = mailbox();
    {
        let c = db::lock(&db);
        c.execute("INSERT INTO folders(account_id,path,name,role) VALUES(1,'Drafts','Drafts','drafts')",[]).unwrap();
        let id = db::save_draft(&c,None,1,"{}","d@example.test",1).unwrap();
        c.execute("UPDATE drafts SET owner=?1 WHERE id=?2",rusqlite::params![OWNER,id]).unwrap();
        db::queue_draft_upload(&c,1,id,0).unwrap();
    }
    // The server reports no UIDNEXT; 9 is the copy just appended.
    let (mut session,log) = drafts_server(|cmd| {
        if cmd.starts_with("SELECT") { return "* OK [UIDVALIDITY 42] no next\r\n".into(); }
        if cmd.starts_with("UID SEARCH") { return "* SEARCH 3 5 9\r\n".into(); }
        if cmd.starts_with("UID FETCH") { return copy(3,Some(OWNER)) + &copy(5,Some(OWNER)) + &copy(9,Some(OWNER)); }
        String::new()
    }).await;
    run_ops(&db,&mut session,1).await.unwrap();
    assert!(stored(&log,3) && stored(&log,5));
    assert!(!stored(&log,9));
    assert!(db::due_ops(&db::lock(&db),1,0).unwrap().is_empty());
}

async fn discard_legacy(search: &'static str, fetch: String) -> (Db,Arc<Mutex<Vec<String>>>) {
    let db = mailbox();
    {
        let c = db::lock(&db);
        c.execute_batch("INSERT INTO folders(account_id,path,name,role) VALUES(1,'Drafts','Drafts','drafts');
            INSERT INTO drafts(id,account_id,content,message_id,updated_at) VALUES(5,1,'{}','d@example.test',1);").unwrap();
        assert_eq!(db::delete_draft(&c,5).unwrap(),Some(1));
    }
    let (mut session,log) = drafts_server(move |cmd| {
        if cmd.starts_with("SELECT") { return "* OK [UIDVALIDITY 42] same\r\n".into(); }
        if cmd.starts_with("UID SEARCH") { return search.into(); }
        if cmd.starts_with("UID FETCH") { return fetch.clone(); }
        String::new()
    }).await;
    run_ops(&db,&mut session,1).await.unwrap();
    assert!(db::due_ops(&db::lock(&db),1,0).unwrap().is_empty());
    (db,log)
}

#[tokio::test]
async fn delivery_discarded_legacy_draft_removes_its_single_server_copy() {
    // A marked copy belongs to a newer draft and is not the legacy one.
    let (_,log) = discard_legacy("* SEARCH 4 6\r\n", copy(4,None) + &copy(6,Some(OWNER))).await;
    assert!(stored(&log,4));
    assert!(!stored(&log,6));
}

#[tokio::test]
async fn delivery_discarded_legacy_draft_leaves_ambiguous_copies() {
    let (_,log) = discard_legacy("* SEARCH 4 6\r\n", copy(4,None) + &copy(6,None)).await;
    assert!(!stored(&log,4) && !stored(&log,6));
}
