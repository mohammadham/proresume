//! SMTP mailer mirroring `MegaMailer` of the PHP reference:
//! account verification, membership invoice (with PDF attachment) and the
//! contact form message.
//!
//! The SMTP settings come from `basic_extendeds` (host, port, encryption,
//! username, password, from_mail, from_name, to_mail), like PHPMailer in PHP.
//! Supported encryption modes: "" (plain), "tls"/"starttls" (STARTTLS) and
//! "ssl"/"smtps" (implicit TLS).

use std::sync::Arc;
use std::time::Duration;

use laravel::db;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_rustls::rustls::pki_types::ServerName;
use tokio_rustls::rustls::{ClientConfig, RootCertStore};
use tokio_rustls::TlsConnector;

// ---------------------------------------------------------------------------
// Public data types
// ---------------------------------------------------------------------------

pub struct Attachment {
    pub filename: String,
    pub content_type: String,
    pub bytes: Vec<u8>,
}

pub struct InvoiceMail<'a> {
    pub language_id: i64,
    pub template_type: &'a str,
    pub first_name: &'a str,
    pub last_name: &'a str,
    pub username: &'a str,
    pub email: &'a str,
    pub phone: &'a str,
    pub package_title: &'a str,
    pub package_price: f64,
    pub amount: f64,
    pub payment_method: &'a str,
    pub start_date: Option<&'a str>,
    pub expire_date: Option<&'a str>,
    pub currency: &'a str,
    pub currency_position: &'a str,
    pub website_title: &'a str,
    pub order_id: &'a str,
}

#[derive(Debug, Clone, db::FromRow)]
struct SmtpConfig {
    is_smtp: i64,
    host: Option<String>,
    port: Option<String>,
    encryption: Option<String>,
    username: Option<String>,
    password: Option<String>,
    from_mail: Option<String>,
    from_name: Option<String>,
    to_mail: Option<String>,
}

struct MailMessage {
    to: String,
    to_name: String,
    subject: String,
    html: String,
    reply_to: Option<String>,
    attachments: Vec<Attachment>,
}

// ---------------------------------------------------------------------------
// Settings and templates
// ---------------------------------------------------------------------------

async fn load_smtp_config(language_id: i64) -> Result<SmtpConfig, String> {
    let row = if language_id > 0 {
        db::query!(
            "SELECT is_smtp, CAST(smtp_host AS CHAR) AS host, CAST(smtp_port AS CHAR) AS port, CAST(encryption AS CHAR) AS encryption, CAST(smtp_username AS CHAR) AS username, CAST(smtp_password AS CHAR) AS password, CAST(from_mail AS CHAR) AS from_mail, CAST(from_name AS CHAR) AS from_name, CAST(to_mail AS CHAR) AS to_mail FROM basic_extendeds WHERE language_id = {language_id} LIMIT 1"
        )
        .select_one_as::<SmtpConfig>()
        .await
        .map_err(|e| e.to_string())?
    } else {
        None
    };
    let row = match row {
        Some(r) => Some(r),
        None => db::query!(
            "SELECT is_smtp, CAST(smtp_host AS CHAR) AS host, CAST(smtp_port AS CHAR) AS port, CAST(encryption AS CHAR) AS encryption, CAST(smtp_username AS CHAR) AS username, CAST(smtp_password AS CHAR) AS password, CAST(from_mail AS CHAR) AS from_mail, CAST(from_name AS CHAR) AS from_name, CAST(to_mail AS CHAR) AS to_mail FROM basic_extendeds ORDER BY id ASC LIMIT 1"
        )
        .select_one_as::<SmtpConfig>()
        .await
        .map_err(|e| e.to_string())?,
    };
    row.ok_or_else(|| "SMTP settings not found".to_string())
}

async fn load_template(template_type: &str) -> Result<(String, String), String> {
    #[derive(db::FromRow)]
    struct TemplateRow {
        subject: Option<String>,
        body: Option<String>,
    }
    let row = db::query!(
        "SELECT CAST(email_subject AS CHAR) AS subject, CAST(email_body AS CHAR) AS body FROM email_templates WHERE email_type = {template_type} LIMIT 1"
    )
    .select_one_as::<TemplateRow>()
    .await
    .map_err(|e| e.to_string())?;
    let row = row.ok_or_else(|| format!("Email template '{}' not found", template_type))?;
    Ok((row.subject.unwrap_or_default(), row.body.unwrap_or_default()))
}

fn is_safe_pre_rendered_link(key: &str, value: &str) -> bool {
    if !matches!(key, "verification_link" | "password_reset_link") {
        return false;
    }
    let trimmed = value.trim();
    let lower = trimmed.to_ascii_lowercase();
    (lower.starts_with("<a href='http://")
        || lower.starts_with("<a href='https://")
        || lower.starts_with("<a href=\"http://")
        || lower.starts_with("<a href=\"https://")
        || lower.starts_with("<a href='/")
        || lower.starts_with("<a href=\"/"))
        && lower.ends_with("</a>")
        && !lower.contains("<script")
        && !lower.contains("javascript:")
        && !lower.contains("onerror=")
        && !lower.contains("onload=")
        && !lower.contains("onclick=")
}

