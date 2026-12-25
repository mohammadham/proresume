//! Online payment gateways of the PHP reference:
//! ZarinPal, Zibal, IDPay, NextPay, Pay.ir and Bank Mellat (membership checkout).
//!
//! Callbacks are public routes without CSRF. Each callback:
//! 1. locks the transaction row (`SELECT ... FOR UPDATE`) and only accepts status
//!    `pending` (any other status is a duplicate/already-processed callback),
//! 2. marks it `processing` inside that transaction,
//! 3. verifies the payment with the provider and checks the amount,
//! 4. marks it `success`, stores the checkout payload in `transactions.payload`
//!    at initiation (never trusts the client again), and grants the membership.
//! On a network error during verification the row goes back to `pending` so the
//! provider can retry the callback.

use laravel::config::Section;
use laravel::db;
use laravel::http::{client, IntoResponse, Json, Redirect, Request, Response};
use laravel::prelude::*;
use laravel::time::ToSpan;
use serde_json::{json, Value};

use crate::config::site::Site;
use crate::http::handlers::{checkout, gateway_plugins};
use crate::support::{helpers, mail};

// ---------------------------------------------------------------------------
// Pure-Rust SHA-256 / SHA-512 / HMAC helpers (no extra Cargo.toml deps)
// ---------------------------------------------------------------------------

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

pub(crate) fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let bit_len = (data.len() as u64) * 8;
    let mut padded = data.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

const SHA512_K: [u64; 80] = [
    0x428a2f98d728ae22, 0x7137449123ef65cd, 0xb5c0fbcfec4d3b2f, 0xe9b5dba58189dbbc,
    0x3956c25bf348b538, 0x59f111f1b605d019, 0x923f82a4af194f9b, 0xab1c5ed5da6d8118,
    0xd807aa98a3030242, 0x12835b0145706fbe, 0x243185be4ee4b28c, 0x550c7dc3d5ffb4e2,
    0x72be5d74f27b896f, 0x80deb1fe3b1696b1, 0x9bdc06a725c71235, 0xc19bf174cf692694,
    0xe49b69c19ef14ad2, 0xefbe4786384f25e3, 0x0fc19dc68b8cd5b5, 0x240ca1cc77ac9c65,
    0x2de92c6f592b0275, 0x4a7484aa6ea6e483, 0x5cb0a9dcbd41fbd4, 0x76f988da831153b5,
    0x983e5152ee66dfab, 0xa831c66d2db43210, 0xb00327c898fb213f, 0xbf597fc7beef0ee4,
    0xc6e00bf33da88fc2, 0xd5a79147930aa725, 0x06ca6351e003826f, 0x142929670a0e6e70,
    0x27b70a8546d22ffc, 0x2e1b21385c26c926, 0x4d2c6dfc5ac42aed, 0x53380d139d95b3df,
    0x650a73548baf63de, 0x766a0abb3c77b2a8, 0x81c2c92e47edaee6, 0x92722c851482353b,
    0xa2bfe8a14cf10364, 0xa81a664bbc423001, 0xc24b8b70d0f89791, 0xc76c51a30654be30,
    0xd192e819d6ef5218, 0xd69906245565a910, 0xf40e35855771202a, 0x106aa07032bbd1b8,
    0x19a4c116b8d2d0c8, 0x1e376c085141ab53, 0x2748774cdf8eeb99, 0x34b0bcb5e19b48a8,
    0x391c0cb3c5c95a63, 0x4ed8aa4ae3418acb, 0x5b9cca4f7763e373, 0x682e6ff3d6b2b8a3,
    0x748f82ee5defb2fc, 0x78a5636f43172f60, 0x84c87814a1f0ab72, 0x8cc702081a6439ec,
    0x90befffa23631e28, 0xa4506cebde82bde9, 0xbef9a3f7b2c67915, 0xc67178f2e372532b,
    0xca273eceea26619c, 0xd186b8c721c0c207, 0xeada7dd6cde0eb1e, 0xf57d4f7fee6ed178,
    0x06f067aa72176fba, 0x0a637dc5a2c898a6, 0x113f9804bef90dae, 0x1b710b35131c471b,
    0x28db77f523047d84, 0x32caab7b40c72493, 0x3c9ebe0a15c9bebc, 0x431d67c49c100d4c,
    0x4cc5d4becb3e42b6, 0x597f299cfc657e2a, 0x5fcb6fab3ad6faec, 0x6c44198c4a475817,
];

pub(crate) fn sha512(data: &[u8]) -> [u8; 64] {
    let mut h: [u64; 8] = [
        0x6a09e667f3bcc908, 0xbb67ae8584caa73b, 0x3c6ef372fe94f82b, 0xa54ff53a5f1d36f1,
        0x510e527fade682d1, 0x9b05688c2b3e6c1f, 0x1f83d9abfb41bd6b, 0x5be0cd19137e2179,
    ];
    let bit_len = (data.len() as u128) * 8;
    let mut padded = data.to_vec();
    padded.push(0x80);
    while (padded.len() % 128) != 112 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(128) {
        let mut w = [0u64; 80];
        for i in 0..16 {
            w[i] = u64::from_be_bytes([
                chunk[i * 8],
                chunk[i * 8 + 1],
                chunk[i * 8 + 2],
                chunk[i * 8 + 3],
                chunk[i * 8 + 4],
                chunk[i * 8 + 5],
                chunk[i * 8 + 6],
                chunk[i * 8 + 7],
            ]);
        }
        for i in 16..80 {
            let s0 = w[i - 15].rotate_right(1) ^ w[i - 15].rotate_right(8) ^ (w[i - 15] >> 7);
            let s1 = w[i - 2].rotate_right(19) ^ w[i - 2].rotate_right(61) ^ (w[i - 2] >> 6);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..80 {
            let s1 = e.rotate_right(14) ^ e.rotate_right(18) ^ e.rotate_right(41);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA512_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(28) ^ a.rotate_right(34) ^ a.rotate_right(39);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 64];
    for (i, word) in h.iter().enumerate() {
        out[i * 8..i * 8 + 8].copy_from_slice(&word.to_be_bytes());
    }
    out
}

pub(crate) fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut key_block = [0u8; 64];
    if key.len() > 64 {
        let hashed = sha256(key);
        key_block[..32].copy_from_slice(&hashed);
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for i in 0..64 {
        ipad[i] ^= key_block[i];
        opad[i] ^= key_block[i];
    }
    let mut inner = Vec::with_capacity(64 + data.len());
    inner.extend_from_slice(&ipad);
    inner.extend_from_slice(data);
    let inner_hash = sha256(&inner);
    let mut outer = Vec::with_capacity(64 + 32);
    outer.extend_from_slice(&opad);
    outer.extend_from_slice(&inner_hash);
    sha256(&outer)
}

pub(crate) fn hmac_sha512(key: &[u8], data: &[u8]) -> [u8; 64] {
    let mut key_block = [0u8; 128];
    if key.len() > 128 {
        let hashed = sha512(key);
        key_block[..64].copy_from_slice(&hashed);
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0x36u8; 128];
    let mut opad = [0x5cu8; 128];
    for i in 0..128 {
        ipad[i] ^= key_block[i];
        opad[i] ^= key_block[i];
    }
    let mut inner = Vec::with_capacity(128 + data.len());
    inner.extend_from_slice(&ipad);
    inner.extend_from_slice(data);
    let inner_hash = sha512(&inner);
    let mut outer = Vec::with_capacity(128 + 64);
    outer.extend_from_slice(&opad);
    outer.extend_from_slice(&inner_hash);
    sha512(&outer)
}

pub(crate) fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

pub(crate) fn base64_encode(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 63) as usize] as char } else { '=' });
    }
    out
}

// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, db::FromRow)]
pub(crate) struct GatewayRow {
    pub id: i64,
    pub status: i64,
    pub information: Option<String>,
}

#[derive(Debug, Clone, db::FromRow)]
pub(crate) struct TxRow {
    pub id: i64,
    pub user_id: Option<i64>,
    pub gateway_id: i64,
    pub amount: f64,
    pub currency: Option<String>,
    pub transaction_id: Option<String>,
    pub order_id: Option<String>,
    pub sale_order_id: Option<i64>,
    pub sale_reference_id: Option<i64>,
    pub status: Option<String>,
    pub payload: Option<String>,
}

pub(crate) enum TxLock {
    NotFound,
    Already,
    Ready(TxRow),
}

pub(crate) struct InitOutcome {
    pub redirect: Option<String>,
    pub error: Option<String>,
    pub txn_id: Option<String>,
    pub tx_db_id: Option<i64>,
    pub immediate_grant: Option<(i64, String)>,
}

impl InitOutcome {
    pub(crate) fn go(url: String, txn_id: String) -> Self {
        Self {
            redirect: Some(url),
            error: None,
            txn_id: Some(txn_id),
            tx_db_id: None,
            immediate_grant: None,
        }
    }
    pub(crate) fn go_with_id(url: String, txn_id: String, tx_db_id: i64) -> Self {
        Self {
            redirect: Some(url),
            error: None,
            txn_id: Some(txn_id),
            tx_db_id: Some(tx_db_id),
            immediate_grant: None,
        }
    }
    #[allow(dead_code)]
    pub(crate) fn immediate(tx_db_id: i64, details_json: String) -> Self {
        Self {
            redirect: None,
            error: None,
            txn_id: None,
            tx_db_id: Some(tx_db_id),
            immediate_grant: Some((tx_db_id, details_json)),
        }
    }
    pub(crate) fn fail(message: impl Into<String>) -> Self {
        Self {
            redirect: None,
            error: Some(message.into()),
            txn_id: None,
            tx_db_id: None,
            immediate_grant: None,
        }
    }
}

pub(crate) fn info_value(gw: &GatewayRow) -> Value {
    gw.information
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .and_then(|s| serde_json::from_str::<Value>(s).ok())
        .unwrap_or_else(|| json!({}))
}

pub(crate) fn info_str(info: &Value, key: &str) -> String {
    match info.get(key) {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => if *b { "1".to_string() } else { "0".to_string() },
        _ => String::new(),
    }
}

pub(crate) fn sandbox_on(info: &Value) -> bool {
    for key in ["sandbox_status", "sandbox_check", "iyzico_mode"] {
        match info.get(key) {
            Some(Value::Bool(b)) if *b => return true,
            Some(Value::Number(n)) if n.as_i64().unwrap_or(0) != 0 => return true,
            Some(Value::String(s)) => {
                let t = s.trim().to_ascii_lowercase();
                if t == "1" || t == "true" || t == "on" {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

pub(crate) fn api_base(env_key: &str, default: &str) -> String {
    std::env::var(env_key)
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| default.to_string())
        .trim_end_matches('/')
        .to_string()
}

pub(crate) fn callback_url(site: &Site, info: &Value, path: &str) -> String {
    let configured = info_str(info, "callback_url");
    let base = site.base_url();
    if !configured.is_empty() && configured.starts_with(&base) {
        configured
    } else {
        format!("{}{}", base, path)
    }
}

pub(crate) fn order_id(prefix: &str) -> String {
    format!("{}_{}", prefix, laravel::str::random(32).to_lowercase())
}

fn random_digits(len: usize) -> String {
    let mut out = String::new();
    while out.len() < len {
        for c in laravel::str::random(64).chars() {
            if c.is_ascii_digit() {
                if out.is_empty() && c == '0' {
                    continue;
                }
                out.push(c);
                if out.len() == len {
                    break;
                }
            }
        }
    }
    out
}

fn val_i64(v: &Value) -> Option<i64> {
    v.as_i64()
        .or_else(|| v.as_f64().map(|f| f as i64))
        .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
}

fn val_str(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(if *b { "1".to_string() } else { "0".to_string() }),
        _ => None,
    }
}

pub(crate) fn field_i64(v: &Value, key: &str) -> Option<i64> {
    v.get(key).and_then(val_i64)
}

pub(crate) fn field_str(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(val_str)
}

pub(crate) fn field_text(v: &Value, key: &str) -> String {
    field_str(v, key).unwrap_or_default()
}

pub(crate) async fn gateway_by_keyword(keyword: &str) -> laravel::Result<Option<GatewayRow>> {
    db::query!(
        "SELECT id, status, CAST(information AS CHAR) AS information FROM payment_gateways WHERE keyword = {keyword} LIMIT 1"
    )
    .select_one_as::<GatewayRow>()
    .await
}

pub(crate) fn plugin_synthetic_id(keyword: &str) -> i64 {
    match keyword {
        "balepay" => 9001,
        "card_to_card" => 9002,
        "nowpayments" => 9003,
        _ => 9099,
    }
}

/// PHP method names + plugin aliases accepted by CheckoutController.
pub(crate) fn method_keyword(method: &str) -> Option<&'static str> {
    match method.trim().to_ascii_lowercase().as_str() {
        "zarinpal" | "زرین‌پال" | "زرین پال" => Some("zarinpal"),
        "zibal" | "زیبال" => Some("zibal"),
        "idpay" | "آیدی‌پی" | "آیدی پی" => Some("idpay"),
        "nextpay" | "نکست‌پی" | "نکست پی" => Some("nextpay"),
        "pay.ir" | "payir" | "پی‌آی‌آر" | "پی آی آر" => Some("payir"),
        "bank mellat" | "mellat" | "behpardakht" | "به پرداخت ملت" | "ملت" => Some("mellat"),
        "balepay" | "bale" | "بله‌پی" | "بله پی" | "بله" => Some("balepay"),
        "card_to_card" | "card-to-card" | "c2c" | "کارت به کارت" | "کارت‌به‌کارت" => Some("card_to_card"),
        "nowpayments" | "crypto" | "usdt" | "crypto (nowpayments)" | "کریپتو" | "ارز دیجیتال" => Some("nowpayments"),
        "stripe" | "استرایپ" => Some("stripe"),
        "paypal" | "پی‌پال" => Some("paypal"),
        "iyzico" => Some("iyzico"),
        _ => None,
    }
}

pub(crate) fn request_ip(request: &Request) -> String {
    request
        .header("x-forwarded-for")
        .and_then(|v| v.split(',').next())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| request.ip().to_string())
}

pub(crate) struct NewTransaction<'a> {
    pub gateway_id: i64,
    pub user_id: Option<i64>,
    pub amount: f64,
    pub currency: &'a str,
    pub transaction_id: &'a str,
    pub order_id: &'a str,
    pub ip: &'a str,
    pub payment_url: Option<&'a str>,
    pub payload_json: &'a str,
}

pub(crate) async fn insert_transaction_returning_id(t: NewTransaction<'_>) -> laravel::Result<i64> {
    let NewTransaction {
        gateway_id,
        user_id,
        amount,
        currency,
        transaction_id,
        order_id,
        ip,
        payment_url,
        payload_json,
    } = t;
    db::query!(
        "INSERT INTO transactions (user_id, gateway_id, amount, currency, transaction_id, order_id, status, ip, payment_url, payload, created_at, updated_at) VALUES ({user_id}, {gateway_id}, {amount}, {currency}, {transaction_id}, {order_id}, 'pending', {ip}, {payment_url}, {payload_json}, NOW(), NOW())"
    )
    .insert_returning_id()
    .await?
    .or_abort(500)
}

pub(crate) async fn insert_transaction(t: NewTransaction<'_>) -> laravel::Result<()> {
    let _ = insert_transaction_returning_id(t).await?;
    Ok(())
}

pub(crate) async fn lock_transaction(ident: &str, gateway_id: i64) -> laravel::Result<TxLock> {
    db::transaction(async |tx| -> laravel::Result<TxLock> {
        let row = db::query!(
            tx,
            "SELECT id, user_id, gateway_id, CAST(amount AS DOUBLE) AS amount, CAST(currency AS CHAR) AS currency, CAST(transaction_id AS CHAR) AS transaction_id, CAST(order_id AS CHAR) AS order_id, sale_order_id, sale_reference_id, CAST(status AS CHAR) AS status, CAST(payload AS CHAR) AS payload FROM transactions WHERE transaction_id = {ident} AND gateway_id = {gateway_id} ORDER BY id ASC LIMIT 1 FOR UPDATE"
        )
        .select_one_as::<TxRow>()
        .await?;
        match row {
            None => Ok(TxLock::NotFound),
            Some(row) => {
                if row.status.as_deref() != Some("pending") {
                    return Ok(TxLock::Already);
                }
                let id = row.id;
                db::query!(tx, "UPDATE transactions SET status = 'processing', updated_at = NOW() WHERE id = {id}")
                    .update()
                    .await?;
                Ok(TxLock::Ready(row))
            }
        }
    })
    .await
}

pub(crate) async fn mark_failed(id: i64) -> laravel::Result<()> {
    db::query!(
        "UPDATE transactions SET status = 'failed', payload = NULL, updated_at = NOW() WHERE id = {id} AND status = 'processing'"
    )
    .update()
    .await?;
    Ok(())
}

