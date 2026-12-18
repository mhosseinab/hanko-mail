//! End-to-end accounting reports with made-up receipts and a scripted model.
use serde_json::{json, Value};

use crate::ai::answer::Answer;
use crate::ai::evaluation::{add, attach, empty, Mail, LENA};
use crate::ai::fake_model::{line, model, Got, Says};
use crate::ai::question::{answer, Question};
use crate::db;
use crate::state::AppState;
use crate::sync::Silent;

pub(in crate::ai) fn records() -> AppState {
    let conn = empty();
    for (id, day, body) in [
        (1, "2026-07-02", "Invoice A-101. Invoice date 2026-06-30. Paid on 2026-07-01. Total EUR 120.00. VAT EUR 20.00."),
        (2, "2026-07-03", "Receipt A-101. Paid on 2026-07-01. Total EUR 120.00. VAT EUR 20.00."),
        (3, "2026-10-02", "Payment received on 2026-09-30 for S-302. Total EUR 600.00. Tax EUR 100.00."),
        (4, "2026-09-30", "Invoice date 2026-09-30. D-404. Paid on 2026-10-01. Total EUR 300.00."),
        (5, "2026-07-12", "Refund received on 2026-07-12. Credit R-005 for EUR 12.00 including VAT EUR 2.00."),
        (6, "2026-08-03", "Receipt for travel. Paid on 03.08.2026. USD 24.50."),
        (7, "2026-07-01", "Invoice date 2026-07-01. Private payment EUR 900."),
        (8, "2026-09-25", "Invoice X-811. Due 2026-09-30. EUR 700.00."),
        (9, "2026-09-28", "See attached invoice."),
    ] {
        add(&conn, Mail { id, day, body, thread: "bills", from: LENA, to: "Katy Reid", subject: "Invoice", folder: if id == 7 { 12 } else { 10 } });
    }
    conn.execute_batch("INSERT INTO accounts (id, address, display_name, kind) VALUES (2, 'work@example.org', 'Katy Reid', 'imap');
        INSERT INTO folders (id, account_id, path, name, role) VALUES (20, 2, 'Archive', 'Archive', 'archive');
        UPDATE messages SET account_id = 2 WHERE id IN (2,3);
        UPDATE message_folders SET folder_id = 20 WHERE message_id IN (2,3);").unwrap();
    attach(&conn, 9, "bill.pdf", Some(1), "Invoice date 2026-09-28. Total EUR 40.00. Tax EUR 5.00.");
    AppState::new(conn)
}

async fn ask(basis: &'static str, rows: Value, files: bool) -> (Answer, Got) {
    let state = records();
    db::set_setting(&state.conn(), "ai_files", if files { "on" } else { "off" }).unwrap();
    let (server, got) = model(move |n, _| match n {
        0 => Says::Calls("financial_report", json!({"start":"2026-07-01","end":"2026-09-30","basis":basis})),
        _ => Says::Text(rows.to_string()),
    }).await;
    let q = Question { question: format!("Q3 2026 tax report by {basis} date"), ..Question::default() };
    let result = answer(&line(&state, &server, "q"), q, &Silent).await.unwrap();
    (result, got)
}

#[tokio::test]
async fn reconciles_by_payment_date_with_refunds_duplicates_and_separate_currencies() {
    let (a, got) = ask("payment", json!({"rows":[
        {"message":1,"flow":"expense","category":"Software","date":"2026-07-01","gross":"EUR 120.00","tax":"EUR 20.00","reference":"A-101"},
        {"message":2,"flow":"expense","category":"Software","date":"2026-07-01","gross":"EUR 120.00","tax":"EUR 20.00","reference":"A-101"},
        {"message":3,"flow":"income","category":"Sales","date":"2026-09-30","gross":"EUR 600.00","tax":"EUR 100.00","reference":"S-302"},
        {"message":4,"flow":"expense","category":"Office","date":"2026-10-01","gross":"EUR 300.00"},
        {"message":5,"flow":"expense_refund","category":"Software","date":"2026-07-12","gross":"EUR 12.00","tax":"EUR 2.00"},
        {"message":6,"flow":"expense","category":"Travel","date":"03.08.2026","gross":"USD 24.50"}
    ],"review":[8,9]}), false).await;
    let sent = got.texts().join(" ");
    assert!(sent.contains("A-101") && !sent.contains("Katy") && !sent.contains("Private payment") && !sent.contains("bill.pdf"));
    assert!(a.text.contains("Payment dates") && a.text.contains("2026-07-01") && a.text.contains("2026-09-30"), "{}", a.text);
    for expected in ["Income EUR 600.00", "Expenses EUR 108.00", "Balance EUR 492.00", "Software", "EUR 18.00", "EUR 100.00", "USD 24.50", "unknown", "Review"] {
        assert!(a.text.contains(expected), "{expected} in {}", a.text);
    }
    assert!(a.incomplete.is_some() && !a.text.contains("300.00") && a.unproven.is_empty());
    assert!(a.sources.iter().any(|m| m.account_id == 2 && m.id == 3));
    assert_eq!(a.requests, 2);
}

#[tokio::test]
async fn invoice_basis_checks_enabled_files_and_ignores_payment_dates() {
    let (a, got) = ask("invoice", json!({"rows":[
        {"message":1,"flow":"expense","category":"Software","date":"2026-06-30","gross":"EUR 120.00"},
        {"message":4,"flow":"expense","category":"Office","date":"2026-09-30","gross":"EUR 300.00"},
        {"message":9,"flow":"expense","category":"Office","date":"2026-09-28","gross":"EUR 40.00","tax":"EUR 5.00"}
    ],"ignore":[2,3,5,6,8]}), true).await;
    assert!(got.texts().join(" ").contains("bill.pdf"));
    assert!(a.text.contains("Invoice dates") && a.text.contains("Expenses EUR 340.00") && a.text.contains("EUR 5.00"), "{}", a.text);
    assert!(!a.text.contains("120.00") && a.sources.iter().any(|m| m.id == 9));
}

#[tokio::test]
async fn rejects_invented_figures_wrong_dates_and_due_dates() {
    let (a, _) = ask("payment", json!({"rows":[
        {"message":1,"flow":"income","category":"Sales","date":"2026-06-30","gross":"EUR 120.00"},
        {"message":2,"flow":"expense","category":"Office","date":"2026-07-01","gross":"EUR 999.00"},
        {"message":3,"flow":"income","category":"Sales","date":"2026-09-30","gross":"EUR 600.00","tax":"EUR 499.00"},
        {"message":4,"flow":"expense","category":"Office","date":"2026-09-30","gross":"EUR 300.00"},
        {"message":7,"flow":"income","category":"Sales","date":"2026-07-01","gross":"EUR 900.00"},
        {"message":8,"flow":"expense","category":"Office","date":"2026-09-30","gross":"EUR 700.00"}
    ]}), false).await;
    assert!(a.incomplete.is_some() && a.text.contains("Review") && !a.text.contains("EUR"), "{}", a.text);
    assert!(a.sources.iter().all(|m| m.id != 7));
}

#[tokio::test]
async fn ignores_neither_a_missed_receipt_nor_a_shortened_price() {
    let (a, _) = ask("payment", json!({"rows":[
        {"message":1,"flow":"expense","category":"Software","date":"2026-07-01","gross":"EUR 12"},
        {"message":3,"flow":"income","category":"Sales","date":"2026-09-30","gross":"EUR 600.00","tax":"EUR 100.00"}
    ],"ignore":[2,4,5,6,8,9]}), false).await;
    assert!(a.incomplete.is_some() && !a.text.contains("EUR 12.00"), "{}", a.text);
    assert!(a.sources.iter().any(|m| m.id == 5));
}

#[tokio::test]
async fn calendar_quarter_reconciles_income_tax_and_expense_tax_and_explicit_zero() {
    let conn = empty();
    for (id, body) in [
        (1, "Payment received on 2026-08-03. Total EUR 300.00. VAT EUR 50.00."),
        (2, "Paid on 2026-07-01. Total EUR 96.00. VAT EUR 16.00."),
        (3, "Paid on 2026-09-30. Total EUR 22.00. VAT EUR 0.00."),
        (4, "Not paid on 2026-09-30. Total EUR 770.00."),
    ] {
        add(&conn, Mail { id, day:"2026-08-20", body, thread:"bills", from:LENA, to:"Katy Reid", subject:"Invoice", folder:10 });
    }
    let state = AppState::new(conn);
    let (server, _) = model(|n, _| match n {
        0 => Says::Calls("financial_report", json!({"year":2026,"quarter":3,"basis":"payment"})),
        _ => Says::Text(json!({"rows":[
            {"message":1,"flow":"income","category":"Sales","date":"2026-08-03","gross":"EUR 300.00","tax":"EUR 50.00"},
            {"message":2,"flow":"expense","category":"Software","date":"2026-07-01","gross":"EUR 96.00","tax":"EUR 16.00"},
            {"message":3,"flow":"expense","category":"Travel","date":"2026-09-30","gross":"EUR 22.00","tax":"EUR 0.00"},
            {"message":4,"flow":"expense","category":"Office","date":"2026-09-30","gross":"EUR 770.00"}
        ]}).to_string()),
    }).await;
    let q = Question { question:"Q3 2026 tax report".into(), ..Question::default() };
    let a = answer(&line(&state, &server, "q"), q, &Silent).await.unwrap();
    for expected in ["2026-07-01 through 2026-09-30", "Expenses EUR 118.00", "Balance EUR 182.00",
                     "Tax on income EUR 50.00", "Tax on expenses EUR 16.00", "stated tax EUR 0.00"] {
        assert!(a.text.contains(expected), "{expected} in {}", a.text);
    }
    assert!(a.incomplete.is_some() && !a.text.contains("770.00"));
}

#[tokio::test]
async fn common_receipt_dates_and_amount_formats_reconcile_without_using_other_dates() {
    let conn = empty();
    for (id, body) in [
        (1, "Receipt for payment. You paid €42,35 EUR. Transaction ID ABC123 Date 7 Aug 2026. Total €42,35 EUR."),
        (2, "Receipt. Amount paid $8.45. Paid July 31, 2026. Total $8.45."),
        (3, "Payment confirmation. Transaction date: 15 September 2026. Payment method Card. Total EUR 15,00."),
        (4, "Refund date 13. Aug 2026. Successfully refunded € 2.50."),
        (5, "Upcoming payment. Due date: 5 Jul 2026. EUR 700."),
    ] {
        add(&conn, Mail { id, day:"2026-08-20", body, thread:"bills", from:LENA, to:"Katy Reid", subject:"Payment", folder:10 });
    }
    let state = AppState::new(conn);
    let (server, _) = model(move |n, _| match n {
        0 => Says::Calls("financial_report", json!({"year":2026,"quarter":3,"basis":"payment"})),
        _ => Says::Text(json!({"rows":[
            {"message":1,"flow":"expense","category":"Media","date":"2026-08-07","gross":"EUR 42.35"},
            {"message":2,"flow":"expense","category":"Software","date":"2026-07-31","gross":"$8.45"},
            {"message":3,"flow":"expense","category":"Travel","date":"15 September 2026","gross":"EUR 15,00"},
            {"message":4,"flow":"expense_refund","category":"Travel","date":"13. Aug 2026","gross":"€ 2.50"},
            {"message":5,"flow":"expense","category":"Office","date":"2026-07-05","gross":"EUR 700"}
        ]}).to_string()),
    }).await;
    let q = Question { question:"Q3 2026 report".into(), ..Question::default() };
    let a = answer(&line(&state, &server, "q"), q, &Silent).await.unwrap();
    assert!(a.text.contains("Expenses EUR 54.85") && a.text.contains("Expenses $ 8.45") && !a.text.contains("700"), "{}", a.text);
}

#[tokio::test]
async fn abbreviated_invoice_date_and_stated_vat_rate_preserve_the_amount() {
    let conn = empty();
    let body = "Invoice date 9 Sep 2026. Subtotal 50,00 €. VAT charged at 20% 10,00 €. Total 60,00 €. Renew on 9 Oct 2026.";
    add(&conn, Mail { id:1, day:"2026-09-10", body, thread:"bills", from:LENA, to:"Katy Reid", subject:"Invoice", folder:10 });
    let state = AppState::new(conn);
    let (server, _) = model(|n, _| match n {
        0 => Says::Calls("financial_report", json!({"year":2026,"quarter":3,"basis":"invoice"})),
        _ => Says::Text(json!({"rows":[
            {"message":1,"flow":"expense","category":"Media","date":"2026-09-09","gross":"EUR 60.00","tax":"EUR 10.00"}
        ]}).to_string()),
    }).await;
    let q = Question { question:"Q3 2026 report by invoice date".into(), ..Question::default() };
    let a = answer(&line(&state, &server, "q"), q, &Silent).await.unwrap();
    assert!(a.text.contains("Expenses EUR 60.00") && a.text.contains("Tax on expenses EUR 10.00"), "{}", a.text);
}

#[tokio::test]
async fn verifies_localized_receipt_labels_and_filters_unrelated_dates_before_sending() {
    let conn = empty();
    for (id, body) in [
        (1, "Receipt. Booking date: 07. Jul 2026. We have debited your card with € 44.80."),
        (2, "Receipt. Booking date: 07. Jul 2026. You must pay UnpaidExample € 20 on arrival."),
        (3, "Payment receipt. Paid April 7, 2026. PriorPeriod EUR 45."),
        (4, "Receipt. Paid July 20, 2026. Total excluding tax EUR 50.00 VAT - Example (20%) EUR 10.00 Total EUR 60.00."),
        (5, "Invoice07. Juli 2026. Total EUR 180,00."),
        (6, "Payment receipt. Transaction ID: AB001 Date: 07 Sep 2026 10:30. Total USD 7.00."),
    ] {
        add(&conn, Mail { id, day:"2026-07-12", body, thread:"bills", from:LENA, to:"Katy Reid", subject:"Invoice", folder:10 });
    }
    let state = AppState::new(conn);
    for basis in ["payment","invoice"] {
        let (server, got) = model(move |n, _| match n {
            0 => Says::Calls("financial_report", json!({"year":2026,"quarter":3,"basis":basis})),
            _ => Says::Text(json!({"rows":[
                {"message":1,"flow":"expense","category":"Travel","date":"2026-07-07","gross":"EUR 44.80"},
                {"message":2,"flow":"expense","category":"Travel","date":"2026-07-07","gross":"EUR 20"},
                {"message":4,"flow":"expense","category":"Hardware","date":"2026-07-20","gross":"EUR 60.00","tax":"EUR 10.00"},
                {"message":5,"flow":"expense","category":"Office","date":"2026-07-07","gross":"EUR 180.00"},
                {"message":6,"flow":"expense","category":"Software","date":"2026-09-07","gross":"USD 7.00"}
            ]}).to_string()),
        }).await;
        let q = Question { question:format!("Q3 2026 report by {basis} date"), ..Question::default() };
        let a = answer(&line(&state, &server, "q"), q, &Silent).await.unwrap();
        let sent = got.texts().join(" ");
        assert!(!sent.contains("PriorPeriod") && !sent.contains("UnpaidExample"));
        if basis == "payment" {
            assert!(a.text.contains("EUR 104.80") && a.text.contains("USD 7.00") && a.text.contains("Tax on expenses EUR 10.00"), "{}", a.text);
        } else {
            assert!(a.text.contains("Expenses EUR 180.00"), "{}", a.text);
        }
    }
}

#[tokio::test]
async fn verifies_month_and_vat_evidence_locally_when_the_mask_hides_words() {
    let conn = empty();
    for (id, body) in [
        (1, "Payment receipt. Transaction ID: AB001 Date: 07 Sep 2026 10:30. Total USD 7.00"),
        (2, "Receipt. Paid July 20, 2026. Total excluding tax EUR 50.00 VAT - Example (20%) EUR 10.00 Total EUR 60.00."),
        (3, "Ticket issued. Transaction date: 1 July 2026. Change penalty TRY 90,00. Total : TRY 2.150,75. Payment method Card."),
    ] {
        add(&conn, Mail { id, day:"2026-07-12", body, thread:"bills", from:("Sep Example","vendor@example.org"), to:"Katy Reid", subject:"Receipt", folder:10 });
    }
    let state = AppState::new(conn);
    let (server, got) = model(|n, _| match n {
        0 => Says::Calls("financial_report", json!({"year":2026,"quarter":3,"basis":"payment"})),
        _ => Says::Text(json!({"rows":[
            {"message":1,"flow":"expense","category":"Software","date":"local","gross":"USD 7"},
            {"message":2,"flow":"expense","category":"Hardware","date":"2026-07-20","gross":"EUR 60.00","tax":"EUR 10.00"},
            {"message":3,"flow":"expense","category":"Travel","date":"2026-07-01","gross":"TRY 2150.75"}
        ]}).to_string()),
    }).await;
    let q = Question { question:"Q3 2026 report by payment date".into(), ..Question::default() };
    let a = answer(&line(&state, &server, "q"), q, &Silent).await.unwrap();
    let sent = got.texts().join(" ");
    assert!(!sent.contains("Sep") && !sent.contains("Example") && !sent.contains("2026-09-07"));
    assert!(sent.contains("TRY 2150.75") && sent.contains("labelled_totals"));
    for expected in ["Expenses USD 7.00", "Tax on expenses EUR 10.00", "Expenses TRY 2150.75"] {
        assert!(a.text.contains(expected), "{expected} in {}", a.text);
    }
}

#[tokio::test]
async fn explicit_dollar_currency_is_distinct_from_an_ambiguous_dollar_symbol() {
    let conn = empty();
    for (id, body) in [(1,"Paid July 20, 2026. Total $3.50 USD."), (2,"Paid July 20, 2026. Total $2.50.")] {
        add(&conn, Mail { id, day:"2026-07-20", body, thread:"bills", from:LENA, to:"Katy Reid", subject:"Receipt", folder:10 });
    }
    let state = AppState::new(conn);
    let (server, _) = model(|n, _| match n {
        0 => Says::Calls("financial_report", json!({"year":2026,"quarter":3,"basis":"payment"})),
        _ => Says::Text(json!({"rows":[
            {"message":1,"flow":"expense","category":"Media","date":"2026-07-20","gross":"$3.50"},
            {"message":2,"flow":"expense","category":"Media","date":"2026-07-20","gross":"$2.50"}
        ]}).to_string()),
    }).await;
    let q = Question { question:"Q3 2026 report".into(), ..Question::default() };
    let a = answer(&line(&state, &server, "q"), q, &Silent).await.unwrap();
    assert!(a.text.contains("Expenses USD 3.50") && a.text.contains("Expenses $ 2.50"), "{}", a.text);
}

#[tokio::test]
async fn reconciles_a_multipage_invoice_with_a_later_receipt_and_payment_across_mailboxes() {
    let state = records();
    {
        let c = state.conn();
        db::set_setting(&c, "ai_files", "on").unwrap();
        attach(&c, 9, "earlier.pdf", Some(1), "Invoice A-101. Invoice date 28/06/2026. Katy Reid");
        attach(&c, 9, "earlier.pdf", Some(2), "Total EUR 120.00. VAT EUR 20.00.");
        add(&c, Mail { id:10, day:"2026-07-01", body:"Paid on 2026-07-01. Invoice A-101. Total EUR 120.00.",
            thread:"payment", from:LENA, to:"Katy Reid", subject:"Payment", folder:10 });
    }
    let (server, got) = model(|n, req| match n {
        0 => Says::Calls("financial_report", json!({"year":2026,"quarter":3,"basis":"payment"})),
        _ if req.to_string().contains("earlier.pdf") => Says::Text(json!({"rows":[
            {"message":9,"flow":"expense","category":"Office","date":"2026-06-28","gross":"EUR 120.00","tax":"EUR 20.00","reference":"A-101"}
        ]}).to_string()),
        _ => Says::Text(json!({"rows":[
            {"message":2,"flow":"expense","category":"Office","date":"2026-07-01","gross":"EUR 120.00","reference":"A-101"},
            {"message":10,"flow":"expense","category":"Office","date":"2026-07-01","gross":"EUR 120.00","reference":"A-101"}
        ]}).to_string()),
    }).await;
    let q = Question { question:"Q3 2026 report by payment date".into(), ..Question::default() };
    let a = answer(&line(&state, &server, "q"), q, &Silent).await.unwrap();
    let sent = got.texts().join(" ");
    assert!(sent.contains("earlier.pdf") && !sent.contains("Katy"));
    assert!(a.text.contains("Expenses EUR 120.00") && a.text.contains("Tax on expenses EUR 20.00"), "{}", a.text);
    assert!(a.text.contains("Reconciled") && a.unproven.is_empty());
    assert!(a.sources.iter().any(|m| m.id == 2 && m.account_id == 2));
}

#[tokio::test]
async fn independently_checks_two_invoices_a_tax_table_and_a_missing_file() {
    let c = empty();
    db::set_setting(&c, "ai_files", "on").unwrap();
    add(&c, Mail { id:1, day:"2026-09-04", body:&"a ".repeat(5000), thread:"bills",
        from:LENA, to:"Katy Reid", subject:"Documents", folder:10 });
    attach(&c, 1, "first.pdf", Some(1), "Rechnungsdatum 27/08/2026. Invoice AB-100. Gesamtbetrag VAT amount € 48,00 € 40,00 € 8,00.");
    attach(&c, 1, "second.pdf", Some(1), "Invoice date 2026-08-27. Invoice AB-101. Total EUR 48.00. VAT EUR 8.00.");
    c.execute_batch("INSERT INTO attachments (message_id,name,text_status) VALUES (1,'lost.pdf','broken')").unwrap();
    let state = AppState::new(c);
    let (server, got) = model(|n, req| {
        if n == 0 { return Says::Calls("financial_report", json!({"year":2026,"quarter":3,"basis":"invoice"})); }
        let reference = if req.to_string().contains("first.pdf") { "AB-100" } else { "AB-101" };
        Says::Text(json!({"rows":[
            {"message":1,"flow":"expense","category":"Office","date":"2026-08-27","gross":"EUR 48.00","tax":"EUR 8.00","reference":reference}
        ]}).to_string())
    }).await;
    let q = Question { question:"Q3 2026 report by invoice date".into(), ..Question::default() };
    let a = answer(&line(&state, &server, "q"), q, &Silent).await.unwrap();
    assert!(got.texts().iter().all(|t| !t.contains("first.pdf") || !t.contains("second.pdf")));
    assert!(a.text.contains("Expenses EUR 96.00") && a.text.contains("Tax on expenses EUR 16.00"), "{}", a.text);
    assert!(a.incomplete.is_some() && a.text.contains("unreadable"));
}

#[tokio::test]
async fn reconciles_processor_and_invoice_ids_and_resolves_currency_only_with_matching_evidence() {
    let c = empty();
    db::set_setting(&c, "ai_files", "on").unwrap();
    add(&c, Mail { id:1, day:"2026-09-04", body:"Paid 2026-09-04. Receipt PP-123. Invoice INV-5020. Total $72.00.",
        thread:"bills", from:LENA, to:"Katy Reid", subject:"Receipt", folder:10 });
    attach(&c, 1, "receipt.pdf", Some(1), "Date paid 2026-09-04. Invoice INV-5020. Total $72.00.");
    attach(&c, 1, "invoice.pdf", Some(1), "Invoice INV-5020. Date of issue 2026-08-31. Total $72.00 USD. VAT (20%) $60.00 $12.00.");
    let state = AppState::new(c);
    let (server, _) = model(|n, req| {
        if n == 0 { return Says::Calls("financial_report", json!({"year":2026,"quarter":3,"basis":"payment"})); }
        let mut row = json!({"message":1,"flow":"expense","category":"Office","date":"2026-09-04","gross":"$72.00","reference":"INV-5020"});
        if req.contains("invoice.pdf") {
            row["date"] = json!("2026-08-31");
            row["gross"] = json!("USD 72.00");
            row["tax"] = json!("USD 12.00");
        } else if !req.contains("receipt.pdf") {
            row["reference"] = json!("PP-123");
        }
        Says::Text(json!({"rows":[row]}).to_string())
    }).await;
    let q = Question { question:"Q3 2026 report by payment date".into(), ..Question::default() };
    let a = answer(&line(&state, &server, "q"), q, &Silent).await.unwrap();
    assert!(a.text.contains("Expenses USD 72.00") && a.text.contains("Tax on expenses USD 12.00") && !a.text.contains("Expenses $"), "{}", a.text);
}

#[tokio::test]
async fn rejects_conflicting_gross_and_tax_and_never_uses_a_due_date() {
    let c = empty();
    for (id, body) in [
        (1,"Paid on 2026-07-12. Invoice ABC-101. Total EUR 84.00."),
        (2,"Invoice date 2026-06-30. Invoice ABC-101. Total EUR 94.00."),
        (3,"Paid on 2026-07-14. Receipt DEF-100. Total EUR 80.00. VAT EUR 10.00."),
        (4,"Paid on 2026-07-14. Receipt DEF-100. Total EUR 80.00. VAT EUR 8.00."),
    ] {
        add(&c, Mail { id, day:"2026-07-16", body, thread:"bills", from:LENA, to:"Katy Reid", subject:"Payments", folder:10 });
    }
    let state = AppState::new(c);
    let (server, _) = model(|n, _| match n {
        0 => Says::Calls("financial_report", json!({"year":2026,"quarter":3,"basis":"payment"})),
        _ => Says::Text(json!({"rows":[
            {"message":1,"flow":"expense","category":"Office","date":"2026-07-12","gross":"EUR 84.00","reference":"ABC-101"},
            {"message":2,"flow":"expense","category":"Office","date":"2026-06-30","gross":"EUR 94.00","reference":"ABC-101"},
            {"message":3,"flow":"expense","category":"Office","date":"2026-07-14","gross":"EUR 80.00","tax":"EUR 10.00","reference":"DEF-100"},
            {"message":4,"flow":"expense","category":"Office","date":"2026-07-14","gross":"EUR 80.00","tax":"EUR 8.00","reference":"DEF-100"}
        ]}).to_string()),
    }).await;
    let q = Question { question:"Q3 2026 report by payment date".into(), ..Question::default() };
    let a = answer(&line(&state, &server, "q"), q, &Silent).await.unwrap();
    assert!(a.incomplete.is_some() && a.text.contains("No verified") && a.sources.len() == 4, "{}", a.text);
}

#[tokio::test]
async fn verifies_the_final_invoice_amount_after_a_taxable_subtotal_and_an_extra_fee() {
    let c = empty();
    db::set_setting(&c, "ai_files", "on").unwrap();
    add(&c, Mail { id:1, day:"2026-09-04", body:"See attached.", thread:"bills",
        from:LENA, to:"Katy Reid", subject:"Invoice", folder:10 });
    attach(&c, 1, "fees.pdf", Some(1), "Rechnungsdatum 04.09.2026. Umsatzsteuer € 40,00 8,00 Rechnungsbetrag inkl. USt 48,00 Zusatzgebühr 5,00 Betrag € 53,00");
    let state = AppState::new(c);
    let (server, got) = model(|n, _| match n {
        0 => Says::Calls("financial_report", json!({"year":2026,"quarter":3,"basis":"invoice"})),
        _ => Says::Text(json!({"rows":[
            {"message":1,"flow":"expense","category":"Office","date":"2026-09-04","gross":"EUR 48.00","tax":"EUR 8.00"}
        ]}).to_string()),
    }).await;
    let q = Question { question:"Q3 2026 report by invoice date".into(), ..Question::default() };
    let a = answer(&line(&state, &server, "q"), q, &Silent).await.unwrap();
    assert!(got.texts().join(" ").contains("EUR 53.00"));
    assert!(a.text.contains("Expenses EUR 53.00") && a.text.contains("Tax on expenses EUR 8.00"), "{}", a.text);
}

#[path = "financial/review_tests.rs"]
mod review_tests;
