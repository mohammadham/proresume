//! Lightweight, zero-Node server-side HTML (SSR) renderer for the User Panel,
//! Admin Panel, and Tenant Microsites.
//!
//! All dynamic values MUST pass through `esc()` to prevent XSS.

use laravel::axum::http::header;
use laravel::db;
use laravel::http::{IntoResponse, Response};
use laravel::prelude::Session;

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

#[derive(Debug, Clone, db::FromRow)]
struct BrandInfoRow {
    website_title: Option<String>,
    base_color: Option<String>,
}

/// Shared panel brand & RTL resolver (`website_title`, `base_color`, `rtl`).
pub async fn panel_brand(session: &Session) -> (String, String, bool) {
    let brand = db::query!(
        "SELECT website_title, base_color FROM basic_settings ORDER BY id ASC LIMIT 1"
    )
    .select_one_as::<BrandInfoRow>()
    .await
    .ok()
    .flatten();

    let rtl = match session.get::<String>("lang") {
        Some(code) => {
            let db_rtl = db::query!("SELECT rtl FROM languages WHERE code = {code} LIMIT 1")
                .scalar::<i64>()
                .await
                .ok()
                .flatten();
            match db_rtl {
                Some(v) => v == 1,
                None => matches!(code.trim().to_lowercase().as_str(), "fa" | "ar" | "he" | "ur"),
            }
        }
        None => db::query!("SELECT rtl FROM languages WHERE is_default = 1 LIMIT 1")
            .scalar::<i64>()
            .await
            .ok()
            .flatten()
            .unwrap_or(0) == 1,
    };

    match brand {
        Some(b) => (
            b.website_title.unwrap_or_else(|| "ProResume".to_string()),
            b.base_color.unwrap_or_else(|| "007bff".to_string()),
            rtl,
        ),
        None => ("ProResume".to_string(), "007bff".to_string(), rtl),
    }
}

