use super::*;

async fn report(state: AppState, files: bool) -> (Answer, Got) {
    db::set_setting(&state.conn(), "ai_files", if files { "on" } else { "off" }).unwrap();
    let (server, got) = model(|n, _| match n {
        0 => Says::Calls("financial_report", json!({"year":2026,"quarter":3,"basis":"invoice"})),
        _ => Says::Text(json!({"rows":[
            {"message":1,"flow":"expense","category":"Office","date":"2026-07-14","gross":"EUR 24.00"}
        ]}).to_string()),
    }).await;
    let q = Question { question:"Q3 2026 report by invoice date".into(), ..Question::default() };
    (answer(&line(&state, &server, "q"), q, &Silent).await.unwrap(), got)
}

#[tokio::test]
async fn keeps_an_undated_invoice_visible_alongside_a_verified_sibling() {
    let c = empty();
    add(&c, Mail { id:1, day:"2026-07-14", body:"See attached.", thread:"docs",
        from:LENA, to:"Katy Reid", subject:"Documents", folder:10 });
    attach(&c, 1, "undated.pdf", Some(1), "Invoice B-500. Due 2026-07-14. Total EUR 85.00.");
    attach(&c, 1, "complete.pdf", Some(1), "Invoice date 2026-07-14. Total EUR 24.00.");
    let (a, got) = report(AppState::new(c), true).await;
    assert!(a.text.contains("Expenses EUR 24.00") && !got.texts().join(" ").contains("B-500"));
    assert!(a.incomplete.is_some() && a.text.contains("missing transaction date"), "{}", a.text);
}

#[tokio::test]
async fn a_hit_on_credit_alone_does_not_make_a_verified_report_partial() {
    let c = empty();
    for (id, body) in [(1,"Invoice date 2026-07-14. Total EUR 24.00."),(2,"Credit for the photos goes to the editorial team.")] {
        add(&c, Mail { id, day:"2026-07-14", body, thread:"docs",
            from:LENA, to:"Katy Reid", subject:"Documents", folder:10 });
    }
    let (a, _) = report(AppState::new(c), true).await;
    assert!(a.incomplete.is_none() && a.sources.len() == 1, "{}", a.text);
}

#[tokio::test]
async fn distinguishes_scans_locked_and_waiting_pdfs_even_when_the_filename_has_no_extension() {
    for files in [true, false] {
        let c = empty();
        for (id, status) in [(1,"scan"), (2,"locked"), (3,"waiting")] {
            add(&c, Mail { id, day:"2026-07-14", body:"See attached.", thread:"files",
                from:LENA, to:"Katy Reid", subject:"Documents", folder:10 });
            c.execute("INSERT INTO attachments (message_id,name,mime_type,text_status)
                VALUES (?1,'Personal','application/pdf',?2)", rusqlite::params![id,status]).unwrap();
        }
        let (a, got) = report(AppState::new(c), files).await;
        assert_eq!(got.texts().len(), 1);
        assert_eq!(a.incomplete.is_some(), files, "{}", a.text);
        assert_eq!(a.sources.len(), if files {3} else {0});
        for reason in ["Image-only", "Password-protected", "Waiting for download"] {
            assert_eq!(a.text.contains(reason), files, "{}", a.text);
        }
    }
}

#[tokio::test]
async fn explains_when_an_invoice_pdf_cannot_be_read_because_attachment_access_is_off() {
    let c = empty();
    add(&c, Mail { id:1, day:"2026-07-14", body:"See attached invoice.", thread:"docs",
        from:LENA, to:"Katy Reid", subject:"Invoice", folder:10 });
    attach(&c, 1, "private.pdf", Some(1), "Invoice date 2026-07-14. Total EUR 24.00.");
    let (a, got) = report(AppState::new(c), false).await;
    assert_eq!(got.texts().len(), 1);
    assert!(a.incomplete.is_some() && a.text.contains("attachment access is off"), "{}", a.text);
    assert!(!a.text.contains("24.00") && !a.text.contains("private.pdf"));
}

#[tokio::test]
async fn an_unsupported_model_keeps_the_report_and_skips_private_scans() {
    let c = empty();
    add(&c, Mail { id:1, day:"2026-07-14", body:"Invoice date 2026-07-14. Total EUR 24.00.", thread:"docs",
        from:LENA, to:"Katy Reid", subject:"Invoice", folder:10 });
    attach(&c, 1, "scan.pdf", Some(1), "");
    c.execute_batch("UPDATE attachments SET text_status='scan'").unwrap();
    db::set_setting(&c, "ai_files", "on").unwrap();
    let state = AppState::new(c);
    let (server, got) = model(|n, _| match n {
        0 => Says::Calls("financial_report", json!({"year":2026,"quarter":3,"basis":"invoice"})),
        1 => Says::Text(json!({"rows":[
            {"message":1,"flow":"expense","category":"Office","date":"2026-07-14","gross":"EUR 24.00"}
        ]}).to_string()),
        _ => Says::Refuses("text only"),
    }).await;
    let tell = |event| if let crate::ai::answer::Told::Review(r) = event {
        assert_eq!(r.scan.as_ref().unwrap().stage, "probe");
        state.ai_calls.decide_scan(&r.token, r.number, true);
    };
    let line = line(&state, &server, "q").telling(&tell);
    let q = Question { question:"Q3 2026 report by invoice date".into(), ..Question::default() };
    let a = answer(&line, q, &Silent).await.unwrap();
    assert!(a.text.contains("Expenses EUR 24.00") && a.text.contains("scans stayed private"), "{}", a.text);
    assert!(a.incomplete.is_some());
    assert_eq!(got.bodies.lock().unwrap().len(), 3);
}
