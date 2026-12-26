//! Pluggable payment gateway registry and new plugins:
//! - Wraps metadata for the 6 existing Iranian gateways (`zarinpal`, `zibal`,
//!   `idpay`, `nextpay`, `payir`, `mellat`)
//! - Adds `balepay` (Bale Pay plugin)
//! - Adds `card_to_card` (کارت به کارت manual transfer plugin with admin review)
//! - Adds `nowpayments` (Crypto gateway plugin — USDT/BTC/TRX/ETH)
//!
//! All plugins are registered in `gateway_registry()` so checkout, admin UI,
//! and future gateways follow one consistent extensible contract.

use std::collections::{BTreeMap, HashMap};

use laravel::config::Section;
use laravel::db;
use laravel::http::{client, IntoResponse, Json, Redirect, Request, Response};
use laravel::prelude::*;
use laravel::time::ToSpan;
use serde::Serialize;
use serde_json::{json, Map, Value};

use crate::config::site::Site;
use crate::http::handlers::gateways::{self, GatewayRow, GrantOutcome, InitOutcome, NewTransaction, TxLock};
use crate::support::{helpers, rbac};
use crate::support::ssr::{admin_nav_filtered, esc, html_response, panel_brand, render_panel, PanelPage};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum GatewayCategory {
    IranianBank,
    IranianWallet,
    ManualTransfer,
    Crypto,
}

impl GatewayCategory {
    pub fn label(&self) -> &'static str {
        match self {
            Self::IranianBank => "Iranian Bank / PSP",
            Self::IranianWallet => "Iranian Wallet",
            Self::ManualTransfer => "Manual Card-to-Card",
            Self::Crypto => "Cryptocurrency",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct GatewayPluginMeta {
    pub keyword: &'static str,
    pub display_name: &'static str,
    pub display_name_fa: &'static str,
    pub category: GatewayCategory,
    pub callback_path: &'static str,
    pub cancel_path: &'static str,
    pub supports_instant_verify: bool,
    pub currencies: &'static [&'static str],
    pub aliases: &'static [&'static str],
}

pub static GATEWAY_PLUGINS: &[GatewayPluginMeta] = &[
    GatewayPluginMeta {
        keyword: "zarinpal",
        display_name: "ZarinPal",
        display_name_fa: "زرین‌پال",
        category: GatewayCategory::IranianBank,
        callback_path: "/zarinpal/success",
        cancel_path: "/zarinpal/cancel/membership",
        supports_instant_verify: true,
        currencies: &["IRT", "IRR"],
        aliases: &["zarinpal", "زرین‌پال", "زرین پال"],
    },
    GatewayPluginMeta {
        keyword: "zibal",
        display_name: "Zibal",
        display_name_fa: "زیبال",
        category: GatewayCategory::IranianBank,
        callback_path: "/zibal/success",
        cancel_path: "/zibal/cancel/membership",
        supports_instant_verify: true,
        currencies: &["IRT", "IRR"],
        aliases: &["zibal", "زیبال"],
    },
    GatewayPluginMeta {
        keyword: "idpay",
        display_name: "IDPay",
        display_name_fa: "آیدی‌پی",
        category: GatewayCategory::IranianBank,
        callback_path: "/idpay/success",
        cancel_path: "/idpay/cancel/membership",
        supports_instant_verify: true,
        currencies: &["IRT", "IRR"],
        aliases: &["idpay", "آیدی‌پی", "آیدی پی"],
    },
    GatewayPluginMeta {
        keyword: "nextpay",
        display_name: "NextPay",
        display_name_fa: "نکست‌پی",
        category: GatewayCategory::IranianBank,
        callback_path: "/nextpay/success",
        cancel_path: "/nextpay/cancel/membership",
        supports_instant_verify: true,
        currencies: &["IRT", "IRR"],
        aliases: &["nextpay", "نکست‌پی", "نکست پی"],
    },
    GatewayPluginMeta {
        keyword: "payir",
        display_name: "Pay.ir",
        display_name_fa: "پی‌آی‌آر",
        category: GatewayCategory::IranianBank,
        callback_path: "/payir/success",
        cancel_path: "/payir/cancel/membership",
        supports_instant_verify: true,
        currencies: &["IRT", "IRR"],
        aliases: &["payir", "pay.ir", "پی‌آی‌آر", "پی آی آر"],
    },
    GatewayPluginMeta {
        keyword: "mellat",
        display_name: "Bank Mellat (BehPardakht)",
        display_name_fa: "به پرداخت ملت",
        category: GatewayCategory::IranianBank,
        callback_path: "/mellat/success",
        cancel_path: "/mellat/cancel/membership",
        supports_instant_verify: true,
        currencies: &["IRT", "IRR"],
        aliases: &["mellat", "behpardakht", "به پرداخت ملت", "ملت"],
    },
    GatewayPluginMeta {
        keyword: "balepay",
        display_name: "BalePay",
        display_name_fa: "بله‌پی",
        category: GatewayCategory::IranianWallet,
        callback_path: "/balepay/success",
        cancel_path: "/balepay/cancel/membership",
        supports_instant_verify: true,
        currencies: &["IRT", "IRR"],
        aliases: &["balepay", "bale", "بله‌پی", "بله پی", "بله"],
    },
    GatewayPluginMeta {
        keyword: "card_to_card",
        display_name: "Card to Card",
        display_name_fa: "کارت به کارت",
        category: GatewayCategory::ManualTransfer,
        callback_path: "/card-to-card/submit",
        cancel_path: "/card-to-card/cancel",
        supports_instant_verify: false,
        currencies: &["IRT", "IRR", "USD"],
        aliases: &["card_to_card", "card-to-card", "c2c", "کارت به کارت", "کارت‌به‌کارت"],
    },
    GatewayPluginMeta {
        keyword: "nowpayments",
        display_name: "Crypto (NOWPayments)",
        display_name_fa: "ارز دیجیتال (کریپتو)",
        category: GatewayCategory::Crypto,
        callback_path: "/nowpayments/ipn",
        cancel_path: "/nowpayments/cancel",
        supports_instant_verify: true,
        currencies: &["USD", "EUR", "USDT", "BTC", "TRX", "ETH"],
        aliases: &["nowpayments", "crypto", "usdt", "کریپتو", "ارز دیجیتال"],
    },
];