/// Verification could not reach the provider: put the row back to `pending`
/// so a later callback (or provider retry) can verify it again.
pub(crate) async fn mark_pending(id: i64) -> laravel::Result<()> {
    db::query!(
        "UPDATE transactions SET status = 'pending', updated_at = NOW() WHERE id = {id} AND status = 'processing'"
    )
    .update()
    .await?;
    Ok(())
}

pub(crate) async fn mark_success(id: i64, tracking_code: Option<&str>) -> laravel::Result<()> {
    db::query!(
        "UPDATE transactions SET status = 'success', tracking_code = {tracking_code}, updated_at = NOW() WHERE id = {id} AND status = 'processing'"
    )
    .update()
    .await?;
    Ok(())
}

fn retry_url(session: &Session, site: &Site) -> String {
    if let Some(v) = session.get::<Value>("checkout_return") {
        let return_to = v.get("return_to").and_then(|x| x.as_str()).unwrap_or("");
        if !return_to.is_empty() && return_to.starts_with('/') && !return_to.starts_with("//") {
            return format!("{}{}", site.base_url(), return_to);
        }
        let pid = v
            .get("package_id")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        let ptype = v
            .get("package_type")
            .and_then(|x| x.as_str())
            .unwrap_or("regular")
            .to_string();
        if !pid.is_empty() {
            return format!(
                "{}/registration/step-1/{}/{}",
                site.base_url(),
                ptype,
                pid
            );
        }
    }
    format!("{}/pricing", site.base_url())
}

pub(crate) fn failure_redirect(session: &Session, site: &Site, message: &str) -> Response {
    session.flash("error", message.to_string());
    Redirect::to(retry_url(session, site)).into_response()
}

pub(crate) fn already_processed_redirect(session: &Session, site: &Site) -> Response {
    session.flash("warning", "این تراکنش قبلاً پردازش شده است.".to_string());
    Redirect::to(retry_url(session, site)).into_response()
}

pub(crate) struct InvoicePayload {
    pub language_id: i64,
    pub template_type: String,
    pub first_name: String,
    pub last_name: String,
    pub username: String,
    pub email: String,
    pub phone: String,
    pub package_title: String,
    pub package_price: f64,
    pub amount: f64,
    pub payment_method: String,
    pub start_date: Option<String>,
    pub expire_date: Option<String>,
    pub currency: String,
    pub currency_position: String,
    pub website_title: String,
    pub order_id: String,
}

pub(crate) enum GrantOutcome {
    Granted {
        #[allow(dead_code)]
        user_id: i64,
        invoice: InvoicePayload,
    },
    MissingPayload,
}

/// Session-free purchase-granting core: provisions the user/membership inside
/// `checkout::store()` (atomic DB transaction), marks the transaction `success`
/// with `payload = NULL`, and returns the invoice payload so callers can send
/// emails strictly outside any DB transaction.
pub(crate) async fn grant_purchase_core(
    tx: &TxRow,
    details_json: String,
) -> laravel::Result<GrantOutcome> {
    let mut payload: Value = tx
        .payload
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .and_then(|s| serde_json::from_str::<Value>(s).ok())
        .unwrap_or(Value::Null);
    if !payload.is_object() {
        return Ok(GrantOutcome::MissingPayload);
    }
    if let Some(uid) = tx.user_id.filter(|&id| id > 0) {
        if let Some(obj) = payload.as_object_mut() {
            obj.entry("user_id".to_string()).or_insert_with(|| json!(uid));
        }
    }
    let new_transaction_id = laravel::str::random(8);
    let p_str = |key: &str| -> String {
        payload
            .get(key)
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string()
    };
    let inv_first = p_str("first_name");
    let inv_last = p_str("last_name");
    let inv_username = p_str("username");
    let inv_email = p_str("email");
    let inv_phone = p_str("phone");
    let inv_package_title = p_str("package_title");
    let inv_payment_method = p_str("payment_method");
    let inv_currency = p_str("currency");
    let inv_website_title = p_str("website_title");
    let inv_start = payload.get("start_date").and_then(|v| v.as_str()).map(|s| s.to_string());
    let inv_expire = payload.get("expire_date").and_then(|v| v.as_str()).map(|s| s.to_string());
    let inv_amount = payload.get("price").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let inv_package_price = payload.get("package_price").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let inv_language_id = payload.get("language_id").and_then(|v| v.as_i64()).unwrap_or(0);
    let inv_currency_position = p_str("settings_json")
        .parse::<Value>()
        .ok()
        .and_then(|v| {
            v.get("base_currency_text_position")
                .and_then(|p| p.as_str())
                .map(|p| p.to_string())
        })
        .unwrap_or_else(|| "right".to_string());

    let Some(args) = checkout::store_args_from_payload(&payload, &new_transaction_id, details_json)
    else {
        return Ok(GrantOutcome::MissingPayload);
    };
    let is_extend = args.user_id.is_some();
    let user_id = checkout::store(args).await?;

    let tx_id = tx.id;
    db::query!(
        "UPDATE transactions SET status = 'success', payload = NULL, updated_at = NOW() WHERE id = {tx_id}"
    )
    .update()
    .await?;

    let template_type = if is_extend {
        "membership_extend".to_string()
    } else {
        "registration_with_premium_package".to_string()
    };

    Ok(GrantOutcome::Granted {
        user_id,
        invoice: InvoicePayload {
            language_id: inv_language_id,
            template_type,
            first_name: inv_first,
            last_name: inv_last,
            username: inv_username,
            email: inv_email,
            phone: inv_phone,
            package_title: inv_package_title,
            package_price: inv_package_price,
            amount: inv_amount,
            payment_method: inv_payment_method,
            start_date: inv_start,
            expire_date: inv_expire,
            currency: inv_currency,
            currency_position: inv_currency_position,
            website_title: inv_website_title,
            order_id: new_transaction_id,
        },
    })
}

pub(crate) async fn dispatch_invoice_email(inv: &InvoicePayload) {
    let invoice = mail::InvoiceMail {
        language_id: inv.language_id,
        template_type: &inv.template_type,
        first_name: &inv.first_name,
        last_name: &inv.last_name,
        username: &inv.username,
        email: &inv.email,
        phone: &inv.phone,
        package_title: &inv.package_title,
        package_price: inv.package_price,
        amount: inv.amount,
        payment_method: &inv.payment_method,
        start_date: inv.start_date.as_deref(),
        expire_date: inv.expire_date.as_deref(),
        currency: &inv.currency,
        currency_position: &inv.currency_position,
        website_title: &inv.website_title,
        order_id: &inv.order_id,
    };
    if let Err(e) = mail::send_invoice_email(&invoice).await {
        tracing::warn!("invoice email failed: {}", e);
    }
}

pub(crate) async fn grant_purchase(
    session: &Session,
    site: &Site,
    tx: &TxRow,
    details_json: String,
) -> laravel::Result<Response> {
    let pricing = format!("{}/pricing", site.base_url());
    let invoice = match grant_purchase_core(tx, details_json).await? {
        GrantOutcome::Granted { invoice, .. } => invoice,
        GrantOutcome::MissingPayload => {
            session.flash(
                "error",
                "پرداخت تأیید شد اما اطلاعات خرید در سشن موجود نبود. با پشتیبانی تماس بگیرید.".to_string(),
            );
            return Ok(Redirect::to(pricing).into_response());
        }
    };
    dispatch_invoice_email(&invoice).await;
    let lang = checkout::current_lang(session).await?;
    session.flash("success", checkout::trans(&lang, "successful payment"));
    for key in [
        "request",
        "amount",
        "paymentFor",
        "coupon",
        "coupon_amount",
        "checkout_return",
        "payment_txn_id",
        "payment_gateway",
        "c2c_tx_id",
        "data",
    ] {
        session.forget(key);
    }
    Ok(Redirect::to(format!("{}/success", site.base_url())).into_response())
}

/// Strict amount verification: requires `Some(returned)` matching `expected.round() as i64`.
pub(crate) fn amount_ok_strict(returned: Option<i64>, expected: f64) -> bool {
    matches!(returned, Some(a) if a == expected.round() as i64)
}

pub(crate) fn amount_ok_f64(returned: Option<f64>, expected: f64) -> bool {
    matches!(returned, Some(a) if (a - expected).abs() <= 0.011 && expected > 0.0)
}

// ---------------------------------------------------------------------------
// Checkout entry point (called from membership_checkout & Part 5 package-extend)
// ---------------------------------------------------------------------------

pub(crate) async fn initiate_package_payment(
    session: &Session,
    site: &Site,
    request: &Request,
    payment_method: &str,
    price: f64,
    currency: &str,
    user_id: Option<i64>,
    payload: &Value,
) -> laravel::Result<Option<Response>> {
    let Some(keyword) = method_keyword(payment_method) else {
        return Ok(None);
    };
    let is_plugin = matches!(keyword, "balepay" | "card_to_card" | "nowpayments");
    let gw = match gateway_by_keyword(keyword).await? {
        Some(row) if row.status == 1 => row,
        Some(_) => return Ok(Some(gateway_error("درگاه پرداخت انتخاب شده فعال نیست."))),
        None if is_plugin => GatewayRow {
            id: plugin_synthetic_id(keyword),
            status: 1,
            information: None,
        },
        None => return Ok(Some(gateway_error("درگاه پرداخت انتخاب شده فعال نیست."))),
    };
    let info = info_value(&gw);
    let mut enriched_payload = payload.clone();
    if let Some(uid) = user_id.filter(|&id| id > 0) {
        if let Some(obj) = enriched_payload.as_object_mut() {
            obj.entry("user_id".to_string()).or_insert_with(|| json!(uid));
        }
    }
    let payload_json = serde_json::to_string(&enriched_payload).unwrap_or_else(|_| "{}".to_string());
    let ip = request_ip(request);

    let outcome = match keyword {
        "zarinpal" => initiate_zarinpal(site, &gw, &info, user_id, &ip, price, currency, &enriched_payload, &payload_json).await?,
        "zibal" => initiate_zibal(site, &gw, &info, user_id, &ip, price, currency, &enriched_payload, &payload_json).await?,
        "idpay" => initiate_idpay(site, &gw, &info, user_id, &ip, price, currency, &enriched_payload, &payload_json).await?,
        "nextpay" => initiate_nextpay(site, &gw, &info, user_id, &ip, price, currency, &enriched_payload, &payload_json).await?,
        "payir" => initiate_payir(site, &gw, &info, user_id, &ip, price, currency, &enriched_payload, &payload_json).await?,
        "mellat" => initiate_mellat(site, &gw, &info, user_id, &ip, price, currency, &enriched_payload, &payload_json).await?,
        "balepay" => gateway_plugins::initiate_balepay(site, &gw, &info, user_id, &ip, price, currency, &enriched_payload, &payload_json).await?,
        "card_to_card" => gateway_plugins::initiate_card_to_card(site, &gw, user_id, &ip, price, currency, &payload_json).await?,
        "nowpayments" => gateway_plugins::initiate_nowpayments(site, &gw, &info, user_id, &ip, price, currency, &enriched_payload, &payload_json).await?,
        "stripe" => initiate_stripe(site, request, &gw, &info, user_id, &ip, price, currency, &enriched_payload, &payload_json).await?,
        "paypal" => initiate_paypal(site, &gw, &info, user_id, &ip, price, currency, &enriched_payload, &payload_json).await?,
        "iyzico" => initiate_iyzico(site, &gw, &info, user_id, &ip, price, currency, &enriched_payload, &payload_json).await?,
        _ => InitOutcome::fail("درگاه پرداخت انتخاب شده فعال نیست."),
    };

    if let Some((tx_db_id, details_json)) = outcome.immediate_grant {
        let row = db::query!(
            "SELECT id, user_id, gateway_id, CAST(amount AS DOUBLE) AS amount, CAST(currency AS CHAR) AS currency, CAST(transaction_id AS CHAR) AS transaction_id, CAST(order_id AS CHAR) AS order_id, sale_order_id, sale_reference_id, CAST(status AS CHAR) AS status, CAST(payload AS CHAR) AS payload FROM transactions WHERE id = {tx_db_id} LIMIT 1"
        )
        .select_one_as::<TxRow>()
        .await?;
        if let Some(tx) = row {
            let _resp = grant_purchase(session, site, &tx, details_json).await?;
            return Ok(Some(
                Json(json!({"redirect": format!("{}/success", site.base_url())})).into_response(),
            ));
        }
    }

    match (outcome.redirect, outcome.error, outcome.txn_id) {
        (Some(url), _, txn_id) => {
            if let Some(txn_id) = txn_id {
                session_txn(session, &txn_id, keyword);
            }
            if keyword == "card_to_card" {
                if let Some(db_id) = outcome.tx_db_id {
                    session.put("c2c_tx_id", db_id);
                }
            }
            let return_to = if user_id.is_some() {
                format!(
                    "/user/package-extend/{}",
                    enriched_payload
                        .get("package_id")
                        .map(|v| v.to_string())
                        .unwrap_or_default()
                )
            } else {
                String::new()
            };
            session.put(
                "checkout_return",
                json!({
                    "package_type": enriched_payload.get("package_type").and_then(|v| v.as_str()).unwrap_or("regular"),
                    "package_id": enriched_payload.get("package_id").map(|v| v.to_string()).unwrap_or_else(|| "10".to_string()),
                    "return_to": return_to,
                }),
            );
            Ok(Some(
                Json(json!({"redirect": url})).into_response(),
            ))
        }
        (_, Some(message), _) => Ok(Some(gateway_error(&message))),
        _ => Ok(Some(gateway_error("خطا در اتصال به درگاه پرداخت."))),
    }
}

pub async fn checkout_online(
    session: &Session,
    site: &Site,
    request: &Request,
    payment_method: &str,
    price: f64,
    currency: &str,
    payload: &Value,
) -> laravel::Result<Option<Response>> {
    let user_id: Option<i64> = session.get::<i64>("user_id");
    initiate_package_payment(
        session,
        site,
        request,
        payment_method,
        price,
        currency,
        user_id,
        payload,
    )
    .await
}

fn gateway_error(message: &str) -> Response {
    Json(json!({"errors": {"payment_method": [message]}}))
        .into_response()
        .with_status(StatusCode::UNPROCESSABLE_ENTITY)
}

fn session_txn(session: &Session, txn_id: &str, keyword: &str) {
    session.put("payment_txn_id", txn_id.to_string());
    session.put("payment_gateway", keyword.to_string());
}

pub(crate) fn check_currency(currency: &str) -> Result<String, String> {
    let cur = currency.trim().to_ascii_uppercase();
    if cur == "IRR" || cur == "IRT" {
        Ok(cur)
    } else {
        Err("ارز پایه سایت با درگاه ایرانی سازگار نیست.".to_string())
    }
}

// ---------------------------------------------------------------------------
// ZarinPal (v4)
// ---------------------------------------------------------------------------

fn zarinpal_error_message(code: i64) -> String {
    let msg = match code {
        -9 => "خطای اعتبارسنجی",
        -10 => "مرچنت کد یافت نشد یا آی‌پی صحیح نیست",
        -11 => "مرچنت غیرفعال است",
        -12 => "تلاش بیش از حد در یک بازه زمانی کوتاه",
        -15 => "ترمینال به حالت تعلیق در آمده",
        -16 => "سطح تایید پذیرنده کافی نیست",
        -30 => "اجازه تسویه اشتراکی شناور ندارید",
        -31 => "حساب بانکی تسویه اضافه کنید",
        -32 => "مبلغ تسهیم نامعتبر",
        -33 => "درصدهای تسهیم اشتراکی اشتباه است",
        -34 => "مجموع تسهیمات بیش از کل است",
        -35 => "تعداد دریافت‌کنندگان بیش از حد",
        -40 => "پارامترهای اضافی نامعتبر",
        -41 => "مرچنت تایید نشده",
        -42 => "تراکنش در انتظار تایید",
        -50 => "مبلغ پرداخت شده با مقدار در وریفای متفاوت است",
        -51 => "پرداخت ناموفق",
        -52 => "خطای غیرمنتظره",
        -53 => "اتوریتی برای این مرچنت کد نیست",
        -54 => "اتوریتی نامعتبر",
        _ => "",
    };
    msg.to_string()
}

fn zarinpal_bases(info: &Value) -> (String, String) {
    let sb = sandbox_on(info);
    let api = api_base(
        "ZARINPAL_API_BASE",
        if sb {
            "https://sandbox.zarinpal.com"
        } else {
            "https://api.zarinpal.com"
        },
    );
    let start = api_base(
        "ZARINPAL_STARTPAY_BASE",
        if sb {
            "https://sandbox.zarinpal.com"
        } else {
            "https://www.zarinpal.com"
        },
    );
    (api, start)
}

