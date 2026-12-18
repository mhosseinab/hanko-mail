use serde::Serialize;

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "generated.ts"))]
#[serde(rename_all = "camelCase")]
pub struct OutboxItem {
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub filing: Option<bool>,
    pub id: i64,
    pub account_id: i64,
    pub to: String,
    pub subject: String,
    pub send_at: i64,
    pub attempts: i64,
    pub last_error: Option<String>,
}
