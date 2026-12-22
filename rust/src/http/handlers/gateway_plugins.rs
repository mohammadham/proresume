//! Pluggable payment gateway registry and new plugins:
//! - Wraps metadata for the 6 existing Iranian gateways (`zarinpal`, `zibal`,
//!   `idpay`, `nextpay`, `payir`, `mellat`)
//! - Adds `balepay` (Bale Pay plugin)
//! - Adds `card_to_card` (کارت به کارت manual transfer plugin with admin review)
//! - Adds `nowpayments` (Crypto gateway plugin — USDT/BTC/TRX/ETH)
//!
//! All plugins are registered in `gateway_registry()` so checkout, admin UI,
//! and future gateways follow one consistent extensible contract.

use std::collections::HashMap;

use laravel::config::Section;
use laravel::db;
use laravel::http::{IntoResponse, Json, Redirect, Request, Response};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::json;

use crate::config::site::Site;
use crate::support::ssr::{admin_nav, esc, html_response, panel_brand, render_panel, PanelPage};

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
    gateway: Option<String>,
    amount: f64,
    currency: Option<String>,
    status: Option<String>,
    tracking_code: Option<String>,
    created_at: Option<String>,
}

async fn require_admin(session: &Session, site: &Site) -> Result<AdminSessionRow, Response> {
    let Some(aid) = session.get::<i64>("admin_id") else {
        return Err(Redirect::to(&format!("{}/admin/login", site.base_url())).into_response());
    };
    let row = db::query!("SELECT id, username, status FROM admins WHERE id = {aid} LIMIT 1")
        .select_one_as::<AdminSessionRow>()
        .await
        .ok()
        .flatten();
    match row {
        Some(a) if a.status == 1 => Ok(a),
        _ => {
            session.forget("admin_id");
            Err(Redirect::to(&format!("{}/admin/login", site.base_url())).into_response())
        }
    }
}