#[allow(clippy::too_many_arguments)]
async fn initiate_zarinpal(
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
    let cur = match check_currency(currency) {
        Ok(c) => c,
        Err(e) => return Ok(InitOutcome::fail(e)),
    };
    let amount_rial = ((if cur == "IRT" { price * 10.0 } else { price }).round()) as i64;
    if amount_rial < 1000 {
        return Ok(InitOutcome::fail("مبلغ کمتر از حداقل مجاز درگاه است."));
    }
    let merchant = info_str(info, "merchant_id");
    let description = {
        let d = info_str(info, "description");
        if d.is_empty() { "پرداخت اشتراک".to_string() } else { d }
    };
    let callback = callback_url(site, info, "/zarinpal/success");
    let (api, start) = zarinpal_bases(info);
    let url = format!("{}/pg/v4/payment/request.json", api);
    let body = json!({
        "merchant_id": merchant,
        "amount": amount_rial,
        "callback_url": callback,
        "description": description,
        "metadata": {
            "mobile": field_text(payload, "phone"),
            "email": field_text(payload, "email"),
        }
    });
    let response = match client::post(&url).accept_json().timeout(30.seconds()).json(&body).await {
        Ok(r) => r,
        Err(_) => return Ok(InitOutcome::fail("خطا در اتصال به درگاه پرداخت.")),
    };
    let result = response.json::<Value>().unwrap_or(Value::Null);
    let data = result.get("data").cloned().unwrap_or(Value::Null);
    let code = field_i64(&data, "code");
    if code == Some(100) {
        let Some(authority) = field_str(&data, "authority") else {
            return Ok(InitOutcome::fail("خطا در اتصال به درگاه پرداخت."));
        };
        let oid = order_id("ZARINPAL");
        insert_transaction(NewTransaction {
            gateway_id: gw.id,
            user_id,
            amount: amount_rial as f64,
            currency: "IRR",
            transaction_id: &authority,
            order_id: &oid,
            ip,
            payment_url: None,
            payload_json,
        })
        .await?;
        return Ok(InitOutcome::go(
            format!("{}/pg/StartPay/{}", start, authority),
            authority,
        ));
    }
    let msg = code
        .map(zarinpal_error_message)
        .filter(|m| !m.is_empty())
        .or_else(|| result.get("errors").and_then(|e| field_str(e, "message")))
        .unwrap_or_else(|| "خطا در اتصال به درگاه پرداخت.".to_string());
    Ok(InitOutcome::fail(msg))
}

// ---------------------------------------------------------------------------
// Zibal
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
async fn initiate_zibal(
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
    let cur = match check_currency(currency) {
        Ok(c) => c,
        Err(e) => return Ok(InitOutcome::fail(e)),
    };
    let amount_rial = ((if cur == "IRT" { price * 10.0 } else { price }).round()) as i64;
    if amount_rial < 1000 {
        return Ok(InitOutcome::fail("حداقل مبلغ قابل پرداخت ۱،۰۰۰ ریال است."));
    }
    let sb = sandbox_on(info);
    let merchant = if sb { "zibal".to_string() } else { info_str(info, "merchant_id") };
    let description = {
        let d = info_str(info, "description");
        if d.is_empty() { "پرداخت اشتراک".to_string() } else { d }
    };
    let callback = callback_url(site, info, "/zibal/success");
    let base = api_base("ZIBAL_API_BASE", "https://gateway.zibal.ir");
    let oid = order_id("ZIBAL");
    let body = json!({
        "merchant": merchant,
        "amount": amount_rial,
        "callbackUrl": callback,
        "description": description,
        "mobile": field_text(payload, "phone"),
        "orderId": oid,
    });
    let response = match client::post(format!("{}/v1/request", base))
        .accept_json()
        .timeout(30.seconds())
        .json(&body)
        .await
    {
        Ok(r) => r,
        Err(_) => return Ok(InitOutcome::fail("خطا در اتصال به درگاه پرداخت.")),
    };
    let result = response.json::<Value>().unwrap_or(Value::Null);
    if field_i64(&result, "result") == Some(100) {
        let Some(track_id) = field_str(&result, "trackId") else {
            return Ok(InitOutcome::fail("خطا در اتصال به درگاه پرداخت."));
        };
        insert_transaction(NewTransaction {
            gateway_id: gw.id,
            user_id,
            amount: amount_rial as f64,
            currency: "IRR",
            transaction_id: &track_id,
            order_id: &oid,
            ip,
            payment_url: None,
            payload_json,
        })
        .await?;
        return Ok(InitOutcome::go(
            format!("{}/start/{}", base, track_id),
            track_id,
        ));
    }
    let msg = field_str(&result, "message").unwrap_or_else(|| "خطا در اتصال به درگاه پرداخت.".to_string());
    Ok(InitOutcome::fail(msg))
}

// ---------------------------------------------------------------------------
// IDPay (v1.1)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
async fn initiate_idpay(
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
    let cur = match check_currency(currency) {
        Ok(c) => c,
        Err(e) => return Ok(InitOutcome::fail(e)),
    };
    let amount = ((if cur == "IRT" { price * 10.0 } else { price }).round()) as i64;
    if amount < 10000 {
        return Ok(InitOutcome::fail("حداقل مبلغ قابل پرداخت ۱۰،۰۰۰ ریال است."));
    }
    let api_key = info_str(info, "api_key");
    if api_key.is_empty() {
        return Ok(InitOutcome::fail("درگاه IDPay تنظیم نشده است."));
    }
    let sb = sandbox_on(info);
    let callback = callback_url(site, info, "/idpay/success");
    let oid = order_id("IDPAY");
    let name = {
        let full = format!(
            "{} {}",
            field_text(payload, "first_name"),
            field_text(payload, "last_name")
        )
        .trim()
        .to_string();
        if full.is_empty() { "کاربر".to_string() } else { full }
    };
    let body = json!({
        "order_id": oid,
        "amount": amount,
        "name": name,
        "phone": field_text(payload, "phone"),
        "mail": field_text(payload, "email"),
        "desc": "پرداخت از طریق IDPay",
        "callback": callback,
    });
    let base = api_base("IDPAY_API_BASE", "https://api.idpay.ir");
    let response = match client::post(format!("{}/v1.1/payment", base))
        .accept_json()
        .header("X-API-KEY", api_key.as_str())
        .header("X-SANDBOX", if sb { "1" } else { "0" })
        .timeout(30.seconds())
        .json(&body)
        .await
    {
        Ok(r) => r,
        Err(_) => return Ok(InitOutcome::fail("خطا در پرداخت. لطفاً مجدداً تلاش کنید.")),
    };
    let result = response.json::<Value>().unwrap_or(Value::Null);
    if response.successful() {
        if let (Some(id), Some(link)) = (field_str(&result, "id"), field_str(&result, "link")) {
            insert_transaction(NewTransaction {
                gateway_id: gw.id,
                user_id,
                amount: amount as f64,
                currency: "IRR",
                transaction_id: &id,
                order_id: &oid,
                ip,
                payment_url: Some(&link),
                payload_json,
            })
            .await?;
            return Ok(InitOutcome::go(link, id));
        }
    }
    let msg = field_str(&result, "error_message")
        .or_else(|| field_str(&result, "error_code"))
        .unwrap_or_else(|| "خطا در ارتباط با درگاه".to_string());
    Ok(InitOutcome::fail(msg))
}

// ---------------------------------------------------------------------------
// NextPay
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
async fn initiate_nextpay(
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
    let cur = match check_currency(currency) {
        Ok(c) => c,
        Err(e) => return Ok(InitOutcome::fail(e)),
    };
    let amount = price.round() as i64;
    let min = if cur == "IRT" { 100 } else { 1000 };
    if amount < min {
        return Ok(InitOutcome::fail("مبلغ کمتر از حداقل مجاز درگاه است."));
    }
    let api_key = info_str(info, "api_key");
    if api_key.is_empty() {
        return Ok(InitOutcome::fail("درگاه NextPay تنظیم نشده است."));
    }
    let callback = callback_url(site, info, "/nextpay/success");
    let oid = order_id("NEXTPAY");
    let payer_name = {
        let full = format!(
            "{} {}",
            field_text(payload, "first_name"),
            field_text(payload, "last_name")
        )
        .trim()
        .to_string();
        if full.is_empty() { "کاربر".to_string() } else { full }
    };
    let body = json!({
        "api_key": api_key,
        "amount": amount,
        "order_id": oid,
        "callback_url": callback,
        "payer_name": payer_name,
        "payer_mobile": field_text(payload, "phone"),
        "payer_email": field_text(payload, "email"),
        "description": "پرداخت از طریق NextPay",
        "currency": cur,
    });
    let base = api_base("NEXTPAY_API_BASE", "https://nextpay.org");
    let response = match client::post(format!("{}/nx/gateway/token", base))
        .accept_json()
        .timeout(30.seconds())
        .form(&body)
        .await
    {
        Ok(r) => r,
        Err(_) => return Ok(InitOutcome::fail("خطا در پرداخت. لطفاً مجدداً تلاش کنید.")),
    };
    let result = response.json::<Value>().unwrap_or(Value::Null);
    if response.successful() && field_i64(&result, "code") == Some(-1) {
        if let Some(trans_id) = field_str(&result, "trans_id") {
            let link = format!("{}/nx/gateway/payment/{}", base, trans_id);
            insert_transaction(NewTransaction {
                gateway_id: gw.id,
                user_id,
                amount: amount as f64,
                currency: &cur,
                transaction_id: &trans_id,
                order_id: &oid,
                ip,
                payment_url: Some(&link),
                payload_json,
            })
            .await?;
            return Ok(InitOutcome::go(link, trans_id));
        }
    }
    let msg = field_str(&result, "message")
        .or_else(|| field_str(&result, "code"))
        .unwrap_or_else(|| "خطا در ارتباط با درگاه".to_string());
    Ok(InitOutcome::fail(msg))
}

// ---------------------------------------------------------------------------
// Pay.ir (v2)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
async fn initiate_payir(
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
    let cur = match check_currency(currency) {
        Ok(c) => c,
        Err(e) => return Ok(InitOutcome::fail(e)),
    };
    let amount = ((if cur == "IRT" { price * 10.0 } else { price }).round()) as i64;
    if amount < 10000 {
        return Ok(InitOutcome::fail("حداقل مبلغ قابل پرداخت ۱۰،۰۰۰ ریال است."));
    }
    let api_key = info_str(info, "api_key");
    if api_key.is_empty() {
        return Ok(InitOutcome::fail("درگاه Pay.ir تنظیم نشده است."));
    }
    let sb = sandbox_on(info);
    let callback = callback_url(site, info, "/payir/success");
    let oid = order_id("PAYIR");
    let body = json!({
        "api": api_key,
        "amount": amount,
        "redirect": callback,
        "mobile": field_text(payload, "phone"),
        "factorNumber": oid,
        "description": "پرداخت از طریق Pay.ir",
    });
    let base = api_base("PAYIR_API_BASE", "https://pay.ir");
    let send_path = if sb { "/pg/sandbox/send" } else { "/pg/send" };
    let response = match client::post(format!("{}{}", base, send_path))
        .accept_json()
        .timeout(30.seconds())
        .json(&body)
        .await
    {
        Ok(r) => r,
        Err(_) => return Ok(InitOutcome::fail("خطا در پرداخت. لطفاً بعداً تلاش کنید.")),
    };
    let result = response.json::<Value>().unwrap_or(Value::Null);
    if response.successful() && field_i64(&result, "status") == Some(1) {
        if let Some(token) = field_str(&result, "token").filter(|t| !t.is_empty()) {
            let link = if sb {
                format!("{}/pg/sandbox/{}", base, token)
            } else {
                format!("{}/pg/{}", base, token)
            };
            insert_transaction(NewTransaction {
                gateway_id: gw.id,
                user_id,
                amount: amount as f64,
                currency: "IRR",
                transaction_id: &token,
                order_id: &oid,
                ip,
                payment_url: Some(&link),
                payload_json,
            })
            .await?;
            return Ok(InitOutcome::go(link, token));
        }
    }
    if response.successful() {
        if let Some(err) = field_str(&result, "errorMessage").or_else(|| field_str(&result, "errorCode")) {
            // PHP logs the provider error and shows the generic message.
            let _ = err;
        }
    }
    Ok(InitOutcome::fail("خطا در اتصال به درگاه پرداخت."))
}

// ---------------------------------------------------------------------------
// Bank Mellat (Saman / Behpardakht SOAP)
// ---------------------------------------------------------------------------

#[derive(Debug, db::FromRow)]
struct LocalTimeRow {
    local_date: String,
    local_time: String,
}

fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Text of the first element with the given local name (namespace prefix ignored).
fn xml_tag_value(body: &str, local: &str) -> Option<String> {
    let mut i = 0;
    while let Some(rel) = body[i..].find('<') {
        let start = i + rel;
        let gt_rel = body[start..].find('>')?;
        let gt = start + gt_rel;
        let tag = &body[start + 1..gt];
        if !tag.starts_with('/') && !tag.starts_with('?') && !tag.starts_with('!') {
            let name = tag
                .split(|c: char| c.is_whitespace() || c == '/')
                .next()
                .unwrap_or("");
            let local_name = name.rsplit(':').next().unwrap_or(name);
            if local_name == local {
                let content_start = gt + 1;
                if let Some(end_rel) = body[content_start..].find("</") {
                    let end = content_start + end_rel;
                    return Some(body[content_start..end].trim().to_string());
                }
            }
        }
        i = gt + 1;
    }
    None
}

fn mellat_error_message(code: i64) -> String {
    let msg = match code {
        11 => "ترمینال نامعتبر",
        12 => "نام کاربری یا رمز عبور نامعتبر",
        13 => "شماره سفارش نامعتبر",
        14 => "مبلغ نامعتبر",
        15 => "تاریخ یا زمان نامعتبر",
        16 => "تراکنش یافت نشد",
        17 => "قبلاً تایید شده",
        18 => "منقضی شده",
        19 => "بازگرداندن مجاز نیست",
        20 => "موجودی کافی نیست",
        99 => "خطای عمومی",
        _ => "",
    };
    msg.to_string()
}

fn mellat_bases() -> (String, String) {
    let api = api_base("MELLAT_API_BASE", "https://bpm.shaparak.ir");
    let start = api_base("MELLAT_STARTPAY_BASE", "https://bpm.shaparak.ir");
    (api, start)
}

async fn mellat_soap(api: &str, action: &str, body: &str) -> Result<String, ()> {
    let url = format!("{}/pgwchannel/services/pgw", api);
    let response = client::post(&url)
        .header("SOAPAction", format!("\"{}\"", action))
        .timeout(30.seconds())
        .body(body.as_bytes().to_vec(), "text/xml; charset=utf-8")
        .await
        .map_err(|_| ())?;
    let text = response.text().to_string();
    if text.trim().is_empty() {
        return Err(());
    }
    Ok(text)
}

#[allow(clippy::too_many_arguments)]
async fn initiate_mellat(
    site: &Site,
    gw: &GatewayRow,
    info: &Value,
    user_id: Option<i64>,
    ip: &str,
    price: f64,
    currency: &str,
    _payload: &Value,
    payload_json: &str,
) -> laravel::Result<InitOutcome> {
    let cur = match check_currency(currency) {
        Ok(c) => c,
        Err(e) => return Ok(InitOutcome::fail(e)),
    };
    let amount = ((if cur == "IRT" { price * 10.0 } else { price }).round()) as i64;
    if amount < 10000 {
        return Ok(InitOutcome::fail("مبلغ کمتر از حداقل مجاز درگاه است."));
    }
    let terminal_id = info_str(info, "terminal_id");
    let username = info_str(info, "username");
    let password = info_str(info, "password");
    let callback = callback_url(site, info, "/mellat/success");
    let order_id_num = random_digits(10);
    let lt = db::query!(
        "SELECT DATE_FORMAT(NOW(), '%Y%m%d') AS local_date, DATE_FORMAT(NOW(), '%H%i%s') AS local_time"
    )
    .select_one_as::<LocalTimeRow>()
    .await?
    .unwrap_or(LocalTimeRow {
        local_date: "20260101".to_string(),
        local_time: "000000".to_string(),
    });
    let inner = format!(
        "<inter:bpPayRequest><terminalId>{}</terminalId><userName>{}</userName><userPassword>{}</userPassword><orderId>{}</orderId><amount>{}</amount><localDate>{}</localDate><localTime>{}</localTime><additionalData></additionalData><callBackUrl>{}</callBackUrl></inter:bpPayRequest>",
        xml_escape(&terminal_id),
        xml_escape(&username),
        xml_escape(&password),
        xml_escape(&order_id_num),
        amount,
        xml_escape(&lt.local_date),
        xml_escape(&lt.local_time),
        xml_escape(&callback),
    );
    let envelope = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><soapenv:Envelope xmlns:soapenv=\"http://schemas.xmlsoap.org/soap/envelope/\" xmlns:inter=\"http://interfaces.core.sw.bps.com/\"><soapenv:Header/><soapenv:Body>{}</soapenv:Body></soapenv:Envelope>",
        inner
    );
    let (api, start) = mellat_bases();
    let text = match mellat_soap(&api, "bpPayRequest", &envelope).await {
        Ok(t) => t,
        Err(_) => return Ok(InitOutcome::fail("خطا در اتصال به درگاه پرداخت.")),
    };
    let Some(result_text) = xml_tag_value(&text, "bpPayRequestResult") else {
        return Ok(InitOutcome::fail("خطا در اتصال به درگاه پرداخت."));
    };
    // The bank answers "code,refId" (older WSDL returned a single value).
    let trimmed = result_text.trim();
    let (code, ref_id) = if let Some((c, r)) = trimmed.split_once(',') {
        (c.trim().to_string(), r.trim().to_string())
    } else if let Ok(n) = trimmed.parse::<i64>() {
        if n > 0 {
            ("0".to_string(), trimmed.to_string())
        } else {
            (trimmed.to_string(), String::new())
        }
    } else if !trimmed.is_empty() {
        ("0".to_string(), trimmed.to_string())
    } else {
        ("-1".to_string(), String::new())
    };
    if code == "0" && !ref_id.is_empty() {
        insert_transaction(NewTransaction {
            gateway_id: gw.id,
            user_id,
            amount: amount as f64,
            currency: "IRR",
            transaction_id: &ref_id,
            order_id: &order_id_num,
            ip,
            payment_url: None,
            payload_json,
        })
        .await?;
        return Ok(InitOutcome::go(
            format!("{}/pgwchannel/startpay.mellat?refId={}", start, ref_id),
            ref_id,
        ));
    }
    let n: i64 = code.parse().unwrap_or(0);
    let mapped = mellat_error_message(n);
    let msg = if mapped.is_empty() {
        format!("خطا در درگاه پرداخت: کد {}", code)
    } else {
        mapped
    };
    Ok(InitOutcome::fail(msg))
}