/// Unified User Panel sidebar navigation.
pub fn user_nav(active: &str, rtl: bool) -> Vec<NavItem<'static>> {
    let l = |en: &'static str, fa: &'static str| if rtl { fa } else { en };
    vec![
        NavItem { label: l("Dashboard", "پیشخوان"), href: "/user/dashboard", active: active == "dashboard" },
        NavItem { label: l("Edit Profile", "ویرایش پروفایل"), href: "/user/profile", active: active == "profile" },
        NavItem { label: l("Extend Package", "تمدید / ارتقای بسته"), href: "/user/package-extend", active: active == "package-extend" },
        NavItem { label: l("Site Settings", "تنظیمات سایت"), href: "/user/basic-settings", active: active == "settings" },
        NavItem { label: l("Resume PDF (CV)", "آپلود فایل رزومه PDF"), href: "/user/basic-settings#cv", active: active == "cv-upload" },
        NavItem { label: l("Languages", "زبان‌های پنل"), href: "/user/languages", active: active == "languages" },
        NavItem { label: l("Themes", "قالب‌ها"), href: "/user/themes", active: active == "themes" },
        NavItem { label: l("SEO / GEO / AEO", "سئو و هوش مصنوعی"), href: "/user/seo", active: active == "seo" },
        NavItem { label: l("Appointments", "نوبت‌ها"), href: "/user/appointments", active: active == "appointments" },
        NavItem { label: l("Time Slots", "بازه زمانی نوبت"), href: "/user/time-slots", active: active == "time-slots" },
        NavItem { label: l("Weekly Days", "روزهای کاری"), href: "/user/days", active: active == "days" },
        NavItem { label: l("Holidays", "تعطیلات"), href: "/user/holidays", active: active == "holidays" },
        NavItem { label: l("Booking Settings", "تنظیمات نوبت‌دهی"), href: "/user/appointment-settings", active: active == "appointment-settings" },
        NavItem { label: l("vCards", "کارت ویزیت‌ها"), href: "/user/vcards", active: active == "vcards" },
        NavItem { label: l("CV Builder", "رزومه‌ساز"), href: "/user/cvs", active: active == "cvs" },
        NavItem { label: l("Skills", "مهارت‌ها"), href: "/user/skills", active: active == "skills" },
        NavItem { label: l("Services", "خدمات"), href: "/user/services", active: active == "services" },
        NavItem { label: l("Portfolio Categories", "دسته‌بندی نمونه‌کار"), href: "/user/portfolio-categories", active: active == "portfolio-categories" },
        NavItem { label: l("Portfolios", "نمونه‌کارها"), href: "/user/portfolios", active: active == "portfolios" },
        NavItem { label: l("Experiences", "سوابق شغلی"), href: "/user/job-experiences", active: active == "exp" },
        NavItem { label: l("Educations", "تحصیلات"), href: "/user/educations", active: active == "edu" },
        NavItem { label: l("Achievements", "دستاوردها"), href: "/user/achievements", active: active == "ach" },
        NavItem { label: l("Work Processes", "مراحل کار"), href: "/user/work-processes", active: active == "work-processes" },
        NavItem { label: l("Galleries", "گالری تصاویر"), href: "/user/galleries", active: active == "galleries" },
        NavItem { label: l("Testimonials", "نظرات مشتریان"), href: "/user/testimonials", active: active == "testi" },
        NavItem { label: l("Blog Categories", "دسته‌بندی وبلاگ"), href: "/user/blog-categories", active: active == "blog-categories" },
        NavItem { label: l("Blogs", "وبلاگ"), href: "/user/blogs", active: active == "blogs" },
        NavItem { label: l("Social Links", "شبکه‌های اجتماعی"), href: "/user/socials", active: active == "socials" },
        NavItem { label: l("Messages", "پیام‌ها"), href: "/user/messages", active: active == "messages" },
        NavItem { label: l("QR Codes", "کد QR"), href: "/user/qr-code", active: active == "qr" },
        NavItem { label: l("QR Builder", "ساخت کد QR"), href: "/user/qr-builder", active: active == "qr-builder" },
        NavItem { label: l("API Integration", "اتصال API"), href: "/user/api-integration", active: active == "api" },
        NavItem { label: l("Watermark & Enamad", "واترمارک و اینماد"), href: "/user/watermark-enamad", active: active == "wm" },
        NavItem { label: l("Custom Domain", "دامنه اختصاصی"), href: "/user/domains", active: active == "domains" },
        NavItem { label: l("Payment Log", "گزارش پرداخت"), href: "/user/payment-log", active: active == "payments" },
        NavItem { label: l("Change Password", "تغییر رمز عبور"), href: "/user/change-password", active: active == "password" },
        NavItem { label: l("Followers", "دنبال‌کنندگان"), href: "/user/follower-list", active: active == "followers" },
        NavItem { label: l("Following", "دنبال‌شوندگان"), href: "/user/following-list", active: active == "following" },
        NavItem { label: l("Logout", "خروج"), href: "/user/logout", active: false },
    ]
}

/// Unified Admin Panel sidebar navigation (unfiltered, super-admin view).
pub fn admin_nav(active: &str, rtl: bool) -> Vec<NavItem<'static>> {
    admin_nav_filtered(active, rtl, None)
}