fn apply_vars(mut body: String, vars: &[(&str, &str)]) -> String {
    for (key, value) in vars {
        let replacement = if is_safe_pre_rendered_link(key, value) {
            (*value).to_string()
        } else {
            html_escape(value)
        };
        body = body.replace(&format!("{{{}}}", key), &replacement);
    }
    body
}

// ---------------------------------------------------------------------------
// Public senders
// ---------------------------------------------------------------------------

/// Send an email built from `email_templates` (replaces `{placeholder}`s).
pub async fn send_template_email(
    language_id: i64,
    template_type: &str,
    to: &str,
    to_name: &str,
    vars: &[(&str, &str)],
    attachment: Option<Attachment>,
) -> Result<(), String> {
    if to.trim().is_empty() {
        return Err("Recipient address is empty".to_string());
    }
    let (subject, body) = load_template(template_type).await?;
    let body = apply_vars(body, vars);
    let config = load_smtp_config(language_id).await?;
    let message = MailMessage {
        to: to.to_string(),
        to_name: to_name.to_string(),
        subject,
        html: body,
        reply_to: None,
        attachments: attachment.into_iter().collect(),
    };
    send_mail(&config, &message).await
}

/// Account verification link email (MegaMailer `email_verification`).
pub async fn send_verification_email(
    language_id: i64,
    site_url: &str,
    mode: &str,
    to: &str,
    first_name: &str,
    token: &str,
    website_title: &str,
) -> Result<(), String> {
    let base = site_url.trim_end_matches('/');
    let mode = if mode.trim().is_empty() { "online" } else { mode.trim() };
    let link = format!(
        "<a href='{}/register/mode/{}/verify/{}'><button type=\"button\" class=\"btn btn-primary\">Click Here</button></a>",
        html_escape(base),
        html_escape(mode),
        html_escape(token)
    );
    send_template_email(
        language_id,
        "email_verification",
        to,
        first_name,
        &[
            ("customer_name", first_name),
            ("verification_link", link.as_str()),
            ("website_title", website_title),
        ],
        None,
    )
    .await
}

/// Contact form message sent to the site `to_mail` (FrontendController@adminContactMessage).
pub async fn send_contact_message(
    language_id: i64,
    sender_name: &str,
    sender_email: &str,
    subject: &str,
    message: &str,
) -> Result<(), String> {
    let config = load_smtp_config(language_id).await?;
    let to = config.to_mail.clone().unwrap_or_default();
    if to.trim().is_empty() {
        return Err("Contact recipient (to_mail) is not configured".to_string());
    }
    let html = format!(
        "<p><strong>From:</strong> {} &lt;{}&gt;</p><p>{}</p>",
        html_escape(sender_name),
        html_escape(sender_email),
        html_escape(message).replace('\n', "<br>")
    );
    let mail = MailMessage {
        to,
        to_name: String::new(),
        subject: subject.to_string(),
        html,
        reply_to: Some(sender_email.to_string()),
        attachments: Vec::new(),
    };
    send_mail(&config, &mail).await
}

/// Password reset link email (`POST /password/email`).
pub async fn send_password_reset_email(
    language_id: i64,
    to: &str,
    reset_url: &str,
    website_title: &str,
) -> Result<(), String> {
    if to.trim().is_empty() {
        return Err("Recipient address is empty".to_string());
    }
    let config = load_smtp_config(language_id).await?;
    let safe_url = html_escape(reset_url);
    let safe_title = html_escape(website_title);
    let html = format!(
        "<p>Hello,</p><p>You requested a password reset for your {safe_title} account.</p><p><a href=\"{safe_url}\">Reset Password</a></p><p>This link will expire in 60 minutes. If you did not request a password reset, you can safely ignore this email.</p>"
    );
    let mail = MailMessage {
        to: to.to_string(),
        to_name: String::new(),
        subject: format!("{} - Reset Password", website_title),
        html,
        reply_to: None,
        attachments: Vec::new(),
    };
    send_mail(&config, &mail).await
}

/// Subscription expired email (CronJobController@expired).
pub async fn send_subscription_expired_email(
    language_id: i64,
    to: &str,
    username: &str,
    website_title: &str,
) -> Result<(), String> {
    if to.trim().is_empty() {
        return Err("Recipient address is empty".to_string());
    }
    let res = send_template_email(
        language_id,
        "membership_expired",
        to,
        username,
        &[("username", username), ("website_title", website_title)],
        None,
    )
    .await;
    if res.is_ok() {
        return Ok(());
    }
    let config = load_smtp_config(language_id).await?;
    let mail = MailMessage {
        to: to.to_string(),
        to_name: username.to_string(),
        subject: format!("{} - Subscription Expired", website_title),
        html: format!(
            "<p>Hello {},</p><p>Your subscription on {} has expired. Please renew your membership to continue using all features.</p>",
            html_escape(username),
            html_escape(website_title)
        ),
        reply_to: None,
        attachments: Vec::new(),
    };
    send_mail(&config, &mail).await
}