// ---------------------------------------------------------------------------
// Callback input (query + form body; all fields optional strings)
// ---------------------------------------------------------------------------

#[laravel::input]
struct CallbackBody {
    authority: Option<String>,
    #[serde(rename = "Authority")]
    authority_cap: Option<String>,
    status: Option<String>,
    #[serde(rename = "Status")]
    status_cap: Option<String>,
    #[serde(rename = "trackId", alias = "trackid")]
    track_id: Option<String>,
    #[serde(rename = "trans_id")]
    trans_id: Option<String>,
    id: Option<String>,
    token: Option<String>,
    session_id: Option<String>,
    #[serde(rename = "PayerID", alias = "payer_id")]
    payer_id: Option<String>,
    #[serde(rename = "RefId", alias = "refId", alias = "refid")]
    ref_id: Option<String>,
    #[serde(rename = "ResCode", alias = "resCode", alias = "rescode")]
    res_code: Option<String>,
    #[serde(rename = "SaleOrderId", alias = "saleOrderId", alias = "saleorderid")]
    sale_order_id: Option<String>,
    #[serde(rename = "SaleReferenceId", alias = "saleReferenceId", alias = "salereferenceid")]
    sale_reference_id: Option<String>,
}

#[laravel::query]
#[derive(Default)]
struct CallbackQuery {
    authority: Option<String>,
    #[serde(rename = "Authority")]
    authority_cap: Option<String>,
    status: Option<String>,
    #[serde(rename = "Status")]
    status_cap: Option<String>,
    #[serde(rename = "trackId", alias = "trackid")]
    track_id: Option<String>,
    #[serde(rename = "trans_id")]
    trans_id: Option<String>,
    id: Option<String>,
    token: Option<String>,
    session_id: Option<String>,
    #[serde(rename = "PayerID", alias = "payer_id")]
    payer_id: Option<String>,
    #[serde(rename = "RefId", alias = "refId", alias = "refid")]
    ref_id: Option<String>,
    #[serde(rename = "ResCode", alias = "resCode", alias = "rescode")]
    res_code: Option<String>,
    #[serde(rename = "SaleOrderId", alias = "saleOrderId", alias = "saleorderid")]
    sale_order_id: Option<String>,
    #[serde(rename = "SaleReferenceId", alias = "saleReferenceId", alias = "salereferenceid")]
    sale_reference_id: Option<String>,
}

#[derive(Default)]
struct Cb {
    authority: String,
    status: String,
    track_id: String,
    trans_id: String,
    id: String,
    token: String,
    session_id: String,
    #[allow(dead_code)]
    payer_id: String,
    ref_id: String,
    res_code: String,
    sale_order_id: String,
    sale_reference_id: String,
}

fn pick(parts: &[Option<String>]) -> String {
    parts
        .iter()
        .filter_map(|p| p.as_deref())
        .map(|s| s.trim())
        .find(|s| !s.is_empty())
        .unwrap_or("")
        .to_string()
}

async fn read_cb(request: &Request) -> laravel::Result<Cb> {
    let body = request.parse::<CallbackBody>().unwrap_or(CallbackBody {
        authority: None,
        authority_cap: None,
        status: None,
        status_cap: None,
        track_id: None,
        trans_id: None,
        id: None,
        token: None,
        session_id: None,
        payer_id: None,
        ref_id: None,
        res_code: None,
        sale_order_id: None,
        sale_reference_id: None,
    });
    let query = request.query::<CallbackQuery>().await.unwrap_or_default();
    Ok(Cb {
        authority: pick(&[body.authority_cap, body.authority, query.authority_cap.clone(), query.authority.clone()]),
        status: pick(&[body.status_cap, body.status, query.status_cap.clone(), query.status.clone()]),
        track_id: pick(&[body.track_id, query.track_id.clone()]),
        trans_id: pick(&[body.trans_id, query.trans_id.clone()]),
        id: pick(&[body.id, query.id.clone()]),
        token: pick(&[body.token, query.token.clone()]),
        session_id: pick(&[body.session_id, query.session_id.clone()]),
        payer_id: pick(&[body.payer_id, query.payer_id.clone()]),
        ref_id: pick(&[body.ref_id, query.ref_id.clone()]),
        res_code: pick(&[body.res_code, query.res_code.clone()]),
        sale_order_id: pick(&[body.sale_order_id, query.sale_order_id.clone()]),
        sale_reference_id: pick(&[body.sale_reference_id, query.sale_reference_id.clone()]),
    })
}

async fn require_locked(
    session: &Session,
    site: &Site,
    ident: &str,
    gw: &GatewayRow,
) -> laravel::Result<Result<TxRow, Response>> {
    if ident.is_empty() {
        return Ok(Err(failure_redirect(session, site, "تراکنش یافت نشد.")));
    }
    match lock_transaction(ident, gw.id).await? {
        TxLock::NotFound => Ok(Err(failure_redirect(session, site, "تراکنش یافت نشد."))),
        TxLock::Already => Ok(Err(already_processed_redirect(session, site))),
        TxLock::Ready(tx) => Ok(Ok(tx)),
    }
}

// ---------------------------------------------------------------------------
// Callbacks
// ---------------------------------------------------------------------------

pub async fn zarinpal_success(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let cb = read_cb(&request).await?;
    let site = &*site;
    let Some(gw) = gateway_by_keyword("zarinpal").await? else {
        return Ok(failure_redirect(&session, site, "تراکنش یافت نشد."));
    };
    let tx = match require_locked(&session, site, &cb.authority, &gw).await? {
        Ok(tx) => tx,
        Err(resp) => return Ok(resp),
    };
    if cb.status == "OK" && !cb.authority.is_empty() {
        let info = info_value(&gw);
        let merchant = info_str(&info, "merchant_id");
        let (api, _) = zarinpal_bases(&info);
        let body = json!({
            "merchant_id": merchant,
            "authority": cb.authority,
            "amount": tx.amount.round() as i64,
        });
        let response = match client::post(format!("{}/pg/v4/payment/verify.json", api))
            .accept_json()
            .timeout(30.seconds())
            .json(&body)
            .await
        {
            Ok(r) => r,
            Err(_) => {
                mark_pending(tx.id).await?;
                return Ok(failure_redirect(&session, site, "خطا در تایید پرداخت."));
            }
        };
        let result = response.json::<Value>().unwrap_or(Value::Null);
        let data = result.get("data").cloned().unwrap_or(Value::Null);
        let code = field_i64(&data, "code");
        if code == Some(100) || code == Some(101) {
            let ref_id = field_str(&data, "ref_id").unwrap_or_default();
            mark_success(tx.id, Some(ref_id.as_str())).await?;
            let details = json!({
                "authority": cb.authority,
                "ref_id": ref_id,
                "code": code,
            })
            .to_string();
            return grant_purchase(&session, site, &tx, details).await;
        }
        mark_failed(tx.id).await?;
        let error_code = code.unwrap_or(0);
        let mapped = zarinpal_error_message(error_code);
        let msg = if !mapped.is_empty() {
            mapped
        } else {
            result
                .get("errors")
                .and_then(|e| field_str(e, "message"))
                .unwrap_or_else(|| "خطا در تایید پرداخت".to_string())
        };
        return Ok(failure_redirect(&session, site, &msg));
    }
    mark_failed(tx.id).await?;
    let msg = if cb.status == "NOK" {
        "پرداخت توسط کاربر لغو شد یا ناموفق بود."
    } else {
        "پرداخت ناموفق بود."
    };
    Ok(failure_redirect(&session, site, msg))
}

pub async fn zibal_success(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let cb = read_cb(&request).await?;
    let site = &*site;
    let Some(gw) = gateway_by_keyword("zibal").await? else {
        return Ok(failure_redirect(&session, site, "تراکنش یافت نشد."));
    };
    let tx = match require_locked(&session, site, &cb.track_id, &gw).await? {
        Ok(tx) => tx,
        Err(resp) => return Ok(resp),
    };
    if cb.status != "1" {
        mark_failed(tx.id).await?;
        return Ok(failure_redirect(
            &session,
            site,
            "پرداخت توسط کاربر لغو شد یا ناموفق بود",
        ));
    }
    let info = info_value(&gw);
    let merchant = if sandbox_on(&info) {
        "zibal".to_string()
    } else {
        info_str(&info, "merchant_id")
    };
    let base = api_base("ZIBAL_API_BASE", "https://gateway.zibal.ir");
    let body = json!({ "merchant": merchant, "trackId": cb.track_id });
    let response = match client::post(format!("{}/v1/verify", base))
        .accept_json()
        .timeout(30.seconds())
        .json(&body)
        .await
    {
        Ok(r) => r,
        Err(_) => {
            mark_pending(tx.id).await?;
            return Ok(failure_redirect(&session, site, "خطا در تایید پرداخت."));
        }
    };
    let result = response.json::<Value>().unwrap_or(Value::Null);
    let code = field_i64(&result, "result");
    let returned_amount = field_i64(&result, "amount");
    let ok_amount = amount_ok_strict(returned_amount, tx.amount);
    if (code == Some(100) || code == Some(201)) && ok_amount {
        let ref_id = field_str(&result, "refNumber").unwrap_or_default();
        mark_success(tx.id, Some(ref_id.as_str())).await?;
        let details = json!({
            "trackId": cb.track_id,
            "ref_id": ref_id,
            "code": code,
        })
        .to_string();
        return grant_purchase(&session, site, &tx, details).await;
    }
    mark_failed(tx.id).await?;
    let msg = if !ok_amount {
        "مبلغ تایید شده با سفارش هم‌خوانی ندارد.".to_string()
    } else {
        field_str(&result, "message").unwrap_or_else(|| "خطا در تایید پرداخت".to_string())
    };
    Ok(failure_redirect(&session, site, &msg))
}

pub async fn idpay_success(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let cb = read_cb(&request).await?;
    let site = &*site;
    let Some(gw) = gateway_by_keyword("idpay").await? else {
        return Ok(failure_redirect(&session, site, "تراکنش یافت نشد."));
    };
    let tx = match require_locked(&session, site, &cb.id, &gw).await? {
        Ok(tx) => tx,
        Err(resp) => return Ok(resp),
    };
    if cb.status == "10" {
        let info = info_value(&gw);
        let api_key = info_str(&info, "api_key");
        let base = api_base("IDPAY_API_BASE", "https://api.idpay.ir");
        let body = json!({ "id": cb.id, "order_id": tx.order_id });
        let response = match client::post(format!("{}/v1.1/payment/verify", base))
            .accept_json()
            .header("X-API-KEY", api_key.as_str())
            .header("X-SANDBOX", if sandbox_on(&info) { "1" } else { "0" })
            .timeout(30.seconds())
            .json(&body)
            .await
        {
            Ok(r) => r,
            Err(_) => {
                mark_pending(tx.id).await?;
                return Ok(failure_redirect(
                    &session,
                    site,
                    "خطا در تایید پرداخت. لطفاً مجدداً تلاش کنید.",
                ));
            }
        };
        let result = response.json::<Value>().unwrap_or(Value::Null);
        let status_ok = field_i64(&result, "status") == Some(100);
        let returned_amount = field_i64(&result, "amount");
        let ok_amount = amount_ok_strict(returned_amount, tx.amount);
        if response.successful() && status_ok && ok_amount {
            let track_id = field_str(&result, "track_id").unwrap_or_default();
            mark_success(tx.id, Some(track_id.as_str())).await?;
            let details = json!({
                "transaction_id": tx.transaction_id.clone().unwrap_or_default(),
                "tracking_code": track_id,
                "gateway": "IDPay",
            })
            .to_string();
            return grant_purchase(&session, site, &tx, details).await;
        }
        mark_failed(tx.id).await?;
        let mismatch = returned_amount.is_some() && !ok_amount;
        let msg = if mismatch {
            "مبلغ تایید شده با سفارش هم‌خوانی ندارد.".to_string()
        } else {
            field_str(&result, "error_message").unwrap_or_else(|| "پرداخت تایید نشد.".to_string())
        };
        return Ok(failure_redirect(&session, site, &msg));
    }
    mark_failed(tx.id).await?;
    let msg = match cb.status.as_str() {
        "-1" => "ارسال اطلاعات ناموفق بود.".to_string(),
        "-2" => "خطای داخلی سیستم.".to_string(),
        "-3" => "اطلاعات ارسال شده نامعتبر است.".to_string(),
        "-4" => "مبلغ کمتر از حداقل مجاز است.".to_string(),
        "-5" => "مبلغ بیشتر از حداکثر مجاز است.".to_string(),
        "-6" => "تراکنش تکراری است.".to_string(),
        "-7" => "IP Address شما مسدود شده است.".to_string(),
        "-8" => "حداقل مبلغ برای این درگاه 10,000 ریال است.".to_string(),
        other => format!("پرداخت ناموفق بود. کد وضعیت: {}", other),
    };
    Ok(failure_redirect(&session, site, &msg))
}

pub async fn nextpay_success(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let cb = read_cb(&request).await?;
    let site = &*site;
    let Some(gw) = gateway_by_keyword("nextpay").await? else {
        return Ok(failure_redirect(&session, site, "تراکنش یافت نشد."));
    };
    let tx = match require_locked(&session, site, &cb.trans_id, &gw).await? {
        Ok(tx) => tx,
        Err(resp) => return Ok(resp),
    };
    if !cb.trans_id.is_empty() && cb.status.eq_ignore_ascii_case("OK") {
        let info = info_value(&gw);
        let api_key = info_str(&info, "api_key");
        let base = api_base("NEXTPAY_API_BASE", "https://nextpay.org");
        let currency = tx.currency.clone().unwrap_or_else(|| "IRT".to_string());
        let body = json!({
            "api_key": api_key,
            "trans_id": cb.trans_id,
            "order_id": tx.order_id,
            "amount": tx.amount.round() as i64,
            "currency": currency,
        });
        let response = match client::post(format!("{}/nx/gateway/verify", base))
            .accept_json()
            .timeout(30.seconds())
            .form(&body)
            .await
        {
            Ok(r) => r,
            Err(_) => {
                mark_pending(tx.id).await?;
                return Ok(failure_redirect(
                    &session,
                    site,
                    "خطا در تایید پرداخت. لطفاً مجدداً تلاش کنید.",
                ));
            }
        };
        let result = response.json::<Value>().unwrap_or(Value::Null);
        let code = field_i64(&result, "code");
        let returned_amount = field_i64(&result, "amount");
        let ok_amount = amount_ok_strict(returned_amount, tx.amount);
        if response.successful() && code == Some(0) && ok_amount {
            mark_success(tx.id, Some(cb.trans_id.as_str())).await?;
            let details = json!({
                "transaction_id": tx.transaction_id.clone().unwrap_or_default(),
                "tracking_code": cb.trans_id,
                "gateway": "NextPay",
            })
            .to_string();
            return grant_purchase(&session, site, &tx, details).await;
        }
        mark_failed(tx.id).await?;
        let msg = if !ok_amount {
            "مبلغ تایید شده با سفارش هم‌خوانی ندارد.".to_string()
        } else {
            field_str(&result, "message").unwrap_or_else(|| "پرداخت تایید نشد.".to_string())
        };
        return Ok(failure_redirect(&session, site, &msg));
    }
    mark_failed(tx.id).await?;
    let msg = match cb.status.as_str() {
        "1" => "مبلغ کمتر از حداقل مجاز است.".to_string(),
        "2" => "مبلغ بیشتر از حداکثر مجاز است.".to_string(),
        "3" => "IP مسدود شده است.".to_string(),
        "4" => "تراکنش تکراری است.".to_string(),
        "5" => "اطلاعات ارسال شده نامعتبر است.".to_string(),
        "6" => "درگاه غیر فعال است.".to_string(),
        "7" => "پرداخت لغو شده توسط کاربر.".to_string(),
        "8" => "خطای داخلی سیستم.".to_string(),
        other => format!("پرداخت ناموفق بود. کد وضعیت: {}", other),
    };
    Ok(failure_redirect(&session, site, &msg))
}

