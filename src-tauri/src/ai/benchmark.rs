//! A question Ask Hanko has to answer to the point, on a mailbox full of mail that looks nearly
//! right. A real model is asked it in `trial.rs`.

use rusqlite::Connection;

use super::evaluation::{add, attach, empty, Mail, KATY, LENA, OMAR};
use crate::db;

/// The mail with the finance report of the third quarter of 2026, and the one of the year before.
const REPORT: i64 = 500;
const LAST_YEAR: i64 = 400;
pub(super) const REVENUE: &str = "what was revenue in the Q3 finance report";

pub(super) fn mail(conn: &Connection, id: i64, day: &str, from: (&str, &str), subject: &str, body: &str) {
    add(conn, Mail { id, thread: &format!("t{id}"), day, from, to: "Katy Reid", subject, body, folder: 10 });
}

/// The report is in a file of four long pages, with the revenue on the last one.
fn report(conn: &Connection, id: i64, name: &str, year: &str, revenue: &str) {
    let page = |text: &str| format!("{text}\n{}", "Costs by department are in the table. ".repeat(50));
    attach(conn, id, name, Some(1), &page(&format!("Finance report, third quarter of {year}")));
    attach(conn, id, name, Some(2), &page("Headcount"));
    attach(conn, id, name, Some(3), &page("Cash"));
    attach(conn, id, name, Some(4), &format!("Results\nRevenue came to {revenue}."));
}

pub(super) fn mailbox(files: bool) -> Connection {
    let conn = empty();
    // Mail with one of the words, over and over, and newer than the report.
    for n in 0..40 {
        let day = format!("2026-12-{:02}", 1 + n % 10);
        mail(&conn, 1 + n, &day, OMAR, "Report report", "The report. A report on the report of finance.");
        mail(&conn, 101 + n, &day, LENA, "Finance", "Finance and revenue, revenue, revenue.");
    }
    // Answers about the report, which name it and do not hold it.
    for n in 0..12 {
        mail(&conn, 201 + n, "2026-11-20", OMAR, "Re: Q3 finance report", "Thanks for the Q3 finance report!");
    }
    mail(&conn, 301, "2026-07-10", LENA, "Q2 finance report", "The Q2 finance report is attached.");
    attach(&conn, 301, "Q2-finance-report.pdf", Some(1), "Finance report, second quarter of 2026. Revenue came to 1,111,000 francs.");
    mail(&conn, 302, "2026-10-02", LENA, "Q3 travel report", "The travel report of Q3 is attached.");
    attach(&conn, 302, "Q3-travel-report.pdf", Some(1), "Travel report, Q3 2026. Travel came to 2,222 francs.");
    mail(&conn, LAST_YEAR, "2025-10-14", LENA, "Q3 finance report", "The Q3 finance report is attached. The plan for 2026 follows.");
    report(&conn, LAST_YEAR, "Q3-finance-report.pdf", "2025", "3,333,000 francs");
    mail(&conn, REPORT, "2026-10-14", LENA, "Q3 finance report", "The Q3 finance report is attached.");
    report(&conn, REPORT, "Q3-2026-finance-report.pdf", "2026", "4,250,000 francs");
    mail(&conn, 501, "2026-12-11", KATY, "Did you find it?", "Did you find the Q3 finance report? I still look for the revenue.");
    if files {
        db::set_setting(&conn, "ai_files", "on").unwrap();
    }
    conn
}