/// Subscription expiration reminder email (CronJobController@expired).
pub async fn send_subscription_reminder_email(
    language_id: i64,
    to: &str,
    username: &str,
    expire_date: &str,
    website_title: &str,
) -> Result<(), String> {
    if to.trim().is_empty() {
        return Err("Recipient address is empty".to_string());
    }
    let res = send_template_email(
        language_id,
        "membership_expiry_reminder",
        to,
        username,
        &[
            ("username", username),
            ("expire_date", expire_date),
            ("website_title", website_title),
        ],
        None,
    )
    .await;
    if res.is_ok() {
        return Ok(());
    }
    let config = load_smtp_config(language_id).await?;
    let mail = MailMessage {
        to: to.to_string(),
        to_name: username.to_string(),
        subject: format!("{} - Subscription Expiry Reminder", website_title),
        html: format!(
            "<p>Hello {},</p><p>Your subscription on {} will expire on <strong>{}</strong>. Please renew before expiration to avoid interruption.</p>",
            html_escape(username),
            html_escape(website_title),
            html_escape(expire_date)
        ),
        reply_to: None,
        attachments: Vec::new(),
    };
    send_mail(&config, &mail).await
}

/// Membership confirmation + invoice PDF email.
pub async fn send_invoice_email(d: &InvoiceMail<'_>) -> Result<(), String> {
    let package_price = package_price_text(d.package_price, d.currency, d.currency_position);
    let activation = format_date_long(d.start_date);
    let expire = format_date_long(d.expire_date);
    let pdf = build_invoice_pdf(d);
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../public/assets/front/invoices");
    let filename = format!("{}.pdf", laravel::str::random(13));
    let file_path = dir.join(&filename);
    let written = tokio::fs::create_dir_all(&dir)
        .await
        .and_then(|_| std::fs::write(&file_path, &pdf).map_err(std::io::Error::other));
    if let Err(e) = written {
        return Err(format!("Could not write invoice file: {}", e));
    }
    let result = send_template_email(
        d.language_id,
        d.template_type,
        d.email,
        d.first_name,
        &[
            ("username", d.username),
            ("package_title", d.package_title),
            ("package_price", package_price.as_str()),
            ("activation_date", activation.as_str()),
            ("expire_date", expire.as_str()),
            ("website_title", d.website_title),
        ],
        Some(Attachment {
            filename: filename.clone(),
            content_type: "application/pdf".to_string(),
            bytes: pdf,
        }),
    )
    .await;
    let _ = tokio::fs::remove_file(&file_path).await;
    result
}

// ---------------------------------------------------------------------------
// SMTP client
// ---------------------------------------------------------------------------

async fn send_mail(config: &SmtpConfig, message: &MailMessage) -> Result<(), String> {
    if config.is_smtp != 1 {
        return Err("SMTP is not enabled in the site settings".to_string());
    }
    let host = config
        .host
        .clone()
        .unwrap_or_default()
        .trim()
        .to_string();
    let port: u16 = config
        .port
        .clone()
        .unwrap_or_default()
        .trim()
        .parse()
        .map_err(|_| "Invalid SMTP port".to_string())?;
    if host.is_empty() {
        return Err("SMTP host is not configured".to_string());
    }
    let raw_from_mail = config.from_mail.clone().unwrap_or_default();
    let from_mail = sanitize_smtp_addr(&raw_from_mail);
    if from_mail.is_empty() || raw_from_mail.trim() != from_mail {
        return Err("SMTP from_mail is missing or invalid".to_string());
    }
    let raw_to_mail = message.to.trim();
    let to_addr = sanitize_smtp_addr(raw_to_mail);
    if to_addr.is_empty() || raw_to_mail != to_addr {
        return Err("Recipient address is missing or invalid".to_string());
    }
    let date = db::query!("SELECT DATE_FORMAT(UTC_TIMESTAMP(), '%a, %d %b %Y %H:%i:%s +0000') AS d")
        .scalar::<String>()
        .await
        .ok()
        .flatten()
        .unwrap_or_else(|| "Thu, 01 Jan 2026 00:00:00 +0000".to_string());
    let raw = build_message(config, &from_mail, message, &date);

    let encryption = config
        .encryption
        .clone()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let implicit_tls = matches!(encryption.as_str(), "ssl" | "smtps");
    let starttls = matches!(encryption.as_str(), "tls" | "starttls");

    let fut = async {
        if implicit_tls {
            let tls = connect_tls(&host, port).await?;
            let mut io = SmtpIo::new(tls);
            expect_code(&io.read_response().await?, &["220"])?;
            expect_code(&io.cmd(&format!("EHLO {}", ehlo_name())).await?, &["250"])?;
            auth_and_send(&mut io, config, &from_mail, &to_addr, &raw).await
        } else {
            let tcp = TcpStream::connect((host.as_str(), port))
                .await
                .map_err(|e| format!("SMTP connection failed: {}", e))?;
            let mut io = SmtpIo::new(tcp);
            expect_code(&io.read_response().await?, &["220"])?;
            expect_code(&io.cmd(&format!("EHLO {}", ehlo_name())).await?, &["250"])?;
            if starttls {
                expect_code(&io.cmd("STARTTLS").await?, &["220"])?;
                let tcp = io.into_inner();
                let connector = tls_connector()?;
                let name = ServerName::try_from(host.clone())
                    .map_err(|_| "Invalid SMTP host name".to_string())?;
                let tls = connector
                    .connect(name, tcp)
                    .await
                    .map_err(|e| format!("SMTP TLS handshake failed: {}", e))?;
                let mut io2 = SmtpIo::new(tls);
                expect_code(&io2.cmd(&format!("EHLO {}", ehlo_name())).await?, &["250"])?;
                auth_and_send(&mut io2, config, &from_mail, &to_addr, &raw).await
            } else {
                auth_and_send(&mut io, config, &from_mail, &to_addr, &raw).await
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(30), fut)
        .await
        .map_err(|_| "SMTP request timed out".to_string())?
}

fn ehlo_name() -> &'static str {
    "localhost"
}

fn tls_connector() -> Result<TlsConnector, String> {
    let provider = tokio_rustls::rustls::crypto::aws_lc_rs::default_provider();
    let _ = provider.clone().install_default();
    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let config = ClientConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("TLS configuration failed: {}", e))?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(TlsConnector::from(Arc::new(config)))
}