pub async fn payir_success(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let cb = read_cb(&request).await?;
    let site = &*site;
    if cb.token.is_empty() {
        return Ok(failure_redirect(&session, site, "اطلاعات پرداخت ناقص است."));
    }
    let Some(gw) = gateway_by_keyword("payir").await? else {
        return Ok(failure_redirect(&session, site, "تراکنش یافت نشد."));
    };
    let tx = match require_locked(&session, site, &cb.token, &gw).await? {
        Ok(tx) => tx,
        Err(resp) => return Ok(resp),
    };
    if cb.status == "1" {
        let info = info_value(&gw);
        let api_key = info_str(&info, "api_key");
        let sb = sandbox_on(&info);
        let base = api_base("PAYIR_API_BASE", "https://pay.ir");
        let path = if sb { "/pg/sandbox/verify" } else { "/pg/verify" };
        let body = json!({ "api": api_key, "token": cb.token });
        let response = match client::post(format!("{}{}", base, path))
            .accept_json()
            .timeout(30.seconds())
            .json(&body)
            .await
        {
            Ok(r) => r,
            Err(_) => {
                mark_pending(tx.id).await?;
                return Ok(failure_redirect(
                    &session,
                    site,
                    "خطا در تایید پرداخت. لطفاً با پشتیبانی تماس بگیرید.",
                ));
            }
        };
        let result = response.json::<Value>().unwrap_or(Value::Null);
        if response.successful() && field_i64(&result, "status") == Some(1) {
            let verified_amount = field_i64(&result, "amount");
            if !amount_ok_strict(verified_amount, tx.amount) {
                mark_failed(tx.id).await?;
                return Ok(failure_redirect(
                    &session,
                    site,
                    "مبلغ تایید شده با سفارش هم‌خوانی ندارد.",
                ));
            }
            let tracking = field_str(&result, "transId").unwrap_or_else(|| cb.token.clone());
            mark_success(tx.id, Some(tracking.as_str())).await?;
            let details = json!({
                "transaction_id": tx.transaction_id.clone().unwrap_or_default(),
                "tracking_code": tracking,
                "gateway": "Pay.ir",
            })
            .to_string();
            return grant_purchase(&session, site, &tx, details).await;
        }
        mark_failed(tx.id).await?;
        return Ok(failure_redirect(&session, site, "پرداخت تایید نشد."));
    }
    mark_failed(tx.id).await?;
    let msg = match cb.status.as_str() {
        "0" => "پرداخت ناموفق بود.".to_string(),
        "-1" => "مبلغ کمتر از حداقل مجاز است.".to_string(),
        "-2" => "مبلغ بیشتر از حداکثر مجاز است.".to_string(),
        "-3" => "IP مسدود شده است.".to_string(),
        "-4" => "تراکنش تکراری است.".to_string(),
        "-5" => "اطلاعات ارسال شده نامعتبر است.".to_string(),
        "-6" => "درگاه غیر فعال است.".to_string(),
        "-7" => "پرداخت لغو شده توسط کاربر.".to_string(),
        "-8" => "خطای داخلی سیستم.".to_string(),
        other => format!("پرداخت ناموفق بود. کد وضعیت: {}", other),
    };
    Ok(failure_redirect(&session, site, &msg))
}

pub async fn mellat_success(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let cb = read_cb(&request).await?;
    let site = &*site;
    let Some(gw) = gateway_by_keyword("mellat").await? else {
        return Ok(failure_redirect(&session, site, "تراکنش یافت نشد."));
    };
    let tx = match require_locked(&session, site, &cb.ref_id, &gw).await? {
        Ok(tx) => tx,
        Err(resp) => return Ok(resp),
    };
    // Persist the bank's sale ids only AFTER row lock is acquired (`status = 'processing'`).
    let sale_order_id = cb
        .sale_order_id
        .parse::<i64>()
        .ok()
        .filter(|&v| v > 0)
        .or(tx.sale_order_id)
        .unwrap_or(0);
    let sale_reference_id = cb
        .sale_reference_id
        .parse::<i64>()
        .ok()
        .filter(|&v| v > 0)
        .or(tx.sale_reference_id)
        .unwrap_or(0);
    if !cb.sale_order_id.is_empty() || !cb.sale_reference_id.is_empty() {
        let tx_id = tx.id;
        db::query!(
            "UPDATE transactions SET sale_order_id = {sale_order_id}, sale_reference_id = {sale_reference_id}, updated_at = NOW() WHERE id = {tx_id}"
        )
        .update()
        .await?;
    }
    if cb.res_code == "0" && !cb.ref_id.is_empty() {
        let info = info_value(&gw);
        let terminal_id = info_str(&info, "terminal_id");
        let username = info_str(&info, "username");
        let password = info_str(&info, "password");
        let inner = format!(
            "<inter:bpVerifyRequest><terminalId>{}</terminalId><userName>{}</userName><userPassword>{}</userPassword><orderId>{}</orderId><saleOrderId>{}</saleOrderId><saleReferenceId>{}</saleReferenceId></inter:bpVerifyRequest>",
            xml_escape(&terminal_id),
            xml_escape(&username),
            xml_escape(&password),
            xml_escape(tx.order_id.as_deref().unwrap_or("")),
            sale_order_id,
            sale_reference_id,
        );
        let envelope = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><soapenv:Envelope xmlns:soapenv=\"http://schemas.xmlsoap.org/soap/envelope/\" xmlns:inter=\"http://interfaces.core.sw.bps.com/\"><soapenv:Header/><soapenv:Body>{}</soapenv:Body></soapenv:Envelope>",
            inner
        );
        let (api, _) = mellat_bases();
        let text = match mellat_soap(&api, "bpVerifyRequest", &envelope).await {
            Ok(t) => t,
            Err(_) => {
                mark_pending(tx.id).await?;
                return Ok(failure_redirect(&session, site, "خطا در تایید پرداخت."));
            }
        };
        let verify_value = xml_tag_value(&text, "bpVerifyRequestResult")
            .and_then(|v| v.split(',').next().map(|s| s.trim().to_string()))
            .unwrap_or_default();
        if verify_value == "0" {
            let settle_inner = format!(
                "<inter:bpSettleRequest><terminalId>{}</terminalId><userName>{}</userName><userPassword>{}</userPassword><orderId>{}</orderId><saleOrderId>{}</saleOrderId><saleReferenceId>{}</saleReferenceId></inter:bpSettleRequest>",
                xml_escape(&terminal_id),
                xml_escape(&username),
                xml_escape(&password),
                xml_escape(tx.order_id.as_deref().unwrap_or("")),
                sale_order_id,
                sale_reference_id,
            );
            let settle_envelope = format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?><soapenv:Envelope xmlns:soapenv=\"http://schemas.xmlsoap.org/soap/envelope/\" xmlns:inter=\"http://interfaces.core.sw.bps.com/\"><soapenv:Header/><soapenv:Body>{}</soapenv:Body></soapenv:Envelope>",
                settle_inner
            );
            let settle_text = match mellat_soap(&api, "bpSettleRequest", &settle_envelope).await {
                Ok(t) => t,
                Err(_) => {
                    mark_pending(tx.id).await?;
                    return Ok(failure_redirect(&session, site, "خطا در تسویه پرداخت."));
                }
            };
            let settle_value = xml_tag_value(&settle_text, "bpSettleRequestResult")
                .and_then(|v| v.split(',').next().map(|s| s.trim().to_string()))
                .unwrap_or_default();
            if settle_value == "0" || settle_value == "45" {
                mark_success(tx.id, Some(cb.ref_id.as_str())).await?;
                let details = json!({
                    "refId": cb.ref_id,
                    "orderId": tx.order_id.clone().unwrap_or_default(),
                    "saleOrderId": sale_order_id,
                    "saleReferenceId": sale_reference_id,
                    "verifyResult": 0,
                    "settleResult": settle_value,
                })
                .to_string();
                return grant_purchase(&session, site, &tx, details).await;
            }
            mark_failed(tx.id).await?;
            let n: i64 = settle_value.parse().unwrap_or(0);
            let mapped = mellat_error_message(n);
            let msg = if mapped.is_empty() {
                format!("خطا در تسویه پرداخت: کد {}", settle_value)
            } else {
                mapped
            };
            return Ok(failure_redirect(&session, site, &msg));
        }
        mark_failed(tx.id).await?;
        let n: i64 = verify_value.parse().unwrap_or(0);
        let mapped = mellat_error_message(n);
        let msg = if mapped.is_empty() {
            format!("خطا در تایید پرداخت: کد {}", verify_value)
        } else {
            mapped
        };
        return Ok(failure_redirect(&session, site, &msg));
    }
    mark_failed(tx.id).await?;
    let msg = if cb.res_code != "0" {
        format!("خطا در درگاه پرداخت: کد {}", cb.res_code)
    } else {
        "پرداخت توسط کاربر لغو شد یا ناموفق بود.".to_string()
    };
    Ok(failure_redirect(&session, site, &msg))
}

// ---------------------------------------------------------------------------
// Cancel routes (GET /<gateway>/cancel/membership)
// ---------------------------------------------------------------------------

async fn cancel_common(session: Session, site: Section<Site>, keyword: &str) -> laravel::Result<Response> {
    let site = &*site;
    let lang = checkout::current_lang(&session).await?;
    session.flash("warning", checkout::trans(&lang, "cancel_payment"));
    let txn_id: Option<String> = session.get("payment_txn_id");
    let gw_keyword: Option<String> = session.get("payment_gateway");
    if let (Some(txn_id), Some(gw_keyword)) = (txn_id, gw_keyword) {
        if gw_keyword == keyword {
            let ident = txn_id.clone();
            if let Some(gw) = gateway_by_keyword(keyword).await? {
                let gid = gw.id;
                db::query!(
                    "UPDATE transactions SET status = 'cancelled', payload = NULL, updated_at = NOW() WHERE transaction_id = {ident} AND gateway_id = {gid} AND status = 'pending'"
                )
                .update()
                .await?;
            }
        }
    }
    session.forget("payment_txn_id");
    session.forget("payment_gateway");
    Ok(Redirect::to(retry_url(&session, site)).into_response())
}

pub async fn zarinpal_cancel(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    cancel_common(session, site, "zarinpal").await
}
pub async fn zibal_cancel(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    cancel_common(session, site, "zibal").await
}
pub async fn idpay_cancel(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    cancel_common(session, site, "idpay").await
}
pub async fn nextpay_cancel(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    cancel_common(session, site, "nextpay").await
}
pub async fn payir_cancel(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    cancel_common(session, site, "payir").await
}
pub async fn mellat_cancel(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    cancel_common(session, site, "mellat").await
}
pub async fn stripe_cancel(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    cancel_common(session, site, "stripe").await
}
pub async fn paypal_cancel(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    cancel_common(session, site, "paypal").await
}
pub async fn iyzico_cancel(session: Session, site: Section<Site>) -> laravel::Result<Response> {
    cancel_common(session, site, "iyzico").await
}

// ---------------------------------------------------------------------------
// Stripe (Checkout Sessions + Webhook HMAC-SHA256)
// ---------------------------------------------------------------------------

fn stripe_secret_key(info: &Value) -> String {
    for key in ["secret_key", "secret", "key"] {
        let v = info_str(info, key);
        if !v.is_empty() && !v.starts_with("pk_") {
            return v;
        }
    }
    std::env::var("STRIPE_SECRET_KEY")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_default()
}

fn stripe_webhook_secret(info: &Value) -> String {
    for key in ["webhook_secret", "endpoint_secret"] {
        let v = info_str(info, key);
        if !v.is_empty() {
            return v;
        }
    }
    std::env::var("STRIPE_WEBHOOK_SECRET")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_default()
}

fn stripe_minor_units(amount: f64, currency: &str) -> i64 {
    let cur = currency.trim().to_ascii_lowercase();
    let zero_decimal = matches!(
        cur.as_str(),
        "bif" | "clp" | "djf" | "gnf" | "jpy" | "kmf" | "krw" | "mga"
            | "pyg" | "rwf" | "ugx" | "vnd" | "vuv" | "xaf" | "xof" | "xpf"
    );
    if zero_decimal {
        amount.round() as i64
    } else {
        (amount * 100.0).round() as i64
    }
}

pub(crate) fn verify_stripe_signature(
    raw_body: &[u8],
    sig_header: &str,
    secret: &str,
    now_unix: i64,
) -> bool {
    let secret = secret.trim();
    if secret.is_empty() || sig_header.trim().is_empty() {
        return false;
    }
    let mut timestamp: Option<i64> = None;
    let mut v1_sigs: Vec<String> = Vec::new();
    for part in sig_header.split(',') {
        let Some((k, v)) = part.split_once('=') else {
            continue;
        };
        let k = k.trim();
        let v = v.trim();
        if k == "t" {
            timestamp = v.parse::<i64>().ok();
        } else if k == "v1" && !v.is_empty() {
            v1_sigs.push(v.to_ascii_lowercase());
        }
    }
    let Some(ts) = timestamp else {
        return false;
    };
    if (now_unix - ts).abs() > 300 || v1_sigs.is_empty() {
        return false;
    }
    let prefix = format!("{}.", ts);
    let mut signed = Vec::with_capacity(prefix.len() + raw_body.len());
    signed.extend_from_slice(prefix.as_bytes());
    signed.extend_from_slice(raw_body);
    let expected = hex_lower(&hmac_sha256(secret.as_bytes(), &signed));
    v1_sigs
        .iter()
        .any(|sig| helpers::constant_time_eq(sig.as_bytes(), expected.as_bytes()))
}

#[allow(clippy::too_many_arguments)]
async fn initiate_stripe(
    site: &Site,
    _request: &Request,
    gw: &GatewayRow,
    info: &Value,
    user_id: Option<i64>,
    ip: &str,
    price: f64,
    currency: &str,
    payload: &Value,
    payload_json: &str,
) -> laravel::Result<InitOutcome> {
    let secret = stripe_secret_key(info);
    if secret.is_empty() {
        return Ok(InitOutcome::fail("درگاه Stripe تنظیم نشده است."));
    }
    let cur = {
        let c = currency.trim().to_ascii_lowercase();
        if c.is_empty() || c == "irr" || c == "irt" {
            "usd".to_string()
        } else {
            c
        }
    };
    let unit_amount = stripe_minor_units(price, &cur);
    if unit_amount <= 0 {
        return Ok(InitOutcome::fail("مبلغ نامعتبر است."));
    }
    let base_api = api_base("STRIPE_API_BASE", "https://api.stripe.com");
    let oid = order_id("STRIPE");
    let success_url = {
        let configured = info_str(info, "callback_url");
        let base = site.base_url();
        if !configured.is_empty() && configured.starts_with(&base) {
            configured
        } else {
            format!("{}/stripe/success?session_id={{CHECKOUT_SESSION_ID}}", base)
        }
    };
    let cancel_url = format!("{}/stripe/cancel/membership", site.base_url());
    let title = {
        let t = field_text(payload, "package_title");
        if t.is_empty() { "ProResume Membership".to_string() } else { t }
    };
    let mut form_obj = serde_json::Map::new();
    form_obj.insert("mode".into(), json!("payment"));
    form_obj.insert("success_url".into(), json!(success_url));
    form_obj.insert("cancel_url".into(), json!(cancel_url));
    form_obj.insert("client_reference_id".into(), json!(oid));
    form_obj.insert("line_items[0][price_data][currency]".into(), json!(cur));
    form_obj.insert("line_items[0][price_data][product_data][name]".into(), json!(title));
    form_obj.insert("line_items[0][price_data][unit_amount]".into(), json!(unit_amount));
    form_obj.insert("line_items[0][quantity]".into(), json!(1));
    form_obj.insert("metadata[order_id]".into(), json!(oid));
    let email = field_text(payload, "email");
    if !email.is_empty() {
        form_obj.insert("customer_email".into(), json!(email));
    }

    let response = match client::post(format!("{}/v1/checkout/sessions", base_api))
        .token(&secret)
        .accept_json()
        .timeout(30.seconds())
        .form(Value::Object(form_obj))
        .await
    {
        Ok(r) => r,
        Err(_) => return Ok(InitOutcome::fail("خطا در اتصال به درگاه Stripe.")),
    };
    let result = response.json::<Value>().unwrap_or(Value::Null);
    if response.successful() {
        if let (Some(session_id), Some(session_url)) = (field_str(&result, "id"), field_str(&result, "url")) {
            let cur_upper = cur.to_ascii_uppercase();
            let db_id = insert_transaction_returning_id(NewTransaction {
                gateway_id: gw.id,
                user_id,
                amount: price,
                currency: &cur_upper,
                transaction_id: &session_id,
                order_id: &oid,
                ip,
                payment_url: Some(&session_url),
                payload_json,
            })
            .await?;
            return Ok(InitOutcome::go_with_id(session_url, session_id, db_id));
        }
    }
    let msg = result
        .get("error")
        .and_then(|e| field_str(e, "message"))
        .unwrap_or_else(|| "خطا در اتصال به درگاه Stripe.".to_string());
    Ok(InitOutcome::fail(msg))
}