/// RBAC-filtered Admin Panel sidebar navigation (`allowed_perms = None` for super-admin).
pub fn admin_nav_filtered(
    active: &str,
    rtl: bool,
    allowed_perms: Option<&[String]>,
) -> Vec<NavItem<'static>> {
    let l = |en: &'static str, fa: &'static str| if rtl { fa } else { en };
    let can = |perm: Option<&'static str>| -> bool {
        match (allowed_perms, perm) {
            (None, _) | (_, None) => true,
            (Some(list), Some(needed)) => list.iter().any(|p| p == needed || p == "*"),
        }
    };
    let entries: &[(&'static str, &'static str, &'static str, Option<&'static str>)] = &[
        (l("Dashboard", "پیشخوان"), "/admin/dashboard", "dashboard", Some("Dashboard")),
        (l("Users", "کاربران"), "/admin/register-user", "users", Some("Registered Users")),
        (l("Packages", "بسته‌ها"), "/admin/packages", "packages", Some("Packages")),
        (l("Payment Log", "گزارش پرداخت"), "/admin/payment-log", "payments", Some("Payment Log")),
        (l("Gateways", "درگاه‌های پرداخت"), "/admin/gateways", "gateways", Some("Payment Gateways")),
        (l("Gateway Plugins", "افزونه‌های درگاه"), "/admin/gateways/plugins", "plugins", Some("Payment Gateways")),
        (l("Offline Gateways", "پرداخت آفلاین"), "/admin/offline-gateways", "offline", Some("Payment Gateways")),
        (l("Transactions", "تراکنش‌ها"), "/admin/transactions", "transactions", Some("Payment Log")),
        (l("Coupons", "کدهای تخفیف"), "/admin/coupons", "coupons", Some("Packages")),
        (l("Blogs", "وبلاگ"), "/admin/blogs", "blogs", Some("Blogs")),
        (l("Pages", "صفحات"), "/admin/pages", "pages", Some("Pages")),
        (l("FAQs", "پرسش‌های متداول"), "/admin/faqs", "faqs", Some("FAQ Management")),
        (l("Features", "ویژگی‌ها"), "/admin/features", "features", Some("Home Page")),
        (l("Testimonials", "نظرات"), "/admin/testimonials", "testimonials", Some("Home Page")),
        (l("Partners", "همکاران"), "/admin/partners", "partners", Some("Home Page")),
        (l("Processes", "مراحل کار"), "/admin/processes", "processes", Some("Home Page")),
        (l("Menu Builder", "منوساز"), "/admin/menus", "menus", Some("Menu Builder")),
        (l("Popups", "پاپ‌آپ‌ها"), "/admin/popups", "popups", Some("Announcement Popup")),
        (l("SEO", "سئو"), "/admin/seo", "seo", Some("Settings")),
        (l("Site Settings", "تنظیمات سایت"), "/admin/basic-settings", "settings", Some("Settings")),
        (l("Domains", "دامنه‌ها"), "/admin/domains", "domains", Some("Custom Domains")),
        (l("Socials", "شبکه‌های اجتماعی"), "/admin/socials", "socials", Some("Footer")),
        (l("Mail Templates", "قالب ایمیل"), "/admin/mail-templates", "mail", Some("Settings")),
        (l("Useful Links", "لینک‌های مفید"), "/admin/ulinks", "ulinks", Some("Footer")),
        (l("Roles", "نقش‌ها"), "/admin/roles", "roles", Some("Role Management")),
        (l("Admins", "مدیران"), "/admin/admins", "admins", Some("Admins Management")),
        (l("Languages", "زبان‌ها"), "/admin/languages", "languages", Some("Language Management")),
        (l("Subscribers", "مشترکین"), "/admin/subscribers", "subscribers", Some("Subscribers")),
        (l("Push Notification", "اعلان وب"), "/admin/push-notification", "push", Some("Push Notification")),
        (l("Clear Cache", "پاکسازی کش"), "/admin/cache-clear", "__none__", Some("Settings")),
        (l("My Profile", "پروفایل من"), "/admin/profile", "profile", None),
        (l("Logout", "خروج"), "/admin/logout", "__none__", None),
    ];
    entries
        .iter()
        .filter(|(_, _, _, perm)| can(*perm))
        .map(|(label, href, key, _)| NavItem {
            label,
            href,
            active: *key != "__none__" && active == *key,
        })
        .collect()
}

pub fn impersonation_banner_html(username: &str, csrf: &str, rtl: bool) -> String {
    let msg = if rtl {
        format!("در حال مشاهده پنل کاربر <strong>{}</strong> با دسترسی مدیر", esc(username))
    } else {
        format!("Impersonating user <strong>{}</strong> as Admin", esc(username))
    };
    let btn_label = if rtl { "بازگشت به پنل مدیریت" } else { "Exit Impersonation" };
    format!(
        r#"<div class="imp-banner" style="position:sticky;top:0;z-index:40;background:#b91c1c;color:#fff;padding:8px 20px;display:flex;align-items:center;justify-content:space-between;gap:12px;font-size:13px">
  <span>{msg}</span>
  <form method="post" action="/user/exit-impersonation" style="margin:0">
    <input type="hidden" name="_token" value="{csrf}">
    <button type="submit" style="background:#fff;color:#991b1b;border:0;padding:5px 12px;border-radius:7px;font:inherit;font-size:12.5px;font-weight:700;cursor:pointer">{btn_label}</button>
  </form>
</div>"#,
        msg = msg,
        csrf = esc(csrf),
        btn_label = esc(btn_label),
    )
}

pub fn render_panel(p: &PanelPage<'_>) -> Response {
    render_panel_with_impersonation(p, None)
}