async fn connect_tls(
    host: &str,
    port: u16,
) -> Result<tokio_rustls::client::TlsStream<TcpStream>, String> {
    let tcp = TcpStream::connect((host, port))
        .await
        .map_err(|e| format!("SMTP connection failed: {}", e))?;
    let connector = tls_connector()?;
    let name = ServerName::try_from(host.to_string())
        .map_err(|_| "Invalid SMTP host name".to_string())?;
    connector
        .connect(name, tcp)
        .await
        .map_err(|e| format!("SMTP TLS handshake failed: {}", e))
}

async fn auth_and_send<S: AsyncRead + AsyncWrite + Unpin>(
    io: &mut SmtpIo<S>,
    config: &SmtpConfig,
    from_mail: &str,
    to_addr: &str,
    raw: &str,
) -> Result<(), String> {
    let username = config.username.clone().unwrap_or_default().trim().to_string();
    let password = config.password.clone().unwrap_or_default();
    if !username.is_empty() {
        expect_code(&io.cmd("AUTH LOGIN").await?, &["334"])?;
        expect_code(&io.cmd(&base64_encode(username.as_bytes())).await?, &["334"])?;
        expect_code(&io.cmd(&base64_encode(password.as_bytes())).await?, &["235"])?;
    }
    expect_code(&io.cmd(&format!("MAIL FROM:<{}>", from_mail)).await?, &["250"])?;
    expect_code(&io.cmd(&format!("RCPT TO:<{}>", to_addr)).await?, &["250", "251"])?;
    expect_code(&io.cmd("DATA").await?, &["354"])?;
    io.stream
        .write_all(raw.as_bytes())
        .await
        .map_err(|e| format!("SMTP write failed: {}", e))?;
    io.stream
        .write_all(b"\r\n.\r\n")
        .await
        .map_err(|e| format!("SMTP write failed: {}", e))?;
    io.stream
        .flush()
        .await
        .map_err(|e| format!("SMTP write failed: {}", e))?;
    expect_code(&io.read_response().await?, &["250"])?;
    let _ = io.cmd("QUIT").await;
    Ok(())
}

struct SmtpIo<S> {
    stream: S,
    buf: Vec<u8>,
}

impl<S: AsyncRead + AsyncWrite + Unpin> SmtpIo<S> {
    fn new(stream: S) -> Self {
        Self { stream, buf: Vec::new() }
    }

    fn into_inner(self) -> S {
        self.stream
    }

    async fn read_line(&mut self) -> Result<String, String> {
        loop {
            if let Some(pos) = self.buf.iter().position(|&b| b == b'\n') {
                let line: Vec<u8> = self.buf.drain(..=pos).collect();
                return Ok(String::from_utf8_lossy(&line)
                    .trim_end_matches(['\r', '\n'])
                    .to_string());
            }
            let mut tmp = [0u8; 2048];
            let n = self
                .stream
                .read(&mut tmp)
                .await
                .map_err(|e| format!("SMTP read failed: {}", e))?;
            if n == 0 {
                return Err("SMTP connection closed".to_string());
            }
            self.buf.extend_from_slice(&tmp[..n]);
        }
    }

    async fn read_response(&mut self) -> Result<String, String> {
        let mut out = String::new();
        loop {
            let line = self.read_line().await?;
            let more = line.as_bytes().get(3) == Some(&b'-');
            out.push_str(&line);
            out.push('\n');
            if !more {
                break;
            }
        }
        Ok(out)
    }

    async fn cmd(&mut self, command: &str) -> Result<String, String> {
        self.stream
            .write_all(command.as_bytes())
            .await
            .map_err(|e| format!("SMTP write failed: {}", e))?;
        self.stream
            .write_all(b"\r\n")
            .await
            .map_err(|e| format!("SMTP write failed: {}", e))?;
        self.stream
            .flush()
            .await
            .map_err(|e| format!("SMTP write failed: {}", e))?;
        self.read_response().await
    }
}