pub async fn stripe_success(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let cb = read_cb(&request).await?;
    let site = &*site;
    let session_id = if !cb.session_id.is_empty() {
        cb.session_id
    } else {
        session.get::<String>("payment_txn_id").unwrap_or_default()
    };
    let Some(gw) = gateway_by_keyword("stripe").await? else {
        return Ok(failure_redirect(&session, site, "تراکنش یافت نشد."));
    };
    let tx = match require_locked(&session, site, &session_id, &gw).await? {
        Ok(tx) => tx,
        Err(resp) => return Ok(resp),
    };
    let info = info_value(&gw);
    let secret = stripe_secret_key(&info);
    if secret.is_empty() {
        mark_pending(tx.id).await?;
        return Ok(failure_redirect(&session, site, "درگاه Stripe تنظیم نشده است."));
    }
    let base_api = api_base("STRIPE_API_BASE", "https://api.stripe.com");
    let response = match client::get(format!("{}/v1/checkout/sessions/{}", base_api, session_id))
        .token(&secret)
        .accept_json()
        .timeout(30.seconds())
        .await
    {
        Ok(r) => r,
        Err(_) => {
            mark_pending(tx.id).await?;
            return Ok(failure_redirect(&session, site, "خطا در تایید پرداخت Stripe."));
        }
    };
    let result = response.json::<Value>().unwrap_or(Value::Null);
    let paid = field_str(&result, "payment_status").as_deref() == Some("paid");
    let cur = tx.currency.as_deref().unwrap_or("USD");
    let expected_minor = stripe_minor_units(tx.amount, cur) as f64;
    let amount_total = field_i64(&result, "amount_total");
    let ok_amount = amount_ok_strict(amount_total, expected_minor);
    if response.successful() && paid && ok_amount {
        let tracking = field_str(&result, "payment_intent").unwrap_or_else(|| session_id.clone());
        mark_success(tx.id, Some(tracking.as_str())).await?;
        let details = json!({
            "session_id": session_id,
            "payment_intent": tracking,
            "amount_total": amount_total,
            "gateway": "Stripe",
        })
        .to_string();
        return grant_purchase(&session, site, &tx, details).await;
    }
    mark_failed(tx.id).await?;
    let msg = if paid && !ok_amount {
        "مبلغ تایید شده با سفارش هم‌خوانی ندارد."
    } else {
        "پرداخت Stripe تایید نشد."
    };
    Ok(failure_redirect(&session, site, msg))
}

pub async fn stripe_webhook(request: Request) -> laravel::Result<Response> {
    let sig_header = request.header("stripe-signature").unwrap_or("").to_string();
    let Some(raw_bytes) = request.content().map(|b| b.to_vec()) else {
        return Ok(Json(json!({"ok": false, "error": "missing body"}))
            .into_response()
            .with_status(StatusCode::BAD_REQUEST));
    };
    let Some(gw) = gateway_by_keyword("stripe").await? else {
        return Ok(Json(json!({"ok": false, "error": "stripe gateway not configured"}))
            .into_response()
            .with_status(StatusCode::UNAUTHORIZED));
    };
    let info = info_value(&gw);
    let secret = stripe_webhook_secret(&info);
    let now_unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    if !verify_stripe_signature(&raw_bytes, &sig_header, &secret, now_unix) {
        return Ok(Json(json!({"ok": false, "error": "invalid signature"}))
            .into_response()
            .with_status(StatusCode::UNAUTHORIZED));
    }
    let raw_str = String::from_utf8_lossy(&raw_bytes).to_string();
    let event: Value = match serde_json::from_slice(&raw_bytes) {
        Ok(v) => v,
        Err(_) => {
            return Ok(Json(json!({"ok": false, "error": "invalid json"}))
                .into_response()
                .with_status(StatusCode::BAD_REQUEST));
        }
    };
    let event_type = field_text(&event, "type");
    if event_type != "checkout.session.completed" {
        return Ok(Json(json!({"ok": true, "ignored": event_type})).into_response());
    }
    let obj = event
        .get("data")
        .and_then(|d| d.get("object"))
        .cloned()
        .unwrap_or(Value::Null);
    let session_id = field_text(&obj, "id");
    let paid = field_str(&obj, "payment_status").as_deref() == Some("paid");
    if session_id.is_empty() || !paid {
        return Ok(Json(json!({"ok": true, "status": "not_paid"})).into_response());
    }
    match lock_transaction(&session_id, gw.id).await? {
        TxLock::NotFound => Ok(Json(json!({"ok": true, "status": "not_found"})).into_response()),
        TxLock::Already => Ok(Json(json!({"ok": true, "status": "already_processed"})).into_response()),
        TxLock::Ready(tx) => {
            let cur = tx.currency.as_deref().unwrap_or("USD");
            let expected_minor = stripe_minor_units(tx.amount, cur) as f64;
            let amount_total = field_i64(&obj, "amount_total");
            if !amount_ok_strict(amount_total, expected_minor) {
                mark_failed(tx.id).await?;
                return Ok(Json(json!({"ok": false, "error": "amount mismatch"}))
                    .into_response()
                    .with_status(StatusCode::UNPROCESSABLE_ENTITY));
            }
            let tracking = field_str(&obj, "payment_intent").unwrap_or_else(|| session_id.clone());
            mark_success(tx.id, Some(tracking.as_str())).await?;
            if let GrantOutcome::Granted { invoice, .. } = grant_purchase_core(&tx, raw_str).await? {
                dispatch_invoice_email(&invoice).await;
            }
            Ok(Json(json!({"ok": true, "status": "success"})).into_response())
        }
    }
}

// ---------------------------------------------------------------------------
// PayPal (REST v2 Orders)
// ---------------------------------------------------------------------------

fn paypal_base(info: &Value) -> String {
    let default = if sandbox_on(info) {
        "https://api-m.sandbox.paypal.com"
    } else {
        "https://api-m.paypal.com"
    };
    api_base("PAYPAL_API_BASE", default)
}

async fn paypal_access_token(base: &str, info: &Value) -> Option<String> {
    let client_id = info_str(info, "client_id");
    let client_secret = info_str(info, "client_secret");
    if client_id.is_empty() || client_secret.is_empty() {
        return None;
    }
    let resp = client::post(format!("{}/v1/oauth2/token", base))
        .basic_auth(&client_id, &client_secret)
        .accept_json()
        .timeout(30.seconds())
        .form(json!({"grant_type": "client_credentials"}))
        .await
        .ok()?;
    if !resp.successful() {
        return None;
    }
    let v = resp.json::<Value>().unwrap_or(Value::Null);
    field_str(&v, "access_token").filter(|s| !s.is_empty())
}

#[allow(clippy::too_many_arguments)]
async fn initiate_paypal(
    site: &Site,
    gw: &GatewayRow,
    info: &Value,
    user_id: Option<i64>,
    ip: &str,
    price: f64,
    currency: &str,
    _payload: &Value,
    payload_json: &str,
) -> laravel::Result<InitOutcome> {
    let base = paypal_base(info);
    let Some(token) = paypal_access_token(&base, info).await else {
        return Ok(InitOutcome::fail("درگاه PayPal تنظیم نشده یا اتصال ناموفق بود."));
    };
    let cur = {
        let c = currency.trim().to_ascii_uppercase();
        if c.is_empty() || c == "IRR" || c == "IRT" {
            "USD".to_string()
        } else {
            c
        }
    };
    let oid = order_id("PAYPAL");
    let return_url = callback_url(site, info, "/paypal/success");
    let cancel_url = format!("{}/paypal/cancel/membership", site.base_url());
    let body = json!({
        "intent": "CAPTURE",
        "purchase_units": [{
            "reference_id": oid,
            "amount": {
                "currency_code": cur,
                "value": format!("{:.2}", price),
            }
        }],
        "application_context": {
            "return_url": return_url,
            "cancel_url": cancel_url,
        }
    });
    let response = match client::post(format!("{}/v2/checkout/orders", base))
        .token(&token)
        .accept_json()
        .timeout(30.seconds())
        .json(&body)
        .await
    {
        Ok(r) => r,
        Err(_) => return Ok(InitOutcome::fail("خطا در اتصال به درگاه PayPal.")),
    };
    let result = response.json::<Value>().unwrap_or(Value::Null);
    if response.successful() {
        if let Some(pp_id) = field_str(&result, "id") {
            let approve_url = result
                .get("links")
                .and_then(|l| l.as_array())
                .and_then(|links| {
                    links.iter().find_map(|link| {
                        let rel = field_str(link, "rel")?;
                        if rel == "approve" || rel == "payer-action" {
                            field_str(link, "href")
                        } else {
                            None
                        }
                    })
                });
            if let Some(url) = approve_url {
                let db_id = insert_transaction_returning_id(NewTransaction {
                    gateway_id: gw.id,
                    user_id,
                    amount: price,
                    currency: &cur,
                    transaction_id: &pp_id,
                    order_id: &oid,
                    ip,
                    payment_url: Some(&url),
                    payload_json,
                })
                .await?;
                return Ok(InitOutcome::go_with_id(url, pp_id, db_id));
            }
        }
    }
    let msg = field_str(&result, "message").unwrap_or_else(|| "خطا در اتصال به درگاه PayPal.".to_string());
    Ok(InitOutcome::fail(msg))
}

fn paypal_captured_amount(result: &Value) -> Option<f64> {
    let units = result.get("purchase_units")?.as_array()?;
    let unit = units.first()?;
    let val_str = unit
        .get("payments")
        .and_then(|p| p.get("captures"))
        .and_then(|c| c.as_array())
        .and_then(|arr| arr.first())
        .and_then(|cap| cap.get("amount"))
        .and_then(|a| a.get("value"))
        .and_then(val_str)
        .or_else(|| {
            unit.get("amount")
                .and_then(|a| a.get("value"))
                .and_then(val_str)
        })?;
    val_str.trim().parse::<f64>().ok()
}

pub async fn paypal_success(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let cb = read_cb(&request).await?;
    let site = &*site;
    let order_tok = if !cb.token.is_empty() {
        cb.token
    } else {
        session.get::<String>("payment_txn_id").unwrap_or_default()
    };
    let Some(gw) = gateway_by_keyword("paypal").await? else {
        return Ok(failure_redirect(&session, site, "تراکنش یافت نشد."));
    };
    let tx = match require_locked(&session, site, &order_tok, &gw).await? {
        Ok(tx) => tx,
        Err(resp) => return Ok(resp),
    };
    let info = info_value(&gw);
    let base = paypal_base(&info);
    let Some(access) = paypal_access_token(&base, &info).await else {
        mark_pending(tx.id).await?;
        return Ok(failure_redirect(&session, site, "خطا در احراز هویت PayPal."));
    };
    let response = match client::post(format!("{}/v2/checkout/orders/{}/capture", base, order_tok))
        .token(&access)
        .accept_json()
        .timeout(30.seconds())
        .json(&json!({}))
        .await
    {
        Ok(r) => r,
        Err(_) => {
            mark_pending(tx.id).await?;
            return Ok(failure_redirect(&session, site, "خطا در تایید پرداخت PayPal."));
        }
    };
    let result = response.json::<Value>().unwrap_or(Value::Null);
    let completed = field_str(&result, "status").as_deref() == Some("COMPLETED");
    let captured_amt = paypal_captured_amount(&result);
    let ok_amount = amount_ok_f64(captured_amt, tx.amount);
    if response.successful() && completed && ok_amount {
        let capture_id = result
            .get("purchase_units")
            .and_then(|u| u.as_array())
            .and_then(|arr| arr.first())
            .and_then(|u| u.get("payments"))
            .and_then(|p| p.get("captures"))
            .and_then(|c| c.as_array())
            .and_then(|arr| arr.first())
            .and_then(|c| field_str(c, "id"))
            .unwrap_or_else(|| order_tok.clone());
        mark_success(tx.id, Some(capture_id.as_str())).await?;
        let details = json!({
            "order_id": order_tok,
            "capture_id": capture_id,
            "amount": captured_amt,
            "gateway": "Paypal",
        })
        .to_string();
        return grant_purchase(&session, site, &tx, details).await;
    }
    mark_failed(tx.id).await?;
    let msg = if completed && !ok_amount {
        "مبلغ تایید شده با سفارش هم‌خوانی ندارد."
    } else {
        "پرداخت PayPal تایید نشد."
    };
    Ok(failure_redirect(&session, site, msg))
}

// ---------------------------------------------------------------------------
// Iyzico (Checkout Form)
// ---------------------------------------------------------------------------

fn iyzico_base(info: &Value) -> String {
    let default = if sandbox_on(info) {
        "https://sandbox-api.iyzipay.com"
    } else {
        "https://api.iyzipay.com"
    };
    api_base("IYZICO_API_BASE", default)
}

fn iyzico_auth_headers(api_key: &str, secret_key: &str, uri_path: &str, body_str: &str) -> (String, String) {
    let rnd = laravel::str::random(16);
    let payload = format!("{}{}{}", rnd, uri_path, body_str);
    let sig = base64_encode(&hmac_sha256(secret_key.as_bytes(), payload.as_bytes()));
    (format!("IYZWS {}:{}", api_key, sig), rnd)
}

#[allow(clippy::too_many_arguments)]
async fn initiate_iyzico(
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
    let api_key = info_str(info, "api_key");
    let secret_key = info_str(info, "secret_key");
    if api_key.is_empty() || secret_key.is_empty() {
        return Ok(InitOutcome::fail("درگاه Iyzico تنظیم نشده است."));
    }
    let cur = {
        let c = currency.trim().to_ascii_uppercase();
        if c.is_empty() || c == "IRR" || c == "IRT" {
            "TRY".to_string()
        } else {
            c
        }
    };
    let oid = order_id("IYZICO");
    let callback = callback_url(site, info, "/iyzico/success");
    let fname = {
        let s = field_text(payload, "first_name");
        if s.is_empty() { "Customer".to_string() } else { s }
    };
    let lname = {
        let s = field_text(payload, "last_name");
        if s.is_empty() { "User".to_string() } else { s }
    };
    let email = {
        let s = field_text(payload, "email");
        if s.is_empty() { "customer@example.com".to_string() } else { s }
    };
    let phone = {
        let s = field_text(payload, "phone");
        if s.is_empty() { "+905350000000".to_string() } else { s }
    };
    let city = {
        let s = field_text(payload, "city");
        if s.is_empty() { "Istanbul".to_string() } else { s }
    };
    let country = {
        let s = field_text(payload, "country");
        if s.is_empty() { "Turkey".to_string() } else { s }
    };
    let address = {
        let s = field_text(payload, "address");
        if s.is_empty() { "Address".to_string() } else { s }
    };
    let zip = {
        let s = field_text(payload, "zip_code");
        if s.is_empty() { "34000".to_string() } else { s }
    };
    let price_str = format!("{:.2}", price);
    let uri_path = "/payment/iyzipos/checkoutform/initialize/auth/ecom";
    let body = json!({
        "locale": "en",
        "conversationId": oid,
        "price": price_str,
        "paidPrice": price_str,
        "currency": cur,
        "basketId": oid,
        "paymentGroup": "PRODUCT",
        "callbackUrl": callback,
        "enabledInstallments": [2, 3, 6, 9],
        "buyer": {
            "id": user_id.map(|u| u.to_string()).unwrap_or_else(|| "guest".to_string()),
            "name": fname,
            "surname": lname,
            "gsmNumber": phone,
            "email": email,
            "identityNumber": phone,
            "registrationAddress": address,
            "ip": ip,
            "city": city,
            "country": country,
            "zipCode": zip,
        },
        "shippingAddress": {
            "contactName": format!("{} {}", fname, lname),
            "city": city,
            "country": country,
            "address": address,
            "zipCode": zip,
        },
        "billingAddress": {
            "contactName": format!("{} {}", fname, lname),
            "city": city,
            "country": country,
            "address": address,
            "zipCode": zip,
        },
        "basketItems": [{
            "id": oid,
            "name": field_text(payload, "package_title"),
            "category1": "Membership",
            "itemType": "VIRTUAL",
            "price": price_str,
        }]
    });
    let body_str = serde_json::to_string(&body).unwrap_or_else(|_| "{}".to_string());
    let (auth, rnd) = iyzico_auth_headers(&api_key, &secret_key, uri_path, &body_str);
    let base = iyzico_base(info);
    let response = match client::post(format!("{}{}", base, uri_path))
        .header("Authorization", &auth)
        .header("x-iyzi-rnd", &rnd)
        .accept_json()
        .timeout(30.seconds())
        .body(body_str.into_bytes(), "application/json")
        .await
    {
        Ok(r) => r,
        Err(_) => return Ok(InitOutcome::fail("خطا در اتصال به درگاه Iyzico.")),
    };
    let result = response.json::<Value>().unwrap_or(Value::Null);
    if response.successful() && field_str(&result, "status").as_deref() == Some("success") {
        let token = field_str(&result, "token").unwrap_or_default();
        let page_url = field_str(&result, "paymentPageUrl")
            .or_else(|| field_str(&result, "payWithIyzicoPageUrl"))
            .unwrap_or_default();
        if !token.is_empty() && !page_url.is_empty() {
            let db_id = insert_transaction_returning_id(NewTransaction {
                gateway_id: gw.id,
                user_id,
                amount: price,
                currency: &cur,
                transaction_id: &token,
                order_id: &oid,
                ip,
                payment_url: Some(&page_url),
                payload_json,
            })
            .await?;
            return Ok(InitOutcome::go_with_id(page_url, token, db_id));
        }
    }
    let msg = field_str(&result, "errorMessage").unwrap_or_else(|| "خطا در اتصال به درگاه Iyzico.".to_string());
    Ok(InitOutcome::fail(msg))
}