pub fn gateway_registry() -> &'static [GatewayPluginMeta] {
    GATEWAY_PLUGINS
}

pub fn find_plugin(input: &str) -> Option<&'static GatewayPluginMeta> {
    let needle = input.trim().to_lowercase();
    if needle.is_empty() {
        return None;
    }
    GATEWAY_PLUGINS.iter().find(|p| {
        p.keyword == needle
            || p.display_name.to_lowercase() == needle
            || p.aliases.iter().any(|a| a.to_lowercase() == needle)
    })
}

pub fn is_valid_tracking_code(code: &str) -> bool {
    let trimmed = code.trim();
    trimmed.len() >= 4 && trimmed.len() <= 64
}

pub fn is_valid_card_last4(raw: &str) -> bool {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    digits.len() == 4
}

// ---------------------------------------------------------------------------
// Admin Plugin Registry UI
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct AdminSessionRow {
    id: i64,
    username: Option<String>,
    status: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
struct TxRow {
    id: i64,
    user_id: Option<i64>,
    gateway: Option<String>,
    amount: f64,
    currency: Option<String>,
    status: Option<String>,
    tracking_code: Option<String>,
    created_at: Option<String>,
}

async fn require_admin_perm(
    session: &Session,
    permission: &str,
) -> Result<(AdminSessionRow, Option<Vec<String>>), Response> {
    let aid = rbac::require_admin_perm(session, permission).await?;
    let row = db::query!("SELECT id, username, status FROM admins WHERE id = {aid} LIMIT 1")
        .select_one_as::<AdminSessionRow>()
        .await
        .ok()
        .flatten()
        .unwrap_or(AdminSessionRow {
            id: aid,
            username: Some("Admin".to_string()),
            status: 1,
        });
    let perms = rbac::admin_permissions_set(aid).await;
    Ok((row, perms))
}

/// `GET /admin/gateways/plugins` — lists all pluggable gateways in the registry.
pub async fn admin_plugins_index(session: Session, _site: Section<Site>) -> laravel::Result<Response> {
    let (admin, perms) = match require_admin_perm(&session, "Payment Gateways").await {
        Ok(a) => a,
        Err(r) => return Ok(r),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let mut rows = String::new();
    for p in gateway_registry() {
        rows.push_str(&format!(
            "<tr><td><strong>{}</strong><br><small>{}</small></td><td><code>{}</code></td><td>{}</td><td>{}</td><td><code>{}</code></td><td>{}</td></tr>",
            esc(p.display_name),
            esc(p.display_name_fa),
            esc(p.keyword),
            esc(p.category.label()),
            esc(&p.currencies.join(", ")),
            esc(p.callback_path),
            if p.supports_instant_verify {
                "<span class=\"badge badge-ok\">Auto Verify</span>"
            } else {
                "<span class=\"badge badge-warn\">Manual Review</span>"
            },
        ));
    }
    let body = format!(
        "<div class=\"card\"><p>Extensible gateway plugin registry — Iranian banks, BalePay wallet, Card-to-Card manual transfer, and Crypto (NOWPayments).</p>\
         <div class=\"table-wrap\"><table><thead><tr><th>Gateway</th><th>Keyword</th><th>Category</th><th>Currencies</th><th>Callback</th><th>Verification</th></tr></thead>\
         <tbody>{}</tbody></table></div></div>",
        rows
    );
    let nav = admin_nav_filtered("plugins", rtl, perms.as_deref());
    Ok(render_panel(&PanelPage {
        title: "Payment Gateway Plugins",
        brand: &brand,
        user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl,
        base_color: &color,
        csrf: &session.token(),
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(),
        nav: &nav,
        body: &body,
    }))
}

/// `GET /admin/transactions` — unified transaction & payment digest monitor.
pub async fn admin_transactions_index(session: Session, _site: Section<Site>) -> laravel::Result<Response> {
    let (admin, perms) = match require_admin_perm(&session, "Payment Log").await {
        Ok(a) => a,
        Err(r) => return Ok(r),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT t.id, t.user_id, \
                COALESCE(NULLIF(pg.keyword, ''), \
                         CASE WHEN t.payload IS NOT NULL AND JSON_VALID(t.payload) \
                              THEN NULLIF(JSON_UNQUOTE(JSON_EXTRACT(t.payload, '$.payment_method')), '') \
                              ELSE NULL END, \
                         CONCAT('#', t.gateway_id)) AS gateway, \
                CAST(t.amount AS DOUBLE) AS amount, t.currency, t.status, t.tracking_code, \
                CAST(t.created_at AS CHAR) AS created_at \
         FROM transactions t \
         LEFT JOIN payment_gateways pg ON pg.id = t.gateway_id \
         ORDER BY t.id DESC LIMIT 150"
    )
    .select_as::<TxRow>()
    .await?;

    let mut total_ok = 0usize;
    let mut total_pending = 0usize;
    let mut total_fail = 0usize;
    let mut html = String::new();
    for tx in &rows {
        let st = tx.status.as_deref().unwrap_or("pending");
        let badge = match st {
            "success" => { total_ok += 1; "<span class=\"badge badge-ok\">success</span>" }
            "pending" | "pending_review" => { total_pending += 1; "<span class=\"badge badge-warn\">pending</span>" }
            _ => { total_fail += 1; "<span class=\"badge badge-err\">failed</span>" }
        };
        let is_c2c = matches!(tx.gateway.as_deref(), Some("card_to_card" | "card-to-card" | "c2c"))
            || tx.tracking_code.as_deref().map(|s| s.starts_with("C2C:")).unwrap_or(false);
        let action = if is_c2c && st == "pending_review" {
            format!(
                "<form method=\"post\" action=\"/admin/card-to-card/{}/decision\" style=\"display:inline\">\
                 <input type=\"hidden\" name=\"_token\" value=\"{}\">\
                 <button class=\"btn\" name=\"decision\" value=\"approve\" type=\"submit\">Approve</button> \
                 <button class=\"btn btn-outline\" name=\"decision\" value=\"reject\" type=\"submit\">Reject</button></form>",
                tx.id,
                esc(&csrf),
            )
        } else {
            "-".to_string()
        };
        html.push_str(&format!(
            "<tr><td>#{}</td><td><code>{}</code></td><td>{:.2} {}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            tx.id,
            esc(&tx.gateway.clone().unwrap_or_default()),
            tx.amount,
            esc(&tx.currency.clone().unwrap_or_default()),
            badge,
            esc(&tx.tracking_code.clone().unwrap_or_default()),
            esc(&tx.created_at.clone().unwrap_or_default()),
            action,
        ));
    }
    if html.is_empty() {
        html.push_str("<tr><td colspan=\"7\">No transactions recorded yet.</td></tr>");
    }
    let body = format!(
        "<div class=\"grid\">\
           <div class=\"card\"><div class=\"stat-label\">Success</div><div class=\"stat-val\">{}</div></div>\
           <div class=\"card\"><div class=\"stat-label\">Pending / Review</div><div class=\"stat-val\">{}</div></div>\
           <div class=\"card\"><div class=\"stat-label\">Failed / Cancelled</div><div class=\"stat-val\">{}</div></div>\
         </div>\
         <div class=\"card\"><div class=\"table-wrap\"><table><thead><tr><th>ID</th><th>Gateway</th><th>Amount</th><th>Status</th><th>Tracking</th><th>Created</th><th>Action</th></tr></thead>\
         <tbody>{}</tbody></table></div></div>",
        total_ok, total_pending, total_fail, html
    );
    let nav = admin_nav_filtered("transactions", rtl, perms.as_deref());
    Ok(render_panel(&PanelPage {
        title: "Transactions & Payment Digest",
        brand: &brand,
        user_name: admin.username.as_deref().unwrap_or("Admin"),
        rtl,
        base_color: &color,
        csrf: &csrf,
        flash_success: session.get::<String>("success").as_deref(),
        flash_error: session.get::<String>("error").as_deref(),
        nav: &nav,
        body: &body,
    }))
}

/// `GET /api/gateways/plugins` — public JSON list of enabled/available plugins.
pub async fn api_plugins_list() -> laravel::Result<Response> {
    Ok(Json(json!({ "plugins": gateway_registry() })).into_response())
}

// ---------------------------------------------------------------------------
// Card-to-Card Plugin (کارت به کارت)
// ---------------------------------------------------------------------------

pub(crate) fn is_c2c_authorized(
    session_c2c_tx_id: Option<i64>,
    session_user_id: Option<i64>,
    tx_id: i64,
    tx_user_id: Option<i64>,
) -> bool {
    if session_c2c_tx_id == Some(tx_id) {
        return true;
    }
    matches!((session_user_id, tx_user_id), (Some(su), Some(tu)) if su > 0 && su == tu)
}

pub(crate) async fn initiate_card_to_card(
    site: &Site,
    gw: &GatewayRow,
    user_id: Option<i64>,
    ip: &str,
    price: f64,
    currency: &str,
    payload_json: &str,
) -> laravel::Result<InitOutcome> {
    let oid = gateways::order_id("C2C");
    let tx_db_id = gateways::insert_transaction_returning_id(NewTransaction {
        gateway_id: gw.id,
        user_id,
        amount: price,
        currency,
        transaction_id: &oid,
        order_id: &oid,
        ip,
        payment_url: None,
        payload_json,
    })
    .await?;
    let pay_url = format!("{}/card-to-card/pay/{}", site.base_url(), tx_db_id);
    Ok(InitOutcome::go_with_id(pay_url, oid, tx_db_id))
}

async fn load_c2c_tx(tx_id: i64) -> laravel::Result<Option<TxRow>> {
    db::query!(
        "SELECT t.id, t.user_id, \
                COALESCE(NULLIF(pg.keyword, ''), CONCAT('#', t.gateway_id)) AS gateway, \
                CAST(t.amount AS DOUBLE) AS amount, t.currency, t.status, t.tracking_code, \
                CAST(t.created_at AS CHAR) AS created_at \
         FROM transactions t \
         LEFT JOIN payment_gateways pg ON pg.id = t.gateway_id \
         WHERE t.id = {tx_id} \
           AND (pg.keyword IN ('card_to_card', 'card-to-card', 'c2c') \
                OR (t.payload IS NOT NULL AND JSON_VALID(t.payload) \
                    AND JSON_UNQUOTE(JSON_EXTRACT(t.payload, '$.payment_method')) IN ('card_to_card', 'card-to-card', 'c2c'))) \
         LIMIT 1"
    )
    .select_one_as::<TxRow>()
    .await
}

/// `GET /card-to-card/pay/{tx_id}` — responsive RTL transfer page.
pub async fn c2c_page(
    session: Session,
    Params(tx_id): Params<i64>,
) -> laravel::Result<Response> {
    let Some(tx) = load_c2c_tx(tx_id).await? else {
        return Err(laravel::abort(404));
    };
    if !is_c2c_authorized(
        session.get::<i64>("c2c_tx_id"),
        session.get::<i64>("user_id"),
        tx.id,
        tx.user_id,
    ) {
        session.flash("error", "دسترسی به این صفحه مجاز نیست.");
        return Ok(
            html_response("<!doctype html><html lang=\"fa\" dir=\"rtl\"><meta charset=\"utf-8\"><body><h3>403 — دسترسی مجاز نیست</h3></body></html>".to_string())
                .with_status(StatusCode::FORBIDDEN),
        );
    }
    let card_no = std::env::var("C2C_CARD_NUMBER").unwrap_or_else(|_| "6037-9975-0000-0000".to_string());
    let holder = std::env::var("C2C_CARD_HOLDER").unwrap_or_else(|_| "ProResume".to_string());
    let iban = std::env::var("C2C_SHEBA").unwrap_or_else(|_| "IR000000000000000000000000".to_string());
    let csrf = session.token();
    let html = format!(
        r#"<!doctype html><html lang="fa" dir="rtl"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>پرداخت کارت به کارت — سفارش #{id}</title>
<style>
body{{margin:0;min-height:100vh;display:grid;place-items:center;background:#f1f5f9;font-family:Vazirmatn,Tahoma,system-ui,sans-serif;padding:16px}}
.box{{background:#fff;border-radius:16px;padding:28px;max-width:460px;width:100%;box-shadow:0 16px 40px rgba(15,23,42,.1)}}
.card-info{{background:#0f172a;color:#fff;padding:18px;border-radius:12px;margin:16px 0;direction:ltr;text-align:center}}
.card-num{{font-size:20px;letter-spacing:2px;font-weight:700;margin:8px 0}}
label{{display:block;font-size:13px;font-weight:600;margin-bottom:4px}}
input{{width:100%;padding:10px 12px;border:1px solid #cbd5e1;border-radius:8px;margin-bottom:14px;box-sizing:border-box;font:inherit}}
button{{width:100%;padding:12px;border:0;border-radius:8px;background:#007bff;color:#fff;font-weight:700;cursor:pointer;font-size:15px}}
.cancel{{display:block;text-align:center;margin-top:12px;color:#64748b;text-decoration:none;font-size:13px}}
</style></head><body><div class="box">
<h2 style="margin:0 0 6px">پرداخت کارت به کارت</h2>
<p style="margin:0;color:#475569;font-size:14px">سفارش شماره #{id} — مبلغ قابل پرداخت: <strong>{amount:.0} {currency}</strong></p>
<div class="card-info">
  <div style="font-size:12px;opacity:.8">{holder}</div>
  <div class="card-num">{card_no}</div>
  <div style="font-size:11px;opacity:.75">{iban}</div>
</div>
<form method="post" action="/card-to-card/submit">
  <input type="hidden" name="_token" value="{csrf}">
  <input type="hidden" name="tx_id" value="{id}">
  <label>کد پیگیری بانکی *</label>
  <input name="tracking_code" placeholder="مثال: 1234567890" required>
  <label>چهار رقم آخر کارت مبدا *</label>
  <input name="last4" maxlength="4" placeholder="1234" required>
  <button type="submit">ثبت اطلاعات واریز</button>
</form>
<a class="cancel" href="/card-to-card/cancel">انصراف و بازگشت</a>
</div></body></html>"#,
        id = tx.id,
        amount = tx.amount,
        currency = esc(&tx.currency.unwrap_or_else(|| "IRT".to_string())),
        holder = esc(&holder),
        card_no = esc(&card_no),
        iban = esc(&iban),
        csrf = esc(&csrf),
    );
    Ok(html_response(html))
}

/// `POST /card-to-card/submit` — saves transfer proof for admin review.
pub async fn c2c_submit(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let tx_id: i64 = f.get("tx_id").and_then(|s| s.parse().ok()).unwrap_or(0);
    let tracking = f.get("tracking_code").map(|s| s.trim()).unwrap_or("");
    let last4 = f.get("last4").map(|s| s.trim()).unwrap_or("");
    if tx_id <= 0 {
        session.flash("error", "تراکنش نامعتبر است.");
        return Ok(Redirect::to(&format!("{}/pricing", site.base_url())).into_response());
    }
    let Some(tx) = load_c2c_tx(tx_id).await? else {
        return Err(laravel::abort(404));
    };
    if !is_c2c_authorized(
        session.get::<i64>("c2c_tx_id"),
        session.get::<i64>("user_id"),
        tx.id,
        tx.user_id,
    ) {
        session.flash("error", "دسترسی به این تراکنش مجاز نیست.");
        return Ok(
            Json(json!({"ok": false, "error": "Forbidden"}))
                .into_response()
                .with_status(StatusCode::FORBIDDEN),
        );
    }
    if !is_valid_tracking_code(tracking) || !is_valid_card_last4(last4) {
        session.flash("error", "کد پیگیری یا چهار رقم آخر کارت معتبر نیست.");
        return Ok(Redirect::to(&format!("{}/card-to-card/pay/{}", site.base_url(), tx_id)).into_response());
    }
    let stored = format!("C2C:{}:{}", last4, tracking);
    db::query!(
        "UPDATE transactions SET tracking_code = {stored}, status = 'pending_review', updated_at = NOW() WHERE id = {tx_id} AND status = 'pending'"
    )
    .update()
    .await?;
    session.forget("c2c_tx_id");
    session.forget("data");
    session.flash(
        "success",
        "اطلاعات واریز کارت به کارت ثبت شد و پس از تأیید مدیر فعال می‌شود.",
    );
    Ok(Redirect::to(&format!("{}/membership/offline/success", site.base_url())).into_response())
}

/// `GET /card-to-card/cancel`
pub async fn c2c_cancel(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    session.forget("c2c_tx_id");
    session.flash("warning", "پرداخت کارت به کارت لغو شد.");
    Ok(Redirect::to(&format!("{}/pricing", site.base_url())).into_response())
}

/// `POST /admin/card-to-card/{id}/decision` — approve or reject manual transfer.
pub async fn admin_c2c_decision(
    session: Session,
    site: Section<Site>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    if let Err(r) = rbac::require_admin_perm(&session, "Payment Log").await {
        return Ok(r);
    }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let approve = f.get("decision").map(|s| s == "approve").unwrap_or(false);

    enum C2cClaim {
        NotFound,
        Already(String),
        Approved(gateways::TxRow),
        Rejected,
    }

    let claim = db::transaction(async |dbtx| -> laravel::Result<C2cClaim> {
        let row = db::query!(
            dbtx,
            "SELECT id, user_id, gateway_id, CAST(amount AS DOUBLE) AS amount, \
                    CAST(currency AS CHAR) AS currency, CAST(transaction_id AS CHAR) AS transaction_id, \
                    CAST(order_id AS CHAR) AS order_id, sale_order_id, sale_reference_id, \
                    CAST(status AS CHAR) AS status, CAST(payload AS CHAR) AS payload \
             FROM transactions WHERE id = {id} LIMIT 1 FOR UPDATE"
        )
        .select_one_as::<gateways::TxRow>()
        .await?;
        let Some(row) = row else {
            return Ok(C2cClaim::NotFound);
        };
        let st = row.status.as_deref().unwrap_or("");
        if st != "pending" && st != "pending_review" {
            return Ok(C2cClaim::Already(st.to_string()));
        }
        if approve {
            db::query!(
                dbtx,
                "UPDATE transactions SET status = 'processing', updated_at = NOW() WHERE id = {id}"
            )
            .update()
            .await?;
            Ok(C2cClaim::Approved(row))
        } else {
            db::query!(
                dbtx,
                "UPDATE transactions SET status = 'failed', payload = NULL, updated_at = NOW() WHERE id = {id}"
            )
            .update()
            .await?;
            Ok(C2cClaim::Rejected)
        }
    })
    .await?;

    match claim {
        C2cClaim::NotFound => {
            session.flash("error", "Transaction not found.");
        }
        C2cClaim::Already(st) => {
            session.flash("warning", format!("Transaction #{} already processed ({}).", id, st));
        }
        C2cClaim::Rejected => {
            session.flash("success", format!("Card-to-Card transaction #{} rejected.", id));
        }
        C2cClaim::Approved(tx) => {
            let details = json!({
                "gateway": "card_to_card",
                "approved_by": session.get::<i64>("admin_id"),
                "tx_id": id,
            })
            .to_string();
            let outcome = match gateways::grant_purchase_core(&tx, details).await {
                Ok(o) => o,
                Err(e) => {
                    let _ = db::query!(
                        "UPDATE transactions SET status = 'pending_review', updated_at = NOW() WHERE id = {id} AND status = 'processing'"
                    )
                    .update()
                    .await;
                    return Err(e);
                }
            };
            match outcome {
                GrantOutcome::Granted { invoice, .. } => {
                    gateways::dispatch_invoice_email(&invoice).await;
                    session.flash(
                        "success",
                        format!("Card-to-Card transaction #{} approved and membership activated.", id),
                    );
                }
                GrantOutcome::MissingPayload => {
                    db::query!(
                        "UPDATE transactions SET status = 'success', updated_at = NOW() WHERE id = {id} AND status = 'processing'"
                    )
                    .update()
                    .await?;
                    session.flash(
                        "warning",
                        format!("Card-to-Card transaction #{} marked success, but checkout payload was missing.", id),
                    );
                }
            }
        }
    }
    Ok(Redirect::to(&format!("{}/admin/transactions", site.base_url())).into_response())
}

// ---------------------------------------------------------------------------
// BalePay Plugin (بله‌پی)
// ---------------------------------------------------------------------------

fn balepay_merchant_id(info: &Value) -> String {
    let m = gateways::info_str(info, "merchant_id");
    if !m.is_empty() {
        return m;
    }
    std::env::var("BALEPAY_MERCHANT_ID")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_default()
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn initiate_balepay(
    site: &Site,
    gw: &GatewayRow,
    info: &Value,
    user_id: Option<i64>,
    ip: &str,
    price: f64,
    currency: &str,
    payload: &Value,
    payload_json: &str,
) -> laravel::Result<InitOutcome> {
    let cur = match gateways::check_currency(currency) {
        Ok(c) => c,
        Err(e) => return Ok(InitOutcome::fail(e)),
    };
    let amount_rial = ((if cur == "IRT" { price * 10.0 } else { price }).round()) as i64;
    if amount_rial < 1000 {
        return Ok(InitOutcome::fail("مبلغ کمتر از حداقل مجاز درگاه است."));
    }
    let merchant = balepay_merchant_id(info);
    if merchant.is_empty() {
        return Ok(InitOutcome::fail("درگاه بله‌پی تنظیم نشده است."));
    }
    let base = gateways::api_base("BALEPAY_API_BASE", "https://raya.bale.ai");
    let start_base = gateways::api_base("BALEPAY_STARTPAY_BASE", &base);
    let callback = gateways::callback_url(site, info, "/balepay/success");
    let description = {
        let d = gateways::info_str(info, "description");
        if d.is_empty() { "پرداخت اشتراک".to_string() } else { d }
    };
    let body = json!({
        "merchant_id": merchant,
        "amount": amount_rial,
        "callback_url": callback,
        "description": description,
        "metadata": {
            "mobile": gateways::field_text(payload, "phone"),
            "email": gateways::field_text(payload, "email"),
        }
    });
    let response = match client::post(format!("{}/pg/v4/payment/request.json", base))
        .accept_json()
        .timeout(30.seconds())
        .json(&body)
        .await
    {
        Ok(r) => r,
        Err(_) => return Ok(InitOutcome::fail("خطا در اتصال به درگاه بله‌پی.")),
    };
    let result = response.json::<Value>().unwrap_or(Value::Null);
    let data = result.get("data").cloned().unwrap_or(Value::Null);
    if gateways::field_i64(&data, "code") == Some(100) {
        if let Some(authority) = gateways::field_str(&data, "authority").filter(|s| !s.is_empty()) {
            let oid = gateways::order_id("BALEPAY");
            let pay_url = format!("{}/pg/StartPay/{}", start_base, authority);
            gateways::insert_transaction(NewTransaction {
                gateway_id: gw.id,
                user_id,
                amount: amount_rial as f64,
                currency: "IRR",
                transaction_id: &authority,
                order_id: &oid,
                ip,
                payment_url: Some(&pay_url),
                payload_json,
            })
            .await?;
            return Ok(InitOutcome::go(pay_url, authority));
        }
    }
    let msg = result
        .get("errors")
        .and_then(|e| gateways::field_str(e, "message"))
        .or_else(|| gateways::field_str(&result, "message"))
        .unwrap_or_else(|| "خطا در اتصال به درگاه بله‌پی.".to_string());
    Ok(InitOutcome::fail(msg))
}

#[laravel::query]
#[derive(Default)]
struct BaleQuery {
    #[serde(rename = "Authority")]
    authority_cap: Option<String>,
    authority: Option<String>,
    #[serde(rename = "Status")]
    status_cap: Option<String>,
    status: Option<String>,
}

/// `GET|POST /balepay/success` — callback handler for BalePay plugin.
pub async fn balepay_success(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let q = request.query::<BaleQuery>().await.unwrap_or_default();
    let authority = f
        .get("Authority")
        .or_else(|| f.get("authority"))
        .cloned()
        .or(q.authority_cap)
        .or(q.authority)
        .unwrap_or_default()
        .trim()
        .to_string();
    let status = f
        .get("Status")
        .or_else(|| f.get("status"))
        .cloned()
        .or(q.status_cap)
        .or(q.status)
        .unwrap_or_default()
        .trim()
        .to_string();
    if authority.is_empty() || status.eq_ignore_ascii_case("NOK") {
        session.flash("error", "پرداخت بله‌پی لغو یا ناموفق بود.");
        return Ok(Redirect::to(&format!("{}/pricing", site.base_url())).into_response());
    }
    let gw = gateways::gateway_by_keyword("balepay")
        .await?
        .unwrap_or(GatewayRow {
            id: gateways::plugin_synthetic_id("balepay"),
            status: 1,
            information: None,
        });
    let tx = match gateways::lock_transaction(&authority, gw.id).await? {
        TxLock::NotFound => return Ok(gateways::failure_redirect(&session, &site, "تراکنش یافت نشد.")),
        TxLock::Already => return Ok(gateways::already_processed_redirect(&session, &site)),
        TxLock::Ready(tx) => tx,
    };
    if !status.eq_ignore_ascii_case("OK") {
        gateways::mark_failed(tx.id).await?;
        return Ok(gateways::failure_redirect(&session, &site, "پرداخت بله‌پی ناموفق بود."));
    }
    let info = gateways::info_value(&gw);
    let merchant = balepay_merchant_id(&info);
    let base = gateways::api_base("BALEPAY_API_BASE", "https://raya.bale.ai");
    let body = json!({
        "merchant_id": merchant,
        "authority": authority,
        "amount": tx.amount.round() as i64,
    });
    let response = match client::post(format!("{}/pg/v4/payment/verify.json", base))
        .accept_json()
        .timeout(30.seconds())
        .json(&body)
        .await
    {
        Ok(r) => r,
        Err(_) => {
            gateways::mark_pending(tx.id).await?;
            return Ok(gateways::failure_redirect(&session, &site, "خطا در تایید پرداخت بله‌پی."));
        }
    };
    let result = response.json::<Value>().unwrap_or(Value::Null);
    let data = result.get("data").cloned().unwrap_or(Value::Null);
    let code = gateways::field_i64(&data, "code");
    let returned_amount = gateways::field_i64(&data, "amount");
    let amount_valid = returned_amount.map_or(true, |a| gateways::amount_ok_strict(Some(a), tx.amount));
    if (code == Some(100) || code == Some(101)) && amount_valid {
        let ref_id = gateways::field_str(&data, "ref_id").unwrap_or_else(|| authority.clone());
        gateways::mark_success(tx.id, Some(ref_id.as_str())).await?;
        let details = json!({
            "gateway": "BalePay",
            "authority": authority,
            "ref_id": ref_id,
            "code": code,
        })
        .to_string();
        return gateways::grant_purchase(&session, &site, &tx, details).await;
    }
    gateways::mark_failed(tx.id).await?;
    let msg = if !amount_valid {
        "مبلغ تایید شده با سفارش هم‌خوانی ندارد.".to_string()
    } else {
        "پرداخت بله‌پی تایید نشد.".to_string()
    };
    Ok(gateways::failure_redirect(&session, &site, &msg))
}

/// `GET /balepay/cancel/membership`
pub async fn balepay_cancel(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    session.flash("warning", "پرداخت بله‌پی لغو شد.");
    Ok(Redirect::to(&format!("{}/pricing", site.base_url())).into_response())
}

// ---------------------------------------------------------------------------
// Crypto Plugin (NOWPayments — USDT / BTC / TRX / ETH)
// ---------------------------------------------------------------------------

fn nowpayments_api_key(info: &Value) -> String {
    let k = gateways::info_str(info, "api_key");
    if !k.is_empty() {
        return k;
    }
    std::env::var("NOWPAYMENTS_API_KEY")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_default()
}

fn nowpayments_ipn_secret(info: &Value) -> String {
    if let Ok(env_secret) = std::env::var("NOWPAYMENTS_IPN_SECRET") {
        let trimmed = env_secret.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    gateways::info_str(info, "ipn_secret")
}

fn sort_json_keys(v: Value) -> Value {
    match v {
        Value::Object(map) => {
            let mut sorted = BTreeMap::new();
            for (k, val) in map {
                sorted.insert(k, sort_json_keys(val));
            }
            let mut out = Map::new();
            for (k, val) in sorted {
                out.insert(k, val);
            }
            Value::Object(out)
        }
        Value::Array(arr) => Value::Array(arr.into_iter().map(sort_json_keys).collect()),
        other => other,
    }
}

pub(crate) fn verify_nowpayments_ipn_sig(raw_body: &[u8], sig_header: &str, secret: &str) -> bool {
    let secret = secret.trim();
    let sig = sig_header.trim().to_ascii_lowercase();
    if secret.is_empty() || sig.is_empty() {
        return false;
    }
    let Ok(parsed) = serde_json::from_slice::<Value>(raw_body) else {
        return false;
    };
    let canonical = serde_json::to_string(&sort_json_keys(parsed)).unwrap_or_default();
    let expected = gateways::hex_lower(&gateways::hmac_sha512(secret.as_bytes(), canonical.as_bytes()));
    helpers::constant_time_eq(sig.as_bytes(), expected.as_bytes())
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn initiate_nowpayments(
    site: &Site,
    gw: &GatewayRow,
    info: &Value,
    user_id: Option<i64>,
    ip: &str,
    price: f64,
    currency: &str,
    payload: &Value,
    payload_json: &str,
) -> laravel::Result<InitOutcome> {
    let api_key = nowpayments_api_key(info);
    if api_key.is_empty() {
        return Ok(InitOutcome::fail("درگاه NOWPayments تنظیم نشده است."));
    }
    let oid = gateways::order_id("NOWP");
    let cur = {
        let c = currency.trim().to_ascii_lowercase();
        if c.is_empty() { "usd".to_string() } else { c }
    };
    let cur_upper = cur.to_ascii_uppercase();
    let db_id = gateways::insert_transaction_returning_id(NewTransaction {
        gateway_id: gw.id,
        user_id,
        amount: price,
        currency: &cur_upper,
        transaction_id: &oid,
        order_id: &oid,
        ip,
        payment_url: None,
        payload_json,
    })
    .await?;

    let base = gateways::api_base("NOWPAYMENTS_API_BASE", "https://api.nowpayments.io");
    let ipn_url = gateways::callback_url(site, info, "/nowpayments/ipn");
    let success_url = format!("{}/success", site.base_url());
    let cancel_url = format!("{}/nowpayments/cancel", site.base_url());
    let body = json!({
        "price_amount": price,
        "price_currency": cur,
        "order_id": db_id.to_string(),
        "order_description": gateways::field_text(payload, "package_title"),
        "ipn_callback_url": ipn_url,
        "success_url": success_url,
        "cancel_url": cancel_url,
    });
    let response = match client::post(format!("{}/v1/invoice", base))
        .header("x-api-key", api_key.as_str())
        .accept_json()
        .timeout(30.seconds())
        .json(&body)
        .await
    {
        Ok(r) => r,
        Err(_) => {
            let _ = db::query!(
                "UPDATE transactions SET status = 'failed', payload = NULL, updated_at = NOW() WHERE id = {db_id}"
            )
            .update()
            .await;
            return Ok(InitOutcome::fail("خطا در اتصال به درگاه کریپتو."));
        }
    };
    let result = response.json::<Value>().unwrap_or(Value::Null);
    if response.successful() {
        if let (Some(inv_id), Some(inv_url)) = (
            gateways::field_str(&result, "id"),
            gateways::field_str(&result, "invoice_url"),
        ) {
            db::query!(
                "UPDATE transactions SET transaction_id = {inv_id}, payment_url = {inv_url}, updated_at = NOW() WHERE id = {db_id}"
            )
            .update()
            .await?;
            return Ok(InitOutcome::go_with_id(inv_url, inv_id, db_id));
        }
    }
    let _ = db::query!(
        "UPDATE transactions SET status = 'failed', payload = NULL, updated_at = NOW() WHERE id = {db_id}"
    )
    .update()
    .await;
    let msg = gateways::field_str(&result, "message")
        .unwrap_or_else(|| "خطا در اتصال به درگاه کریپتو.".to_string());
    Ok(InitOutcome::fail(msg))
}

fn json_f64(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(|x| {
        x.as_f64()
            .or_else(|| x.as_str().and_then(|s| s.trim().parse::<f64>().ok()))
    })
}

/// `POST /nowpayments/ipn` — webhook callback for cryptocurrency payments.
pub async fn nowpayments_ipn(request: Request) -> laravel::Result<Response> {
    let sig_header = request.header("x-nowpayments-sig").unwrap_or("").to_string();
    let Some(raw_bytes) = request.content().map(|b| b.to_vec()) else {
        return Ok(Json(json!({"ok": false, "error": "invalid signature"}))
            .into_response()
            .with_status(StatusCode::UNAUTHORIZED));
    };
    let gw = gateways::gateway_by_keyword("nowpayments").await?;
    let info = gw
        .as_ref()
        .map(gateways::info_value)
        .unwrap_or_else(|| json!({}));
    let secret = nowpayments_ipn_secret(&info);
    if !verify_nowpayments_ipn_sig(&raw_bytes, &sig_header, &secret) {
        return Ok(Json(json!({"ok": false, "error": "invalid signature"}))
            .into_response()
            .with_status(StatusCode::UNAUTHORIZED));
    }

    let raw_str = String::from_utf8_lossy(&raw_bytes).to_string();
    let payload: Value = serde_json::from_slice(&raw_bytes).unwrap_or(Value::Null);
    let order_id = gateways::field_text(&payload, "order_id");
    let pay_status = gateways::field_text(&payload, "payment_status").to_ascii_lowercase();
    let payment_id = gateways::field_text(&payload, "payment_id");
    if order_id.is_empty() {
        return Ok(Json(json!({"ok": false, "error": "missing order_id"}))
            .into_response()
            .with_status(StatusCode::BAD_REQUEST));
    }
    let mapped = match pay_status.as_str() {
        "finished" | "confirmed" => "success",
        "failed" | "refunded" | "expired" => "failed",
        _ => "pending",
    };

    let parsed_id: i64 = order_id.parse().unwrap_or(-1);
    let locked = db::transaction(async |tx| -> laravel::Result<Option<gateways::TxRow>> {
        let row = db::query!(
            tx,
            "SELECT t.id, t.user_id, t.gateway_id, CAST(t.amount AS DOUBLE) AS amount, \
                    CAST(t.currency AS CHAR) AS currency, CAST(t.transaction_id AS CHAR) AS transaction_id, \
                    CAST(t.order_id AS CHAR) AS order_id, t.sale_order_id, t.sale_reference_id, \
                    CAST(t.status AS CHAR) AS status, CAST(t.payload AS CHAR) AS payload \
             FROM transactions t \
             LEFT JOIN payment_gateways pg ON pg.id = t.gateway_id \
             WHERE (t.id = {parsed_id} OR t.order_id = {order_id}) \
               AND (pg.keyword = 'nowpayments' OR t.gateway_id = 9003 \
                    OR (t.payload IS NOT NULL AND JSON_VALID(t.payload) \
                        AND JSON_UNQUOTE(JSON_EXTRACT(t.payload, '$.payment_method')) = 'nowpayments')) \
             ORDER BY t.id ASC LIMIT 1 FOR UPDATE"
        )
        .select_one_as::<gateways::TxRow>()
        .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        if row.status.as_deref() != Some("pending") {
            return Ok(None);
        }
        let tid = row.id;
        db::query!(
            tx,
            "UPDATE transactions SET status = 'processing', updated_at = NOW() WHERE id = {tid}"
        )
        .update()
        .await?;
        Ok(Some(row))
    })
    .await?;

    let Some(tx) = locked else {
        return Ok(Json(json!({"ok": true, "status": mapped})).into_response());
    };

    match mapped {
        "success" => {
            let actually_paid = json_f64(&payload, "actually_paid").unwrap_or(0.0);
            let price_amount = json_f64(&payload, "price_amount").unwrap_or(0.0);
            if actually_paid + 1e-8 < price_amount
                || !gateways::amount_ok_f64(Some(price_amount), tx.amount)
            {
                gateways::mark_failed(tx.id).await?;
                return Ok(Json(json!({"ok": false, "error": "underpaid or amount mismatch"}))
                    .into_response()
                    .with_status(StatusCode::UNPROCESSABLE_ENTITY));
            }
            let track = if payment_id.is_empty() { None } else { Some(payment_id.as_str()) };
            gateways::mark_success(tx.id, track).await?;
            if let GrantOutcome::Granted { invoice, .. } =
                gateways::grant_purchase_core(&tx, raw_str).await?
            {
                gateways::dispatch_invoice_email(&invoice).await;
            }
        }
        "failed" => {
            gateways::mark_failed(tx.id).await?;
        }
        _ => {
            gateways::mark_pending(tx.id).await?;
        }
    }
    Ok(Json(json!({"ok": true, "status": mapped})).into_response())
}

/// `GET /nowpayments/cancel`
pub async fn nowpayments_cancel(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    session.flash("warning", "پرداخت کریپتو لغو شد.");
    Ok(Redirect::to(&format!("{}/pricing", site.base_url())).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_contains_iranian_balepay_c2c_and_crypto() {
        assert_eq!(gateway_registry().len(), 9);
        assert!(find_plugin("زرین‌پال").is_some());
        assert!(find_plugin("balepay").is_some());
        assert!(find_plugin("بله‌پی").is_some());
        assert!(find_plugin("کارت به کارت").is_some());
        assert!(find_plugin("c2c").is_some());
        assert!(find_plugin("crypto").is_some());
        assert!(find_plugin("usdt").is_some());
        assert!(find_plugin("unknown_gw").is_none());
    }

    #[test]
    fn c2c_validators_enforce_tracking_and_last4() {
        assert!(is_valid_tracking_code("123456"));
        assert!(!is_valid_tracking_code("12"));
        assert!(is_valid_card_last4("6037"));
        assert!(!is_valid_card_last4("12"));
        assert!(!is_valid_card_last4("12345"));
    }

    #[test]
    fn c2c_ownership_checks_session_tx_or_authenticated_user() {
        assert!(is_c2c_authorized(Some(42), None, 42, None));
        assert!(!is_c2c_authorized(Some(41), None, 42, None));
        assert!(!is_c2c_authorized(None, None, 42, None));
        assert!(is_c2c_authorized(None, Some(7), 42, Some(7)));
        assert!(!is_c2c_authorized(None, Some(8), 42, Some(7)));
        assert!(!is_c2c_authorized(None, Some(7), 42, None));
    }

    #[test]
    fn nowpayments_ipn_sig_verifies_canonical_sorted_json_hmac_sha512() {
        let secret = "ipn_secret_xyz";
        let raw = br#"{"z_field":1,"a_obj":{"d":4,"b":2},"payment_status":"finished"}"#;
        let canonical = r#"{"a_obj":{"b":2,"d":4},"payment_status":"finished","z_field":1}"#;
        let sig = gateways::hex_lower(&gateways::hmac_sha512(secret.as_bytes(), canonical.as_bytes()));

        assert!(verify_nowpayments_ipn_sig(raw, &sig, secret));
        assert!(verify_nowpayments_ipn_sig(raw, &sig.to_ascii_uppercase(), secret));
        assert!(!verify_nowpayments_ipn_sig(raw, "badhex", secret));
        assert!(!verify_nowpayments_ipn_sig(raw, "", secret));
        assert!(!verify_nowpayments_ipn_sig(raw, &sig, ""));
        assert!(!verify_nowpayments_ipn_sig(b"not json", &sig, secret));
    }
}