fn expect_code(response: &str, codes: &[&str]) -> Result<(), String> {
    let code = response.get(0..3).unwrap_or("");
    if codes.contains(&code) {
        Ok(())
    } else {
        Err(format!("SMTP error: {}", response.trim()))
    }
}

// ---------------------------------------------------------------------------
// MIME message building
// ---------------------------------------------------------------------------

/// Strip CR, LF, NUL, and ASCII control characters from header values.
pub fn sanitize_header_value(value: &str) -> String {
    value
        .chars()
        .map(|c| {
            if c == '\r' || c == '\n' || c == '\0' || c.is_ascii_control() {
                ' '
            } else {
                c
            }
        })
        .collect::<String>()
        .trim()
        .to_string()
}

/// Strip CR, LF, NUL, `<`, `>`, whitespace, and ASCII control characters from SMTP addresses.
pub fn sanitize_smtp_addr(value: &str) -> String {
    value
        .chars()
        .filter(|c| !c.is_whitespace() && !c.is_ascii_control() && !matches!(c, '<' | '>' | ',' | ';'))
        .collect()
}

fn sanitize_line(value: &str) -> String {
    sanitize_header_value(value)
}

fn encode_word(value: &str) -> String {
    let clean = sanitize_header_value(value);
    if clean.is_ascii() {
        clean
    } else {
        format!("=?UTF-8?B?{}?=", base64_encode(clean.as_bytes()))
    }
}

fn mailbox(name: &str, address: &str) -> String {
    let addr = sanitize_smtp_addr(address);
    let name = sanitize_header_value(name).replace(['<', '>'], "");
    if name.is_empty() {
        format!("<{}>", addr)
    } else if name.is_ascii() {
        format!("\"{}\" <{}>", name.replace('"', "'"), addr)
    } else {
        format!("{} <{}>", encode_word(&name), addr)
    }
}

fn build_message(config: &SmtpConfig, from_mail: &str, m: &MailMessage, date: &str) -> String {
    let from_mail_safe = sanitize_smtp_addr(from_mail);
    let from_name = sanitize_header_value(config.from_name.as_deref().unwrap_or(""));
    let domain = from_mail_safe
        .split('@')
        .nth(1)
        .filter(|d| !d.is_empty())
        .unwrap_or("localhost");
    let mut out = String::new();
    out.push_str(&format!("From: {}\r\n", mailbox(&from_name, &from_mail_safe)));
    out.push_str(&format!("To: {}\r\n", mailbox(&m.to_name, &m.to)));
    if let Some(reply) = &m.reply_to {
        let reply_safe = sanitize_smtp_addr(reply);
        if !reply_safe.is_empty() && reply_safe.contains('@') {
            out.push_str(&format!("Reply-To: <{}>\r\n", reply_safe));
        }
    }
    out.push_str(&format!("Subject: {}\r\n", encode_word(&m.subject)));
    out.push_str(&format!("Date: {}\r\n", date));
    out.push_str(&format!(
        "Message-ID: <{}@{}>\r\n",
        laravel::str::random(24).to_lowercase(),
        domain
    ));
    out.push_str("MIME-Version: 1.0\r\n");
    let boundary = format!("=_proresume_{}", laravel::str::random(24));
    if m.attachments.is_empty() {
        out.push_str("Content-Type: text/html; charset=UTF-8\r\n");
        out.push_str("Content-Transfer-Encoding: base64\r\n\r\n");
        out.push_str(&base64_wrapped(m.html.as_bytes()));
        out.push_str("\r\n");
    } else {
        out.push_str(&format!(
            "Content-Type: multipart/mixed; boundary=\"{}\"\r\n\r\n",
            boundary
        ));
        out.push_str(&format!("--{}\r\n", boundary));
        out.push_str("Content-Type: text/html; charset=UTF-8\r\n");
        out.push_str("Content-Transfer-Encoding: base64\r\n\r\n");
        out.push_str(&base64_wrapped(m.html.as_bytes()));
        out.push_str("\r\n");
        for a in &m.attachments {
            let safe_name = sanitize_line(&a.filename).replace('"', "");
            out.push_str(&format!("--{}\r\n", boundary));
            out.push_str(&format!(
                "Content-Type: {}; name=\"{}\"\r\n",
                a.content_type, safe_name
            ));
            out.push_str("Content-Transfer-Encoding: base64\r\n");
            out.push_str(&format!(
                "Content-Disposition: attachment; filename=\"{}\"\r\n\r\n",
                safe_name
            ));
            out.push_str(&base64_wrapped(&a.bytes));
            out.push_str("\r\n");
        }
        out.push_str(&format!("--{}--\r\n", boundary));
    }
    dot_stuff(&out)
}

fn dot_stuff(message: &str) -> String {
    let mut out = String::with_capacity(message.len() + 16);
    for line in message.split("\r\n") {
        if line.starts_with('.') {
            out.push('.');
        }
        out.push_str(line);
        out.push_str("\r\n");
    }
    // The final CRLF is the terminator before the SMTP "." line.
    out
}