pub async fn iyzico_success(
    session: Session,
    site: Section<Site>,
    request: Request,
) -> laravel::Result<Response> {
    let cb = read_cb(&request).await?;
    let site = &*site;
    let tok = if !cb.token.is_empty() {
        cb.token
    } else {
        session.get::<String>("payment_txn_id").unwrap_or_default()
    };
    let Some(gw) = gateway_by_keyword("iyzico").await? else {
        return Ok(failure_redirect(&session, site, "تراکنش یافت نشد."));
    };
    let tx = match require_locked(&session, site, &tok, &gw).await? {
        Ok(tx) => tx,
        Err(resp) => return Ok(resp),
    };
    let info = info_value(&gw);
    let api_key = info_str(&info, "api_key");
    let secret_key = info_str(&info, "secret_key");
    if api_key.is_empty() || secret_key.is_empty() {
        mark_pending(tx.id).await?;
        return Ok(failure_redirect(&session, site, "درگاه Iyzico تنظیم نشده است."));
    }
    let uri_path = "/payment/iyzipos/checkoutform/auth/ecom/detail";
    let body = json!({
        "locale": "en",
        "conversationId": tx.order_id.clone().unwrap_or_default(),
        "token": tok,
    });
    let body_str = serde_json::to_string(&body).unwrap_or_else(|_| "{}".to_string());
    let (auth, rnd) = iyzico_auth_headers(&api_key, &secret_key, uri_path, &body_str);
    let base = iyzico_base(&info);
    let response = match client::post(format!("{}{}", base, uri_path))
        .header("Authorization", &auth)
        .header("x-iyzi-rnd", &rnd)
        .accept_json()
        .timeout(30.seconds())
        .body(body_str.into_bytes(), "application/json")
        .await
    {
        Ok(r) => r,
        Err(_) => {
            mark_pending(tx.id).await?;
            return Ok(failure_redirect(&session, site, "خطا در تایید پرداخت Iyzico."));
        }
    };
    let result = response.json::<Value>().unwrap_or(Value::Null);
    let api_ok = field_str(&result, "status").as_deref() == Some("success");
    let pay_ok = field_str(&result, "paymentStatus").as_deref() == Some("SUCCESS");
    let paid_price = result.get("paidPrice").and_then(|v| {
        v.as_f64()
            .or_else(|| val_str(v).and_then(|s| s.trim().parse::<f64>().ok()))
    });
    let ok_amount = amount_ok_f64(paid_price, tx.amount);
    if response.successful() && api_ok && pay_ok && ok_amount {
        let payment_id = field_str(&result, "paymentId").unwrap_or_else(|| tok.clone());
        mark_success(tx.id, Some(payment_id.as_str())).await?;
        let details = json!({
            "token": tok,
            "paymentId": payment_id,
            "paidPrice": paid_price,
            "gateway": "Iyzico",
        })
        .to_string();
        return grant_purchase(&session, site, &tx, details).await;
    }
    mark_failed(tx.id).await?;
    let msg = if pay_ok && !ok_amount {
        "مبلغ تایید شده با سفارش هم‌خوانی ندارد.".to_string()
    } else {
        field_str(&result, "errorMessage").unwrap_or_else(|| "پرداخت Iyzico تایید نشد.".to_string())
    };
    Ok(failure_redirect(&session, site, &msg))
}

// ---------------------------------------------------------------------------
// Inquiry, Refund/Reversal, and Pending Transaction Reconciliation
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub(crate) struct GatewayOpResult {
    pub ok: bool,
    pub terminal_failure: bool,
    #[allow(dead_code)]
    pub status: String,
    #[allow(dead_code)]
    pub message: String,
    pub ref_id: Option<String>,
    pub raw: Value,
}

#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct ReconcileReport {
    pub checked: usize,
    pub approved: usize,
    pub rejected: usize,
    pub errors: Vec<String>,
}

#[derive(Debug, db::FromRow)]
struct GatewayKeywordRow {
    keyword: Option<String>,
    information: Option<String>,
}

async fn gateway_keyword_for_tx(tx: &TxRow) -> laravel::Result<(String, Value)> {
    let gid = tx.gateway_id;
    if let Some(row) = db::query!(
        "SELECT keyword, CAST(information AS CHAR) AS information FROM payment_gateways WHERE id = {gid} LIMIT 1"
    )
    .select_one_as::<GatewayKeywordRow>()
    .await?
    {
        let kw = row.keyword.unwrap_or_default();
        let info = row
            .information
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .and_then(|s| serde_json::from_str::<Value>(s).ok())
            .unwrap_or_else(|| json!({}));
        return Ok((kw, info));
    }
    let fallback_kw = match tx.gateway_id {
        9001 => "balepay".to_string(),
        9002 => "card_to_card".to_string(),
        9003 => "nowpayments".to_string(),
        _ => tx
            .payload
            .as_deref()
            .and_then(|s| serde_json::from_str::<Value>(s).ok())
            .and_then(|v| field_str(&v, "payment_method"))
            .and_then(|m| method_keyword(&m).map(|s| s.to_string()))
            .unwrap_or_default(),
    };
    Ok((fallback_kw, json!({})))
}

pub(crate) async fn inquiry(tx: &TxRow) -> laravel::Result<GatewayOpResult> {
    let (keyword, info) = gateway_keyword_for_tx(tx).await?;
    let txn_id = tx.transaction_id.clone().unwrap_or_default();
    if txn_id.is_empty() {
        return Ok(GatewayOpResult {
            ok: false,
            terminal_failure: false,
            status: "missing_id".to_string(),
            message: "Missing transaction_id".to_string(),
            ref_id: None,
            raw: Value::Null,
        });
    }
    match keyword.as_str() {
        "zarinpal" => {
            let merchant = info_str(&info, "merchant_id");
            let (api, _) = zarinpal_bases(&info);
            let body = json!({
                "merchant_id": merchant,
                "authority": txn_id,
                "amount": tx.amount.round() as i64,
            });
            let resp = match client::post(format!("{}/pg/v4/payment/verify.json", api))
                .accept_json()
                .timeout(20.seconds())
                .json(&body)
                .await
            {
                Ok(r) => r,
                Err(e) => {
                    return Ok(GatewayOpResult {
                        ok: false,
                        terminal_failure: false,
                        status: "network_error".to_string(),
                        message: e.to_string(),
                        ref_id: None,
                        raw: Value::Null,
                    });
                }
            };
            let raw = resp.json::<Value>().unwrap_or(Value::Null);
            let data = raw.get("data").cloned().unwrap_or(Value::Null);
            let code = field_i64(&data, "code");
            if code == Some(100) || code == Some(101) {
                let ref_id = field_str(&data, "ref_id").unwrap_or(txn_id);
                return Ok(GatewayOpResult {
                    ok: true,
                    terminal_failure: false,
                    status: "paid".to_string(),
                    message: "Verified".to_string(),
                    ref_id: Some(ref_id),
                    raw,
                });
            }
            let terminal = matches!(code, Some(-50 | -51 | -53 | -54));
            Ok(GatewayOpResult {
                ok: false,
                terminal_failure: terminal,
                status: format!("code_{}", code.unwrap_or(0)),
                message: code.map(zarinpal_error_message).unwrap_or_default(),
                ref_id: None,
                raw,
            })
        }
        "zibal" => {
            let merchant = if sandbox_on(&info) {
                "zibal".to_string()
            } else {
                info_str(&info, "merchant_id")
            };
            let base = api_base("ZIBAL_API_BASE", "https://gateway.zibal.ir");
            let resp = match client::post(format!("{}/v1/inquiry", base))
                .accept_json()
                .timeout(20.seconds())
                .json(&json!({"merchant": merchant, "trackId": txn_id}))
                .await
            {
                Ok(r) => r,
                Err(e) => {
                    return Ok(GatewayOpResult {
                        ok: false,
                        terminal_failure: false,
                        status: "network_error".to_string(),
                        message: e.to_string(),
                        ref_id: None,
                        raw: Value::Null,
                    });
                }
            };
            let raw = resp.json::<Value>().unwrap_or(Value::Null);
            let code = field_i64(&raw, "result");
            let paid_status = field_i64(&raw, "status");
            let ok_amt = amount_ok_strict(field_i64(&raw, "amount"), tx.amount);
            if code == Some(100) && matches!(paid_status, Some(1 | 2)) && ok_amt {
                let ref_id = field_str(&raw, "refNumber").unwrap_or(txn_id);
                return Ok(GatewayOpResult {
                    ok: true,
                    terminal_failure: false,
                    status: "paid".to_string(),
                    message: "Verified".to_string(),
                    ref_id: Some(ref_id),
                    raw,
                });
            }
            let terminal = matches!(paid_status, Some(3..=8));
            Ok(GatewayOpResult {
                ok: false,
                terminal_failure: terminal,
                status: format!("status_{}", paid_status.unwrap_or(-1)),
                message: field_text(&raw, "message"),
                ref_id: None,
                raw,
            })
        }
        "idpay" => {
            let api_key = info_str(&info, "api_key");
            let base = api_base("IDPAY_API_BASE", "https://api.idpay.ir");
            let resp = match client::post(format!("{}/v1.1/payment/inquiry", base))
                .accept_json()
                .header("X-API-KEY", api_key.as_str())
                .header("X-SANDBOX", if sandbox_on(&info) { "1" } else { "0" })
                .timeout(20.seconds())
                .json(&json!({"id": txn_id, "order_id": tx.order_id.clone().unwrap_or_default()}))
                .await
            {
                Ok(r) => r,
                Err(e) => {
                    return Ok(GatewayOpResult {
                        ok: false,
                        terminal_failure: false,
                        status: "network_error".to_string(),
                        message: e.to_string(),
                        ref_id: None,
                        raw: Value::Null,
                    });
                }
            };
            let raw = resp.json::<Value>().unwrap_or(Value::Null);
            let st = field_i64(&raw, "status");
            let ok_amt = amount_ok_strict(field_i64(&raw, "amount"), tx.amount);
            if matches!(st, Some(100 | 101 | 200)) && ok_amt {
                let track = field_str(&raw, "track_id").unwrap_or(txn_id);
                return Ok(GatewayOpResult {
                    ok: true,
                    terminal_failure: false,
                    status: "paid".to_string(),
                    message: "Verified".to_string(),
                    ref_id: Some(track),
                    raw,
                });
            }
            let terminal = matches!(st, Some(2 | 3 | 4 | 5 | 6 | 7));
            Ok(GatewayOpResult {
                ok: false,
                terminal_failure: terminal,
                status: format!("status_{}", st.unwrap_or(-1)),
                message: field_text(&raw, "error_message"),
                ref_id: None,
                raw,
            })
        }
        "mellat" => {
            let (Some(sale_order_id), Some(sale_reference_id)) = (
                tx.sale_order_id.filter(|&v| v > 0),
                tx.sale_reference_id.filter(|&v| v > 0),
            ) else {
                return Ok(GatewayOpResult {
                    ok: false,
                    terminal_failure: false,
                    status: "awaiting_callback".to_string(),
                    message: "Mellat saleOrderId/saleReferenceId not yet received".to_string(),
                    ref_id: None,
                    raw: Value::Null,
                });
            };
            let terminal_id = info_str(&info, "terminal_id");
            let username = info_str(&info, "username");
            let password = info_str(&info, "password");
            let order_str = tx.order_id.as_deref().unwrap_or("");
            let inner = format!(
                "<inter:bpInquiryRequest><terminalId>{}</terminalId><userName>{}</userName><userPassword>{}</userPassword><orderId>{}</orderId><saleOrderId>{}</saleOrderId><saleReferenceId>{}</saleReferenceId></inter:bpInquiryRequest>",
                xml_escape(&terminal_id),
                xml_escape(&username),
                xml_escape(&password),
                xml_escape(order_str),
                sale_order_id,
                sale_reference_id,
            );
            let env = format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?><soapenv:Envelope xmlns:soapenv=\"http://schemas.xmlsoap.org/soap/envelope/\" xmlns:inter=\"http://interfaces.core.sw.bps.com/\"><soapenv:Header/><soapenv:Body>{}</soapenv:Body></soapenv:Envelope>",
                inner
            );
            let (api, _) = mellat_bases();
            match mellat_soap(&api, "bpInquiryRequest", &env).await {
                Ok(text) => {
                    let code = xml_tag_value(&text, "bpInquiryRequestResult")
                        .and_then(|v| v.split(',').next().map(|s| s.trim().to_string()))
                        .unwrap_or_default();
                    if code != "0" {
                        return Ok(GatewayOpResult {
                            ok: false,
                            terminal_failure: !code.is_empty(),
                            status: code.clone(),
                            message: format!("Mellat inquiry code {}", code),
                            ref_id: None,
                            raw: json!({"inquiryResult": code}),
                        });
                    }
                    let settle_inner = format!(
                        "<inter:bpSettleRequest><terminalId>{}</terminalId><userName>{}</userName><userPassword>{}</userPassword><orderId>{}</orderId><saleOrderId>{}</saleOrderId><saleReferenceId>{}</saleReferenceId></inter:bpSettleRequest>",
                        xml_escape(&terminal_id),
                        xml_escape(&username),
                        xml_escape(&password),
                        xml_escape(order_str),
                        sale_order_id,
                        sale_reference_id,
                    );
                    let settle_env = format!(
                        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><soapenv:Envelope xmlns:soapenv=\"http://schemas.xmlsoap.org/soap/envelope/\" xmlns:inter=\"http://interfaces.core.sw.bps.com/\"><soapenv:Header/><soapenv:Body>{}</soapenv:Body></soapenv:Envelope>",
                        settle_inner
                    );
                    match mellat_soap(&api, "bpSettleRequest", &settle_env).await {
                        Ok(settle_text) => {
                            let settle_code = xml_tag_value(&settle_text, "bpSettleRequestResult")
                                .and_then(|v| v.split(',').next().map(|s| s.trim().to_string()))
                                .unwrap_or_default();
                            let ok = settle_code == "0" || settle_code == "45";
                            Ok(GatewayOpResult {
                                ok,
                                terminal_failure: !ok && !settle_code.is_empty(),
                                status: settle_code.clone(),
                                message: if ok {
                                    "Verified and settled".to_string()
                                } else {
                                    format!("Mellat settle code {}", settle_code)
                                },
                                ref_id: if ok { Some(txn_id) } else { None },
                                raw: json!({"inquiryResult": code, "settleResult": settle_code}),
                            })
                        }
                        Err(_) => Ok(GatewayOpResult {
                            ok: false,
                            terminal_failure: false,
                            status: "network_error".to_string(),
                            message: "Mellat SOAP settle error".to_string(),
                            ref_id: None,
                            raw: Value::Null,
                        }),
                    }
                }
                Err(_) => Ok(GatewayOpResult {
                    ok: false,
                    terminal_failure: false,
                    status: "network_error".to_string(),
                    message: "Mellat SOAP error".to_string(),
                    ref_id: None,
                    raw: Value::Null,
                }),
            }
        }
        "nowpayments" => {
            let api_key = {
                let k = info_str(&info, "api_key");
                if k.is_empty() {
                    std::env::var("NOWPAYMENTS_API_KEY").unwrap_or_default()
                } else {
                    k
                }
            };
            if api_key.is_empty() {
                return Ok(GatewayOpResult {
                    ok: false,
                    terminal_failure: false,
                    status: "unconfigured".to_string(),
                    message: "Missing NOWPayments API key".to_string(),
                    ref_id: None,
                    raw: Value::Null,
                });
            }
            let base = api_base("NOWPAYMENTS_API_BASE", "https://api.nowpayments.io");
            let resp = match client::get(format!("{}/v1/payment/{}", base, txn_id))
                .header("x-api-key", api_key.as_str())
                .accept_json()
                .timeout(20.seconds())
                .await
            {
                Ok(r) => r,
                Err(e) => {
                    return Ok(GatewayOpResult {
                        ok: false,
                        terminal_failure: false,
                        status: "network_error".to_string(),
                        message: e.to_string(),
                        ref_id: None,
                        raw: Value::Null,
                    });
                }
            };
            let raw = resp.json::<Value>().unwrap_or(Value::Null);
            let st = field_text(&raw, "payment_status");
            let paid = raw.get("actually_paid").and_then(|v| v.as_f64());
            let price_amt = raw.get("price_amount").and_then(|v| v.as_f64());
            let ok = matches!(st.as_str(), "finished" | "confirmed")
                && match (paid, price_amt) {
                    (Some(a), Some(p)) => a + 1e-8 >= p && amount_ok_f64(Some(p), tx.amount),
                    _ => false,
                };
            let terminal = matches!(st.as_str(), "failed" | "refunded" | "expired");
            Ok(GatewayOpResult {
                ok,
                terminal_failure: terminal,
                status: st,
                message: String::new(),
                ref_id: if ok { field_str(&raw, "payment_id").or(Some(txn_id)) } else { None },
                raw,
            })
        }
        "stripe" => {
            let secret = stripe_secret_key(&info);
            if secret.is_empty() {
                return Ok(GatewayOpResult {
                    ok: false,
                    terminal_failure: false,
                    status: "unconfigured".to_string(),
                    message: "Missing Stripe secret key".to_string(),
                    ref_id: None,
                    raw: Value::Null,
                });
            }
            let base = api_base("STRIPE_API_BASE", "https://api.stripe.com");
            let resp = match client::get(format!("{}/v1/checkout/sessions/{}", base, txn_id))
                .token(&secret)
                .accept_json()
                .timeout(20.seconds())
                .await
            {
                Ok(r) => r,
                Err(e) => {
                    return Ok(GatewayOpResult {
                        ok: false,
                        terminal_failure: false,
                        status: "network_error".to_string(),
                        message: e.to_string(),
                        ref_id: None,
                        raw: Value::Null,
                    });
                }
            };
            let raw = resp.json::<Value>().unwrap_or(Value::Null);
            let paid = field_str(&raw, "payment_status").as_deref() == Some("paid");
            let expected_minor = stripe_minor_units(tx.amount, tx.currency.as_deref().unwrap_or("USD")) as f64;
            let ok = resp.successful() && paid && amount_ok_strict(field_i64(&raw, "amount_total"), expected_minor);
            let terminal = field_str(&raw, "status").as_deref() == Some("expired");
            Ok(GatewayOpResult {
                ok,
                terminal_failure: terminal,
                status: field_text(&raw, "payment_status"),
                message: String::new(),
                ref_id: if ok { field_str(&raw, "payment_intent").or(Some(txn_id)) } else { None },
                raw,
            })
        }
        "paypal" => {
            let base = paypal_base(&info);
            let Some(access) = paypal_access_token(&base, &info).await else {
                return Ok(GatewayOpResult {
                    ok: false,
                    terminal_failure: false,
                    status: "auth_error".to_string(),
                    message: "PayPal auth failed".to_string(),
                    ref_id: None,
                    raw: Value::Null,
                });
            };
            let resp = match client::get(format!("{}/v2/checkout/orders/{}", base, txn_id))
                .token(&access)
                .accept_json()
                .timeout(20.seconds())
                .await
            {
                Ok(r) => r,
                Err(e) => {
                    return Ok(GatewayOpResult {
                        ok: false,
                        terminal_failure: false,
                        status: "network_error".to_string(),
                        message: e.to_string(),
                        ref_id: None,
                        raw: Value::Null,
                    });
                }
            };
            let raw = resp.json::<Value>().unwrap_or(Value::Null);
            let st = field_text(&raw, "status");
            let ok = resp.successful()
                && st == "COMPLETED"
                && amount_ok_f64(paypal_captured_amount(&raw), tx.amount);
            let terminal = st == "VOIDED";
            Ok(GatewayOpResult {
                ok,
                terminal_failure: terminal,
                status: st,
                message: String::new(),
                ref_id: if ok { Some(txn_id) } else { None },
                raw,
            })
        }
        "iyzico" => {
            let api_key = info_str(&info, "api_key");
            let secret_key = info_str(&info, "secret_key");
            if api_key.is_empty() || secret_key.is_empty() {
                return Ok(GatewayOpResult {
                    ok: false,
                    terminal_failure: false,
                    status: "unconfigured".to_string(),
                    message: "Missing Iyzico credentials".to_string(),
                    ref_id: None,
                    raw: Value::Null,
                });
            }
            let uri_path = "/payment/iyzipos/checkoutform/auth/ecom/detail";
            let body = json!({
                "locale": "en",
                "conversationId": tx.order_id.clone().unwrap_or_default(),
                "token": txn_id,
            });
            let body_str = serde_json::to_string(&body).unwrap_or_else(|_| "{}".to_string());
            let (auth, rnd) = iyzico_auth_headers(&api_key, &secret_key, uri_path, &body_str);
            let base = iyzico_base(&info);
            let resp = match client::post(format!("{}{}", base, uri_path))
                .header("Authorization", &auth)
                .header("x-iyzi-rnd", &rnd)
                .accept_json()
                .timeout(20.seconds())
                .body(body_str.into_bytes(), "application/json")
                .await
            {
                Ok(r) => r,
                Err(e) => {
                    return Ok(GatewayOpResult {
                        ok: false,
                        terminal_failure: false,
                        status: "network_error".to_string(),
                        message: e.to_string(),
                        ref_id: None,
                        raw: Value::Null,
                    });
                }
            };
            let raw = resp.json::<Value>().unwrap_or(Value::Null);
            let pay_st = field_text(&raw, "paymentStatus");
            let paid_price = raw.get("paidPrice").and_then(|v| {
                v.as_f64()
                    .or_else(|| val_str(v).and_then(|s| s.trim().parse::<f64>().ok()))
            });
            let ok = resp.successful()
                && field_str(&raw, "status").as_deref() == Some("success")
                && pay_st == "SUCCESS"
                && amount_ok_f64(paid_price, tx.amount);
            let terminal = pay_st == "FAILURE";
            Ok(GatewayOpResult {
                ok,
                terminal_failure: terminal,
                status: pay_st,
                message: field_text(&raw, "errorMessage"),
                ref_id: if ok { field_str(&raw, "paymentId").or(Some(txn_id)) } else { None },
                raw,
            })
        }
        other => Ok(GatewayOpResult {
            ok: false,
            terminal_failure: false,
            status: "unsupported".to_string(),
            message: format!("Inquiry not supported for {}", other),
            ref_id: None,
            raw: Value::Null,
        }),
    }
}