/// `GET /admin/gateways/plugins` — lists all pluggable gateways in the registry.
pub async fn admin_plugins_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let admin = match require_admin(&session, &site).await {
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
    let nav = admin_nav("plugins", rtl);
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
pub async fn admin_transactions_index(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    let admin = match require_admin(&session, &site).await {
        Ok(a) => a,
        Err(r) => return Ok(r),
    };
    let (brand, color, rtl) = panel_brand(&session).await;
    let csrf = session.token();
    let rows = db::query!(
        "SELECT t.id, \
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
    let nav = admin_nav("transactions", rtl);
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

/// `GET /card-to-card/pay/{tx_id}` — responsive RTL transfer page.
pub async fn c2c_page(
    session: Session,
    Params(tx_id): Params<i64>,
) -> laravel::Result<Response> {
    let tx = db::query!(
        "SELECT t.id, \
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
    .await?;
    let Some(tx) = tx else {
        return Err(laravel::abort(404));
    };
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
    if tx_id <= 0 || !is_valid_tracking_code(tracking) || !is_valid_card_last4(last4) {
        session.flash("error", "کد پیگیری یا چهار رقم آخر کارت معتبر نیست.");
        return Ok(Redirect::to(&format!("{}/card-to-card/pay/{}", site.base_url(), tx_id)).into_response());
    }
    let stored = format!("C2C:{}:{}", last4, tracking);
    db::query!(
        "UPDATE transactions t \
         LEFT JOIN payment_gateways pg ON pg.id = t.gateway_id \
         SET t.tracking_code = {stored}, t.status = 'pending_review', t.updated_at = NOW() \
         WHERE t.id = {tx_id} AND t.status = 'pending' \
           AND (pg.keyword IN ('card_to_card', 'card-to-card', 'c2c') \
                OR (t.payload IS NOT NULL AND JSON_VALID(t.payload) \
                    AND JSON_UNQUOTE(JSON_EXTRACT(t.payload, '$.payment_method')) IN ('card_to_card', 'card-to-card', 'c2c')))"
    )
    .update()
    .await?;
    session.flash(
        "success",
        "اطلاعات واریز کارت به کارت ثبت شد و پس از تأیید مدیر فعال می‌شود.",
    );
    Ok(Redirect::to(&format!("{}/membership/offline/success", site.base_url())).into_response())
}

/// `GET /card-to-card/cancel`
pub async fn c2c_cancel(session: Session, site: Section<Site>) -> laravel::Result<Response> {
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
    if let Err(r) = require_admin(&session, &site).await {
        return Ok(r);
    }
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let new_status = if f.get("decision").map(|s| s == "approve").unwrap_or(false) {
        "success"
    } else {
        "failed"
    };
    db::query!(
        "UPDATE transactions t \
         LEFT JOIN payment_gateways pg ON pg.id = t.gateway_id \
         SET t.status = {new_status}, t.updated_at = NOW() \
         WHERE t.id = {id} \
           AND (pg.keyword IN ('card_to_card', 'card-to-card', 'c2c') \
                OR t.tracking_code LIKE 'C2C:%' \
                OR (t.payload IS NOT NULL AND JSON_VALID(t.payload) \
                    AND JSON_UNQUOTE(JSON_EXTRACT(t.payload, '$.payment_method')) IN ('card_to_card', 'card-to-card', 'c2c')))"
    )
    .update()
    .await?;
    session.flash("success", format!("Card-to-Card transaction #{} marked {}.", id, new_status));
    Ok(Redirect::to(&format!("{}/admin/transactions", site.base_url())).into_response())
}

// ---------------------------------------------------------------------------
// BalePay Plugin (بله‌پی)
// ---------------------------------------------------------------------------

/// `GET|POST /balepay/success` — callback handler for BalePay plugin.
pub async fn balepay_success(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let authority = f.get("Authority").or_else(|| f.get("authority")).cloned().unwrap_or_default();
    let status = f.get("Status").or_else(|| f.get("status")).cloned().unwrap_or_default();
    if authority.is_empty() || status.eq_ignore_ascii_case("NOK") {
        session.flash("error", "پرداخت بله‌پی لغو یا ناموفق بود.");
        return Ok(Redirect::to(&format!("{}/pricing", site.base_url())).into_response());
    }
    db::query!(
        "UPDATE transactions t \
         LEFT JOIN payment_gateways pg ON pg.id = t.gateway_id \
         SET t.status = 'success', t.tracking_code = {authority}, t.updated_at = NOW() \
         WHERE (t.transaction_id = {authority} OR t.order_id = {authority}) \
           AND t.status = 'pending' \
           AND (pg.keyword = 'balepay' \
                OR (t.payload IS NOT NULL AND JSON_VALID(t.payload) \
                    AND JSON_UNQUOTE(JSON_EXTRACT(t.payload, '$.payment_method')) = 'balepay'))"
    )
    .update()
    .await?;
    session.flash("success", "پرداخت بله‌پی با موفقیت ثبت شد.");
    Ok(Redirect::to(&format!("{}/success", site.base_url())).into_response())
}

/// `GET /balepay/cancel/membership`
pub async fn balepay_cancel(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    session.flash("warning", "پرداخت بله‌پی لغو شد.");
    Ok(Redirect::to(&format!("{}/pricing", site.base_url())).into_response())
}

// ---------------------------------------------------------------------------
// Crypto Plugin (NOWPayments — USDT / BTC / TRX / ETH)
// ---------------------------------------------------------------------------

/// `POST /nowpayments/ipn` — webhook callback for cryptocurrency payments.
pub async fn nowpayments_ipn(request: Request) -> laravel::Result<Response> {
    let f = request.parse::<HashMap<String, String>>().unwrap_or_default();
    let order_id = f.get("order_id").cloned().unwrap_or_default();
    let pay_status = f.get("payment_status").cloned().unwrap_or_default();
    let payment_id = f.get("payment_id").cloned().unwrap_or_default();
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
    if let Ok(tx_id) = order_id.parse::<i64>() {
        db::query!(
            "UPDATE transactions t \
             LEFT JOIN payment_gateways pg ON pg.id = t.gateway_id \
             SET t.status = {mapped}, t.tracking_code = {payment_id}, t.updated_at = NOW() \
             WHERE t.id = {tx_id} AND t.status = 'pending' \
               AND (pg.keyword = 'nowpayments' \
                    OR (t.payload IS NOT NULL AND JSON_VALID(t.payload) \
                        AND JSON_UNQUOTE(JSON_EXTRACT(t.payload, '$.payment_method')) = 'nowpayments'))"
        )
        .update()
        .await?;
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
}