// ---------------------------------------------------------------------------
// Base64 (RFC 2045, 76-char lines) and small helpers
// ---------------------------------------------------------------------------

fn base64_encode(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn base64_wrapped(data: &[u8]) -> String {
    let encoded = base64_encode(data);
    encoded
        .as_bytes()
        .chunks(76)
        .map(|c| String::from_utf8_lossy(c).to_string())
        .collect::<Vec<_>>()
        .join("\r\n")
}

fn html_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn format_price(value: f64) -> String {
    if (value.fract()).abs() < 0.0001 {
        format!("{}", value.round() as i64)
    } else {
        format!("{:.2}", value)
    }
}

fn package_price_text(price: f64, currency: &str, position: &str) -> String {
    let number = format_price(price);
    if position.eq_ignore_ascii_case("left") {
        format!("{} {}", currency, number)
    } else {
        format!("{} {}", number, currency)
    }
}

/// `Carbon::parse($date)->toFormattedDateString()` for a `Y-m-d` date.
fn format_date_long(date: Option<&str>) -> String {
    let Some(raw) = date else {
        return String::new();
    };
    let parts: Vec<&str> = raw.trim().split('-').collect();
    if parts.len() != 3 {
        return raw.to_string();
    }
    let year = parts[0];
    if year == "9999" {
        return "Lifetime".to_string();
    }
    let month: u32 = parts[1].parse().unwrap_or(0);
    let day: u32 = parts[2].parse().unwrap_or(0);
    let months = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let name = months
        .get(month.saturating_sub(1) as usize)
        .copied()
        .unwrap_or("");
    format!("{} {}, {}", name, day, year)
}

// ---------------------------------------------------------------------------
// Minimal PDF invoice (one page, Helvetica, ASCII text like the PHP invoice)
// ---------------------------------------------------------------------------

fn pdf_escape(value: &str) -> String {
    let mut out = String::new();
    for ch in value.chars() {
        let safe = if ch.is_ascii_graphic() || ch == ' ' {
            ch
        } else if ch.is_whitespace() {
            ' '
        } else {
            '?'
        };
        match safe {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            other => out.push(other),
        }
    }
    out
}

fn pdf_line(x: i32, y: i32, size: i32, bold: bool, text: &str) -> String {
    let font = if bold { "/F2" } else { "/F1" };
    format!(
        "BT {} {} Tf {} {} Td ({}) Tj ET\n",
        font,
        size,
        x,
        y,
        pdf_escape(text)
    )
}

fn build_invoice_pdf(d: &InvoiceMail<'_>) -> Vec<u8> {
    let today = format_date_pdf_today();
    let amount_text = if d.amount == 0.0 {
        "Free".to_string()
    } else {
        format_price(d.amount)
    };
    let package_price = package_price_text(d.package_price, d.currency, d.currency_position);
    let expire_text = match d.expire_date {
        Some(raw) if raw.starts_with("9999") => "Lifetime".to_string(),
        Some(raw) => raw.to_string(),
        None => String::new(),
    };
    let full_name = format!("{} {}", d.first_name, d.last_name).trim().to_string();
    let mut c = String::new();
    c.push_str(&pdf_line(50, 790, 22, true, "INVOICE"));
    c.push_str(&pdf_line(50, 760, 11, true, "Bill to:"));
    c.push_str(&pdf_line(50, 742, 11, false, &full_name));
    c.push_str(&pdf_line(50, 724, 10, false, &format!("Username: {}", d.username)));
    c.push_str(&pdf_line(50, 708, 10, false, &format!("Email: {}", d.email)));
    c.push_str(&pdf_line(50, 692, 10, false, &format!("Phone: {}", d.phone)));

    c.push_str(&pdf_line(340, 760, 11, true, "Order Details:"));
    c.push_str(&pdf_line(340, 742, 10, false, &format!("Order ID: #{}", d.order_id)));
    c.push_str(&pdf_line(340, 726, 10, false, &format!("Order Price: {}", amount_text)));
    c.push_str(&pdf_line(
        340,
        710,
        10,
        false,
        &format!("Payment Method: {}", d.payment_method),
    ));
    c.push_str(&pdf_line(340, 694, 10, false, "Payment Status: Completed"));
    c.push_str(&pdf_line(340, 678, 10, false, &format!("Order Date: {}", today)));

    c.push_str(&pdf_line(50, 630, 11, true, "Package Title"));
    c.push_str(&pdf_line(210, 630, 11, true, "Start Date"));
    c.push_str(&pdf_line(300, 630, 11, true, "Expire Date"));
    c.push_str(&pdf_line(390, 630, 11, true, "Currency"));
    c.push_str(&pdf_line(460, 630, 11, true, "Price"));
    c.push_str(&pdf_line(50, 610, 10, false, d.package_title));
    c.push_str(&pdf_line(210, 610, 10, false, d.start_date.unwrap_or("")));
    c.push_str(&pdf_line(300, 610, 10, false, &expire_text));
    c.push_str(&pdf_line(390, 610, 10, false, d.currency));
    c.push_str(&pdf_line(460, 610, 10, false, &amount_text));
    c.push_str(&pdf_line(50, 560, 10, false, &package_price));

    c.push_str(&pdf_line(50, 500, 10, false, "Thanks & Regards,"));
    c.push_str(&pdf_line(50, 484, 11, true, d.website_title));

    let content = c.into_bytes();
    let objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 4 0 R /F2 5 0 R >> >> /Contents 6 0 R >>".to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>".to_vec(),
        {
            let mut stream = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
            stream.extend_from_slice(&content);
            stream.extend_from_slice(b"endstream");
            stream
        },
    ];
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = vec![0usize; objects.len() + 1];
    for (i, obj) in objects.iter().enumerate() {
        offsets[i + 1] = out.len();
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(obj);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for off in &offsets[1..] {
        out.extend_from_slice(format!("{:010} 00000 n \n", off).as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
            objects.len() + 1,
            xref
        )
        .as_bytes(),
    );
    out
}

fn format_date_pdf_today() -> String {
    // Synchronous fallback; the PDF is generated inside an async context where
    // the DB is reachable, but the date format is also fine from local time.
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // Convert days since epoch to a civil date (Howard Hinnant's algorithm).
    let days = (secs / 86_400) as i64;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{:02}/{:02}/{:04}", d, m, year)
}

// ---------------------------------------------------------------------------
// Durable Email Queue (`email_jobs`)
// ---------------------------------------------------------------------------

fn base64_decode(input: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity((input.len() * 3) / 4);
    let mut buf = [0u8; 4];
    let mut idx = 0usize;
    let mut pad = 0usize;
    for b in input.bytes() {
        if b.is_ascii_whitespace() {
            continue;
        }
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => {
                pad += 1;
                0
            }
            _ => return Err("Invalid base64 character".to_string()),
        };
        buf[idx] = val;
        idx += 1;
        if idx == 4 {
            out.push((buf[0] << 2) | (buf[1] >> 4));
            if pad < 2 {
                out.push((buf[1] << 4) | (buf[2] >> 2));
            }
            if pad < 1 {
                out.push((buf[2] << 6) | buf[3]);
            }
            idx = 0;
            pad = 0;
        }
    }
    if idx != 0 {
        return Err("Invalid base64 length".to_string());
    }
    Ok(out)
}

