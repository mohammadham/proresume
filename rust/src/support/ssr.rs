//! Lightweight, zero-Node server-side HTML (SSR) renderer for the User Panel,
//! Admin Panel, and Tenant Microsites.
//!
//! All dynamic values MUST pass through `esc()` to prevent XSS.

use laravel::axum::http::header;
use laravel::http::{IntoResponse, Response};

pub fn esc(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn html_response(html: String) -> Response {
    ([(header::CONTENT_TYPE, "text/html; charset=utf-8")], html).into_response()
}

pub struct NavItem<'a> {
    pub label: &'a str,
    pub href: &'a str,
    pub active: bool,
}

pub struct PanelPage<'a> {
    pub title: &'a str,
    pub brand: &'a str,
    pub user_name: &'a str,
    pub rtl: bool,
    pub base_color: &'a str,
    pub csrf: &'a str,
    pub flash_success: Option<&'a str>,
    pub flash_error: Option<&'a str>,
    pub nav: &'a [NavItem<'a>],
    pub body: &'a str,
}

pub fn render_panel(p: &PanelPage<'_>) -> Response {
    let dir = if p.rtl { "rtl" } else { "ltr" };
    let color = if p.base_color.trim().is_empty() {
        "#007bff"
    } else {
        p.base_color.trim()
    };
    let color_css = if color.starts_with('#') {
        esc(color)
    } else {
        format!("#{}", esc(color))
    };

    let mut nav_html = String::new();
    for item in p.nav {
        let cls = if item.active { "nav-item active" } else { "nav-item" };
        nav_html.push_str(&format!(
            "<a class=\"{cls}\" href=\"{}\">{}</a>",
            esc(item.href),
            esc(item.label)
        ));
    }

    let mut flash_html = String::new();
    if let Some(msg) = p.flash_success {
        if !msg.is_empty() {
            flash_html.push_str(&format!(
                "<div class=\"alert alert-ok\">{}</div>",
                esc(msg)
            ));
        }
    }
    if let Some(msg) = p.flash_error {
        if !msg.is_empty() {
            flash_html.push_str(&format!(
                "<div class=\"alert alert-err\">{}</div>",
                esc(msg)
            ));
        }
    }

    let html = format!(
        r#"<!doctype html>
<html lang="{lang}" dir="{dir}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta name="csrf-token" content="{csrf}">
<title>{title} — {brand}</title>
<style>
:root{{--base:{color_css};--bg:#f4f6f9;--card:#fff;--text:#1e293b;--muted:#64748b;--border:#e2e8f0}}
*{{box-sizing:border-box}}
body{{margin:0;font-family:system-ui,-apple-system,"Segoe UI",Tahoma,sans-serif;background:var(--bg);color:var(--text);line-height:1.5}}
.shell{{display:flex;min-height:100vh}}
.sidebar{{width:240px;background:#0f172a;color:#e2e8f0;padding:20px 14px;flex-shrink:0}}
.brand{{font-size:18px;font-weight:700;padding:4px 10px 18px;color:#fff;border-bottom:1px solid #1e293b;margin-bottom:12px}}
.nav-item{{display:block;color:#cbd5e1;text-decoration:none;padding:9px 12px;border-radius:8px;margin-bottom:4px;font-size:14px}}
.nav-item:hover,.nav-item.active{{background:var(--base);color:#fff}}
.main{{flex:1;min-width:0;display:flex;flex-direction:column}}
.topbar{{background:var(--card);border-bottom:1px solid var(--border);padding:12px 24px;display:flex;align-items:center;justify-content:space-between}}
.topbar h1{{font-size:18px;margin:0}}
.user-pill{{font-size:13px;color:var(--muted)}}
.content{{padding:24px;max-width:1200px;width:100%}}
.grid{{display:grid;grid-template-columns:repeat(auto-fill,minmax(180px,1fr));gap:14px;margin-bottom:20px}}
.card{{background:var(--card);border:1px solid var(--border);border-radius:10px;padding:16px;margin-bottom:18px}}
.stat-label{{font-size:12px;color:var(--muted);margin-bottom:4px}}
.stat-val{{font-size:26px;font-weight:700;color:var(--base)}}
.table-wrap{{overflow-x:auto;-webkit-overflow-scrolling:touch;width:100%}}
table{{width:100%;border-collapse:collapse;font-size:14px;min-width:560px}}
th,td{{text-align:start;padding:10px 12px;border-bottom:1px solid var(--border)}}
th{{color:var(--muted);font-weight:600;background:#f8fafc}}
.form-grid{{display:grid;grid-template-columns:repeat(auto-fit,minmax(240px,1fr));gap:14px}}
.field{{display:flex;flex-direction:column;gap:5px;margin-bottom:12px}}
.field label{{font-size:13px;font-weight:600}}
.field input,.field textarea,.field select{{padding:9px 11px;border:1px solid var(--border);border-radius:8px;font:inherit;background:#fff;width:100%}}
.btn{{display:inline-block;background:var(--base);color:#fff;border:0;padding:10px 18px;border-radius:8px;font:inherit;font-weight:600;cursor:pointer;text-decoration:none;transition:opacity .15s}}
.btn:hover{{opacity:.9}}
.btn-outline{{background:transparent;color:var(--text);border:1px solid var(--border)}}
.badge{{display:inline-block;padding:2px 8px;border-radius:999px;font-size:12px;font-weight:600}}
.badge-ok{{background:#dcfce7;color:#166534}}
.badge-warn{{background:#fef9c3;color:#854d0e}}
.badge-err{{background:#fee2e2;color:#991b1b}}
.alert{{padding:10px 14px;border-radius:8px;margin-bottom:16px;font-size:14px}}
.alert-ok{{background:#dcfce7;color:#166534;border:1px solid #86efac}}
.alert-err{{background:#fee2e2;color:#991b1b;border:1px solid #fca5a5}}
@media(max-width:768px){{.shell{{flex-direction:column}}.sidebar{{width:100%;display:flex;flex-wrap:wrap;gap:6px;padding:12px}}.brand{{width:100%;border-bottom:1px solid #1e293b;padding:0 0 8px;margin-bottom:4px}}.nav-item{{margin-bottom:0;padding:6px 10px;font-size:13px}}.content{{padding:14px}}.topbar{{padding:10px 14px}}}}
</style>
</head>
<body>
<div class="shell">
  <aside class="sidebar">
    <div class="brand">{brand}</div>
    {nav_html}
  </aside>
  <main class="main">
    <header class="topbar">
      <h1>{title}</h1>
      <div class="user-pill">{user_name}</div>
    </header>
    <div class="content">
      {flash_html}
      {body}
    </div>
  </main>
</div>
</body>
</html>"#,
        lang = if p.rtl { "fa" } else { "en" },
        dir = dir,
        csrf = esc(p.csrf),
        title = esc(p.title),
        brand = esc(p.brand),
        color_css = color_css,
        nav_html = nav_html,
        user_name = esc(p.user_name),
        flash_html = flash_html,
        body = p.body,
    );

    html_response(html)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn esc_neutralizes_html_special_chars() {
        assert_eq!(
            esc("<script>alert('x\"&')</script>"),
            "&lt;script&gt;alert(&#39;x&quot;&amp;&#39;)&lt;/script&gt;"
        );
    }
}