#[allow(dead_code)]
pub(crate) async fn refund(tx: &TxRow, reason: &str) -> laravel::Result<GatewayOpResult> {
    let (keyword, info) = gateway_keyword_for_tx(tx).await?;
    let txn_id = tx.transaction_id.clone().unwrap_or_default();
    match keyword.as_str() {
        "zarinpal" => {
            let merchant = info_str(&info, "merchant_id");
            let (api, _) = zarinpal_bases(&info);
            let resp = match client::post(format!("{}/pg/v4/payment/reverse.json", api))
                .accept_json()
                .timeout(20.seconds())
                .json(&json!({"merchant_id": merchant, "authority": txn_id}))
                .await
            {
                Ok(r) => r,
                Err(e) => {
                    return Ok(GatewayOpResult {
                        ok: false,
                        terminal_failure: false,
                        status: "network_error".to_string(),
                        message: e.to_string(),
                        ref_id: None,
                        raw: Value::Null,
                    });
                }
            };
            let raw = resp.json::<Value>().unwrap_or(Value::Null);
            let code = raw.get("data").and_then(|d| field_i64(d, "code"));
            let ok = code == Some(100);
            Ok(GatewayOpResult {
                ok,
                terminal_failure: !ok,
                status: format!("code_{}", code.unwrap_or(0)),
                message: if ok { "Reversed".to_string() } else { "Reverse failed".to_string() },
                ref_id: Some(txn_id),
                raw,
            })
        }
        "zibal" => {
            let merchant = if sandbox_on(&info) {
                "zibal".to_string()
            } else {
                info_str(&info, "merchant_id")
            };
            let base = api_base("ZIBAL_API_BASE", "https://gateway.zibal.ir");
            let resp = match client::post(format!("{}/v1/refund", base))
                .accept_json()
                .timeout(20.seconds())
                .json(&json!({"merchant": merchant, "trackId": txn_id, "description": reason}))
                .await
            {
                Ok(r) => r,
                Err(e) => {
                    return Ok(GatewayOpResult {
                        ok: false,
                        terminal_failure: false,
                        status: "network_error".to_string(),
                        message: e.to_string(),
                        ref_id: None,
                        raw: Value::Null,
                    });
                }
            };
            let raw = resp.json::<Value>().unwrap_or(Value::Null);
            let ok = field_i64(&raw, "result") == Some(100);
            Ok(GatewayOpResult {
                ok,
                terminal_failure: !ok,
                status: field_text(&raw, "result"),
                message: field_text(&raw, "message"),
                ref_id: Some(txn_id),
                raw,
            })
        }
        "mellat" => {
            let terminal_id = info_str(&info, "terminal_id");
            let username = info_str(&info, "username");
            let password = info_str(&info, "password");
            let inner = format!(
                "<inter:bpReversalRequest><terminalId>{}</terminalId><userName>{}</userName><userPassword>{}</userPassword><orderId>{}</orderId><saleOrderId>{}</saleOrderId><saleReferenceId>{}</saleReferenceId></inter:bpReversalRequest>",
                xml_escape(&terminal_id),
                xml_escape(&username),
                xml_escape(&password),
                xml_escape(tx.order_id.as_deref().unwrap_or("")),
                tx.sale_order_id.unwrap_or(0),
                tx.sale_reference_id.unwrap_or(0),
            );
            let env = format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?><soapenv:Envelope xmlns:soapenv=\"http://schemas.xmlsoap.org/soap/envelope/\" xmlns:inter=\"http://interfaces.core.sw.bps.com/\"><soapenv:Header/><soapenv:Body>{}</soapenv:Body></soapenv:Envelope>",
                inner
            );
            let (api, _) = mellat_bases();
            match mellat_soap(&api, "bpReversalRequest", &env).await {
                Ok(text) => {
                    let code = xml_tag_value(&text, "bpReversalRequestResult")
                        .and_then(|v| v.split(',').next().map(|s| s.trim().to_string()))
                        .unwrap_or_default();
                    let ok = code == "0" || code == "48";
                    Ok(GatewayOpResult {
                        ok,
                        terminal_failure: !ok,
                        status: code.clone(),
                        message: if ok { "Reversed".to_string() } else { format!("Mellat reversal code {}", code) },
                        ref_id: Some(txn_id),
                        raw: json!({"result": code}),
                    })
                }
                Err(_) => Ok(GatewayOpResult {
                    ok: false,
                    terminal_failure: false,
                    status: "network_error".to_string(),
                    message: "Mellat SOAP error".to_string(),
                    ref_id: None,
                    raw: Value::Null,
                }),
            }
        }
        "stripe" => {
            let secret = stripe_secret_key(&info);
            let base = api_base("STRIPE_API_BASE", "https://api.stripe.com");
            let resp = match client::post(format!("{}/v1/refunds", base))
                .token(&secret)
                .accept_json()
                .timeout(20.seconds())
                .form(json!({"payment_intent": txn_id}))
                .await
            {
                Ok(r) => r,
                Err(e) => {
                    return Ok(GatewayOpResult {
                        ok: false,
                        terminal_failure: false,
                        status: "network_error".to_string(),
                        message: e.to_string(),
                        ref_id: None,
                        raw: Value::Null,
                    });
                }
            };
            let raw = resp.json::<Value>().unwrap_or(Value::Null);
            let ok = resp.successful() && field_str(&raw, "status").as_deref() == Some("succeeded");
            Ok(GatewayOpResult {
                ok,
                terminal_failure: !ok,
                status: field_text(&raw, "status"),
                message: String::new(),
                ref_id: field_str(&raw, "id"),
                raw,
            })
        }
        other => Ok(GatewayOpResult {
            ok: false,
            terminal_failure: false,
            status: "unsupported".to_string(),
            message: format!("Refund not supported for {}", other),
            ref_id: None,
            raw: Value::Null,
        }),
    }
}

pub(crate) async fn reconcile_pending_transactions() -> laravel::Result<ReconcileReport> {
    let pending = db::query!(
        "SELECT id, user_id, gateway_id, CAST(amount AS DOUBLE) AS amount, CAST(currency AS CHAR) AS currency, \
                CAST(transaction_id AS CHAR) AS transaction_id, CAST(order_id AS CHAR) AS order_id, \
                sale_order_id, sale_reference_id, CAST(status AS CHAR) AS status, CAST(payload AS CHAR) AS payload \
         FROM transactions \
         WHERE status = 'pending' AND payload IS NOT NULL AND created_at < DATE_SUB(NOW(), INTERVAL 2 MINUTE) \
         ORDER BY id ASC LIMIT 50"
    )
    .select_as::<TxRow>()
    .await?;

    let mut report = ReconcileReport {
        checked: pending.len(),
        approved: 0,
        rejected: 0,
        errors: Vec::new(),
    };

    for row in pending {
        let Some(ident) = row.transaction_id.as_deref().filter(|s| !s.is_empty()) else {
            continue;
        };
        let res = match inquiry(&row).await {
            Ok(r) => r,
            Err(e) => {
                report.errors.push(format!("tx #{}: {}", row.id, e));
                continue;
            }
        };
        if res.ok {
            if let Ok(TxLock::Ready(locked)) = lock_transaction(ident, row.gateway_id).await {
                let ref_id = res.ref_id.as_deref().unwrap_or(ident);
                mark_success(locked.id, Some(ref_id)).await?;
                let details = serde_json::to_string(&res.raw).unwrap_or_else(|_| "{}".to_string());
                match grant_purchase_core(&locked, details).await {
                    Ok(GrantOutcome::Granted { invoice, .. }) => {
                        dispatch_invoice_email(&invoice).await;
                        report.approved += 1;
                    }
                    Ok(GrantOutcome::MissingPayload) => {
                        report.errors.push(format!("tx #{}: missing payload after inquiry", locked.id));
                    }
                    Err(e) => {
                        report.errors.push(format!("tx #{} grant: {}", locked.id, e));
                    }
                }
            }
        } else if res.terminal_failure {
            if let Ok(TxLock::Ready(locked)) = lock_transaction(ident, row.gateway_id).await {
                mark_failed(locked.id).await?;
                report.rejected += 1;
            }
        }
    }

    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amount_ok_strict_rejects_none_and_mismatch() {
        assert!(!amount_ok_strict(None, 1000.0));
        assert!(!amount_ok_strict(Some(999), 1000.0));
        assert!(amount_ok_strict(Some(1000), 1000.0));
        assert!(amount_ok_strict(Some(1000), 999.6));
        assert!(!amount_ok_f64(None, 29.99));
        assert!(amount_ok_f64(Some(29.99), 29.99));
        assert!(!amount_ok_f64(Some(29.00), 29.99));
    }

    #[test]
    fn verify_stripe_signature_accepts_valid_and_rejects_invalid_or_expired() {
        let secret = "whsec_test_secret_123";
        let body = br#"{"id":"evt_1","type":"checkout.session.completed"}"#;
        let ts = 1_700_000_000_i64;
        let mut signed = format!("{}.", ts).into_bytes();
        signed.extend_from_slice(body);
        let sig = hex_lower(&hmac_sha256(secret.as_bytes(), &signed));
        let header = format!("t={},v1={}", ts, sig);

        assert!(verify_stripe_signature(body, &header, secret, ts + 60));
        assert!(!verify_stripe_signature(body, &header, secret, ts + 301));
        assert!(!verify_stripe_signature(body, &header, "wrong_secret", ts + 60));
        assert!(!verify_stripe_signature(body, "t=1700000000,v1=deadbeef", secret, ts + 60));
        assert!(!verify_stripe_signature(body, "", secret, ts + 60));
    }
}