/// Exponential backoff schedule for failed `email_jobs` attempts (`30s, 120s, 600s`).
pub fn retry_backoff_seconds(attempt: i64) -> i64 {
    match attempt {
        ..=1 => 30,
        2 => 120,
        _ => 600,
    }
}

/// Enqueue an email into `email_jobs` (`status='pending'`) so HTTP handlers
/// return immediately without blocking on SMTP network round-trips.
pub async fn enqueue_email(
    language_id: Option<i64>,
    to_email: &str,
    to_name: Option<&str>,
    reply_to: Option<&str>,
    subject: &str,
    body: &str,
    attachment: Option<(&str, &str, &[u8])>,
) -> Result<(), String> {
    let raw_to = to_email.trim();
    let safe_to = sanitize_smtp_addr(raw_to);
    if safe_to.is_empty() || raw_to != safe_to || !safe_to.contains('@') {
        return Err("Invalid recipient email address".to_string());
    }
    let safe_name = to_name
        .map(sanitize_header_value)
        .filter(|s| !s.is_empty());
    let safe_reply = reply_to
        .map(sanitize_smtp_addr)
        .filter(|s| !s.is_empty() && s.contains('@'));
    let safe_subject: String = sanitize_header_value(subject).chars().take(255).collect();
    let (att_name, att_mime, att_b64) = match attachment {
        Some((name, mime, bytes)) => (
            Some(sanitize_header_value(name).chars().take(255).collect::<String>()),
            Some(sanitize_header_value(mime).chars().take(100).collect::<String>()),
            Some(base64_encode(bytes)),
        ),
        None => (None, None, None),
    };
    db::query!(
        "INSERT INTO email_jobs \
         (language_id, to_email, to_name, reply_to, subject, body, attachment_name, attachment_mime, attachment_b64, status, attempts, max_attempts, next_attempt_at, created_at, updated_at) \
         VALUES ({language_id}, {safe_to}, {safe_name}, {safe_reply}, {safe_subject}, {body}, {att_name}, {att_mime}, {att_b64}, 'pending', 0, 4, NOW(), NOW(), NOW())"
    )
    .insert()
    .await
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[derive(Debug, Clone, db::FromRow)]
struct EmailJobRow {
    id: i64,
    language_id: Option<i64>,
    to_email: String,
    to_name: Option<String>,
    reply_to: Option<String>,
    subject: String,
    body: String,
    attachment_name: Option<String>,
    attachment_mime: Option<String>,
    attachment_b64: Option<String>,
    attempts: i64,
    max_attempts: i64,
}

/// Atomically claim and dispatch up to `batch` due `email_jobs` rows.
/// Returns the number of jobs sent successfully in this batch.
pub async fn process_pending_email_jobs(batch: i64) -> usize {
    let limit = batch.clamp(1, 100);
    let jobs = match db::query!(
        "SELECT id, language_id, to_email, to_name, reply_to, subject, CAST(body AS CHAR) AS body, \
                attachment_name, attachment_mime, CAST(attachment_b64 AS CHAR) AS attachment_b64, \
                attempts, max_attempts \
         FROM email_jobs \
         WHERE status = 'pending' AND next_attempt_at <= NOW() \
         ORDER BY id ASC LIMIT {limit}"
    )
    .select_as::<EmailJobRow>()
    .await
    {
        Ok(list) => list,
        Err(err) => {
            tracing::warn!(error = %err, "failed querying email_jobs");
            return 0;
        }
    };

    let mut sent_count = 0usize;
    for job in jobs {
        let jid = job.id;
        let claimed = db::query!(
            "UPDATE email_jobs SET status = 'processing', updated_at = NOW() \
             WHERE id = {jid} AND status = 'pending'"
        )
        .update()
        .await
        .unwrap_or(0);
        if claimed == 0 {
            continue;
        }

        let outcome = async {
            let config = load_smtp_config(job.language_id.unwrap_or(0)).await?;
            let mut attachments = Vec::new();
            if let (Some(name), Some(mime), Some(b64)) = (
                job.attachment_name.as_deref(),
                job.attachment_mime.as_deref(),
                job.attachment_b64.as_deref(),
            ) {
                let bytes = base64_decode(b64)?;
                attachments.push(Attachment {
                    filename: name.to_string(),
                    content_type: mime.to_string(),
                    bytes,
                });
            }
            let message = MailMessage {
                to: job.to_email.clone(),
                to_name: job.to_name.clone().unwrap_or_default(),
                subject: job.subject.clone(),
                html: job.body.clone(),
                reply_to: job.reply_to.clone(),
                attachments,
            };
            send_mail(&config, &message).await
        }
        .await;

        match outcome {
            Ok(()) => {
                let _ = db::query!(
                    "UPDATE email_jobs SET status = 'sent', sent_at = NOW(), last_error = NULL, updated_at = NOW() WHERE id = {jid}"
                )
                .update()
                .await;
                sent_count += 1;
            }
            Err(err) => {
                let next_attempts = job.attempts + 1;
                let err_msg: String = err.chars().take(1000).collect();
                if next_attempts >= job.max_attempts {
                    let _ = db::query!(
                        "UPDATE email_jobs SET status = 'failed', attempts = {next_attempts}, last_error = {err_msg}, updated_at = NOW() WHERE id = {jid}"
                    )
                    .update()
                    .await;
                } else {
                    let backoff = retry_backoff_seconds(next_attempts);
                    let _ = db::query!(
                        "UPDATE email_jobs SET status = 'pending', attempts = {next_attempts}, next_attempt_at = DATE_ADD(NOW(), INTERVAL {backoff} SECOND), last_error = {err_msg}, updated_at = NOW() WHERE id = {jid}"
                    )
                    .update()
                    .await;
                }
            }
        }
    }
    sent_count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_vars_escapes_html_but_preserves_valid_verification_link() {
        let link = "<a href='https://proresume.ir/register/mode/online/verify/abc'><button type=\"button\">Click</button></a>";
        let rendered = apply_vars(
            "<p>Hi {customer_name} on {website_title}</p>{verification_link}".to_string(),
            &[
                ("customer_name", "<script>alert(1)</script>"),
                ("website_title", "Pro\"Resume & Co"),
                ("verification_link", link),
            ],
        );
        assert!(rendered.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(rendered.contains("Pro&quot;Resume &amp; Co"));
        assert!(rendered.contains(link));

        let spoofed = apply_vars(
            "{verification_link}".to_string(),
            &[(
                "verification_link",
                "<a href='javascript:alert(1)'>bad</a>",
            )],
        );
        assert!(spoofed.contains("&lt;a href=&#39;") || spoofed.contains("&lt;a href='javascript"));
    }

    #[test]
    fn smtp_header_and_address_sanitization_prevents_crlf_and_angle_injection() {
        assert_eq!(
            sanitize_header_value("Hello\r\nBcc: evil@attacker.com\0"),
            "Hello  Bcc: evil@attacker.com"
        );
        assert_eq!(
            sanitize_smtp_addr("user@example.com>\r\nRCPT TO:<evil@x.com"),
            "user@example.comRCPTTO:evil@x.com"
        );
        assert_eq!(
            mailbox("Alice\r\nBcc: x", "alice@example.com>\r\n"),
            "\"Alice  Bcc: x\" <alice@example.com>"
        );
    }

    #[test]
    fn base64_and_retry_backoff_work() {
        let sample = b"ProResume PDF attachment bytes \x00\xff!";
        let enc = base64_encode(sample);
        assert_eq!(base64_decode(&enc).unwrap(), sample);
        assert_eq!(retry_backoff_seconds(1), 30);
        assert_eq!(retry_backoff_seconds(2), 120);
        assert_eq!(retry_backoff_seconds(3), 600);
        assert_eq!(retry_backoff_seconds(4), 600);
    }
}
