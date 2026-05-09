#[macro_use]
extern crate rocket;

use rocket::http::Status;
use rocket::request::{FromRequest, Outcome, Request};
use rocket::response::content::RawHtml;
use serde::Serialize;
use std::env;

const QUERY: &str = "SELECT * FROM samples.nyctaxi.trips LIMIT 100";

struct OboToken(String);

#[rocket::async_trait]
impl<'r> FromRequest<'r> for OboToken {
    type Error = ();
    async fn from_request(req: &'r Request<'_>) -> Outcome<Self, Self::Error> {
        match req.headers().get_one("X-Forwarded-Access-Token") {
            Some(t) => Outcome::Success(OboToken(t.to_string())),
            None => Outcome::Error((Status::Unauthorized, ())),
        }
    }
}

#[derive(Serialize)]
struct SqlReq<'a> {
    warehouse_id: &'a str,
    statement: &'a str,
    wait_timeout: &'a str,
    disposition: &'a str,
}

async fn query_databricks(
    token: &str,
    host: &str,
    wh: &str,
) -> Result<(Vec<String>, Vec<Vec<serde_json::Value>>), String> {
    let host_clean = host
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    let url = format!("https://{}/api/2.0/sql/statements/", host_clean);
    let body = SqlReq {
        warehouse_id: wh,
        statement: QUERY,
        wait_timeout: "30s",
        disposition: "INLINE",
    };
    let resp = reqwest::Client::new()
        .post(&url)
        .bearer_auth(token)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("request error: {e}"))?;
    let v: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("decode error: {e}"))?;
    if v["status"]["state"] == "FAILED" {
        return Err(v["status"]["error"]["message"]
            .as_str()
            .unwrap_or("query failed")
            .to_string());
    }
    let cols: Vec<String> = v["manifest"]["schema"]["columns"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|c| c["name"].as_str().unwrap_or("").to_string())
                .collect()
        })
        .unwrap_or_default();
    let rows: Vec<Vec<serde_json::Value>> = v["result"]["data_array"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|r| r.as_array().cloned().unwrap_or_default())
        .collect();
    Ok((cols, rows))
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn render(cols: &[String], rows: &[Vec<serde_json::Value>], err: Option<&str>) -> String {
    let head = r#"<!doctype html><html><head><title>NYC Taxi Trips — Databricks SQL (Rocket on Rust)</title>
<style>
body{font-family:system-ui,-apple-system,sans-serif;background:#F9F7F4;margin:0;color:#1B3139}
.bar{background:#1B3139;color:#fff;padding:16px 24px;font-weight:700;display:flex;justify-content:space-between;align-items:center}
.tag{background:#FF3621;padding:4px 10px;border-radius:4px;font-size:12px;font-weight:600}
table{border-collapse:collapse;width:100%;font-family:ui-monospace,SFMono-Regular,monospace;font-size:12px}
th{background:#1B3139;color:#fff;padding:8px 12px;text-align:left;position:sticky;top:0}
td{padding:6px 12px;border-bottom:1px solid #F0EDEA}
tr:nth-child(even) td{background:#FFFFFF}
tr:nth-child(odd) td{background:#F9F7F4}
.wrap{padding:24px;overflow:auto;max-height:80vh}
.err{color:#B00020;padding:24px;font-family:ui-monospace,monospace}
.meta{padding:12px 24px;background:#FFFFFF;border-bottom:1px solid #F0EDEA;font-size:13px;color:#5F6B73}
</style></head><body>
<div class="bar"><span>NYC Taxi Trips — Databricks SQL</span><span class="tag">Rocket on Rust</span></div>"#;
    let mut html = String::from(head);
    html.push_str(&format!(
        "<div class=\"meta\">Query: <code>{}</code></div>",
        html_escape(QUERY)
    ));
    if let Some(e) = err {
        html.push_str(&format!("<div class='err'>{}</div>", html_escape(e)));
        html.push_str("</body></html>");
        return html;
    }
    html.push_str("<div class='wrap'><table><thead><tr>");
    for c in cols {
        html.push_str(&format!("<th>{}</th>", html_escape(c)));
    }
    html.push_str("</tr></thead><tbody>");
    for r in rows {
        html.push_str("<tr>");
        for cell in r {
            let s = match cell {
                serde_json::Value::String(s) => s.clone(),
                serde_json::Value::Null => String::new(),
                v => v.to_string(),
            };
            html.push_str(&format!("<td>{}</td>", html_escape(&s)));
        }
        html.push_str("</tr>");
    }
    html.push_str("</tbody></table></div></body></html>");
    html
}

#[get("/")]
async fn index(token: OboToken) -> RawHtml<String> {
    let host = env::var("DATABRICKS_HOST").unwrap_or_default();
    let wh = env::var("SQL_WAREHOUSE_ID").unwrap_or_default();
    if host.is_empty() || wh.is_empty() {
        return RawHtml(render(
            &[],
            &[],
            Some("Missing DATABRICKS_HOST or SQL_WAREHOUSE_ID env var."),
        ));
    }
    match query_databricks(&token.0, &host, &wh).await {
        Ok((cols, rows)) => RawHtml(render(&cols, &rows, None)),
        Err(e) => RawHtml(render(&[], &[], Some(&e))),
    }
}

#[launch]
fn rocket() -> _ {
    let port: u16 = env::var("DATABRICKS_APP_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(8080);
    let figment = rocket::Config::figment()
        .merge(("address", "0.0.0.0"))
        .merge(("port", port))
        .merge(("log_level", "normal"));
    rocket::custom(figment).mount("/", routes![index])
}