pub fn render_panel_with_impersonation(
    p: &PanelPage<'_>,
    impersonated_username: Option<&str>,
) -> Response {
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

    let imp_html = match impersonated_username.map(str::trim).filter(|s| !s.is_empty()) {
        Some(uname) => impersonation_banner_html(uname, p.csrf, p.rtl),
        None => String::new(),
    };

    let font_family = if p.rtl {
        "'Vazirmatn',system-ui,-apple-system,sans-serif"
    } else {
        "system-ui,-apple-system,\"Segoe UI\",'Vazirmatn',sans-serif"
    };

    let html = format!(
        r#"<!doctype html>
<html lang="{lang}" dir="{dir}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta name="csrf-token" content="{csrf}">
<title>{title} — {brand}</title>
<link rel="preconnect" href="https://fonts.googleapis.com">
<link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
<link href="https://fonts.googleapis.com/css2?family=Vazirmatn:wght@400;500;600;700;800&display=swap" rel="stylesheet">
<style>
:root{{--base:{color_css};--bg:#f4f6f9;--card:#fff;--text:#0f172a;--muted:#64748b;--border:#e2e8f0}}
*{{box-sizing:border-box}}
body{{margin:0;font-family:{font_family};background:var(--bg);color:var(--text);line-height:1.6;-webkit-font-smoothing:antialiased}}
[dir="rtl"] body,[dir="rtl"] input,[dir="rtl"] select,[dir="rtl"] textarea,[dir="rtl"] button{{letter-spacing:0}}
.shell{{display:flex;min-height:100vh}}
.sidebar{{width:252px;background:#0f172a;color:#e2e8f0;padding:18px 12px;flex-shrink:0;display:flex;flex-direction:column;gap:2px}}
.brand{{font-size:17px;font-weight:700;padding:6px 12px 16px;color:#fff;border-bottom:1px solid #1e293b;margin-bottom:10px}}
.nav-item{{display:block;color:#cbd5e1;text-decoration:none;padding:8px 12px;border-radius:9px;font-size:13.5px;font-weight:500;border-inline-start:3px solid transparent;transition:background .12s ease-out,color .12s ease-out,transform .1s ease-out}}
.nav-item:hover{{background:rgba(255,255,255,.08);color:#fff}}
.nav-item.active{{background:var(--base);color:#fff;border-inline-start-color:rgba(255,255,255,.65);font-weight:600}}
.nav-item:active{{transform:scale(0.98)}}
.main{{flex:1;min-width:0;display:flex;flex-direction:column}}
.topbar{{background:rgba(255,255,255,.86);backdrop-filter:blur(16px) saturate(180%);-webkit-backdrop-filter:blur(16px) saturate(180%);border-bottom:1px solid var(--border);padding:12px 24px;display:flex;align-items:center;justify-content:space-between;position:sticky;top:0;z-index:20}}
.topbar h1{{font-size:18px;font-weight:700;margin:0}}
.user-pill{{font-size:13px;color:var(--muted);font-weight:500}}
.content{{padding:24px;max-width:1240px;width:100%}}
.grid{{display:grid;grid-template-columns:repeat(auto-fill,minmax(180px,1fr));gap:14px;margin-bottom:20px}}
.card{{background:var(--card);border:1px solid var(--border);border-radius:12px;padding:18px;margin-bottom:18px;box-shadow:0 1px 3px rgba(15,23,42,.04)}}
.stat-label{{font-size:12px;color:var(--muted);margin-bottom:4px}}
.stat-val{{font-size:26px;font-weight:700;color:var(--base)}}
.table-wrap{{overflow-x:auto;-webkit-overflow-scrolling:touch;width:100%}}
table{{width:100%;border-collapse:collapse;font-size:14px;min-width:560px}}
th,td{{text-align:start;padding:10px 12px;border-bottom:1px solid var(--border)}}
th{{color:var(--muted);font-weight:600;background:#f8fafc}}
.form-grid{{display:grid;grid-template-columns:repeat(auto-fit,minmax(230px,1fr));gap:14px}}
.field{{display:flex;flex-direction:column;gap:5px;margin-bottom:12px}}
.field label{{font-size:13px;font-weight:600}}
.field input,.field textarea,.field select{{padding:9px 11px;border:1px solid var(--border);border-radius:9px;font:inherit;background:#fff;width:100%;transition:border-color .12s ease-out,box-shadow .12s ease-out}}
.field input:focus,.field textarea:focus,.field select:focus{{outline:none;border-color:var(--base);box-shadow:0 0 0 3px rgba(0,123,255,.14)}}
.btn{{display:inline-flex;align-items:center;justify-content:center;gap:6px;background:var(--base);color:#fff;border:0;padding:9px 16px;border-radius:9px;font:inherit;font-size:13.5px;font-weight:600;cursor:pointer;text-decoration:none;transition:opacity .12s ease-out,transform .1s ease-out}}
.btn:hover{{opacity:.92}}
.btn:active{{transform:scale(0.97)}}
.btn-outline{{background:transparent;color:var(--text);border:1px solid var(--border)}}
.btn-outline:hover{{background:#f8fafc}}
.badge{{display:inline-block;padding:3px 9px;border-radius:999px;font-size:12px;font-weight:600;white-space:nowrap}}
.badge-ok{{background:#dcfce7;color:#166534}}
.badge-warn{{background:#fef9c3;color:#854d0e}}
.badge-err{{background:#fee2e2;color:#991b1b}}
.alert{{padding:11px 15px;border-radius:10px;margin-bottom:16px;font-size:14px}}
.alert-ok{{background:#dcfce7;color:#166534;border:1px solid #86efac}}
.alert-err{{background:#fee2e2;color:#991b1b;border:1px solid #fca5a5}}
@media(max-width:768px){{.shell{{flex-direction:column}}.sidebar{{width:100%;flex-direction:row;flex-wrap:wrap;gap:6px;padding:12px}}.brand{{width:100%;border-bottom:1px solid #1e293b;padding:0 0 8px;margin-bottom:4px}}.nav-item{{padding:6px 10px;font-size:12.5px;border-inline-start:0}}.content{{padding:14px}}.topbar{{padding:10px 14px}}}}
@media(prefers-reduced-motion:reduce){{.nav-item,.btn,.field input,.field textarea,.field select{{transition:none!important;transform:none!important}}}}
</style>
</head>
<body>
<div class="shell">
  <aside class="sidebar">
    <div class="brand">{brand}</div>
    {nav_html}
  </aside>
  <main class="main">
    {imp_html}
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
        font_family = font_family,
        nav_html = nav_html,
        imp_html = imp_html,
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

    #[test]
    fn unified_navs_include_expected_routes() {
        let u_en = user_nav("appointments", false);
        assert!(u_en.iter().any(|i| i.href == "/user/appointments" && i.active));
        assert!(u_en.iter().any(|i| i.href == "/user/time-slots"));
        assert!(u_en.iter().any(|i| i.href == "/user/appointment-settings"));
        assert!(u_en.iter().any(|i| i.href == "/user/themes"));

        let u_fa = user_nav("vcards", true);
        assert!(u_fa.iter().any(|i| i.href == "/user/vcards" && i.active && i.label == "کارت ویزیت‌ها"));

        let a_en = admin_nav("packages", false);
        assert!(a_en.iter().any(|i| i.href == "/admin/packages" && i.active));
        assert!(a_en.iter().any(|i| i.href == "/admin/transactions"));
        assert!(a_en.iter().any(|i| i.href == "/admin/profile"));

        assert!(u_en.iter().any(|i| i.href == "/user/package-extend"));
        assert!(u_en.iter().any(|i| i.href == "/user/portfolio-categories"));
        assert!(u_en.iter().any(|i| i.href == "/user/blog-categories"));
        assert!(u_en.iter().any(|i| i.href == "/user/languages"));
        assert!(u_en.iter().any(|i| i.href == "/user/galleries"));
        assert!(u_en.iter().any(|i| i.href == "/user/work-processes"));
        assert!(u_en.iter().any(|i| i.href == "/user/qr-builder"));
        assert!(u_en.iter().any(|i| i.href == "/user/basic-settings#cv"));

        let scoped = admin_nav_filtered("blogs", false, Some(&["Blogs".to_string()]));
        assert!(scoped.iter().any(|i| i.href == "/admin/blogs" && i.active));
        assert!(scoped.iter().any(|i| i.href == "/admin/profile"));
        assert!(scoped.iter().any(|i| i.href == "/admin/logout"));
        assert!(!scoped.iter().any(|i| i.href == "/admin/packages"));
        assert!(!scoped.iter().any(|i| i.href == "/admin/roles"));

        let banner = impersonation_banner_html("ali<script>", "tok", false);
        assert!(banner.contains("action=\"/user/exit-impersonation\""));
        assert!(banner.contains("ali&lt;script&gt;"));
    }
}
