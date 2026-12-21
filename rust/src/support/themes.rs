//! Multi-theme CSS & layout system mirroring Laravel's:
//! - 12 tenant profile/microsite themes (`1..=12`, plus `light` and `dark`)
//! - 10 vCard templates (`1..=10`)
//! - 2 CV templates (`1..=2`)
//!
//! Pure Rust SSR — zero Node/React overhead, instant TTFB, full responsive
//! mobile layout, and RTL/LTR support.

use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct ThemeMeta {
    pub id: &'static str,
    pub label: &'static str,
    pub preview_img: &'static str,
    pub is_dark: bool,
    pub layout_kind: &'static str,
}

pub static PROFILE_THEMES: &[ThemeMeta] = &[
    ThemeMeta { id: "light", label: "Light Classic", preview_img: "light_theme.png", is_dark: false, layout_kind: "classic" },
    ThemeMeta { id: "dark", label: "Dark Studio", preview_img: "dark_theme.png", is_dark: true, layout_kind: "classic" },
    ThemeMeta { id: "1", label: "Theme 1 — Executive", preview_img: "theme1.jpg", is_dark: false, layout_kind: "centered" },
    ThemeMeta { id: "2", label: "Theme 2 — Split Hero", preview_img: "theme2.jpg", is_dark: false, layout_kind: "split" },
    ThemeMeta { id: "3", label: "Theme 3 — Midnight", preview_img: "theme3.jpg", is_dark: true, layout_kind: "sidebar" },
    ThemeMeta { id: "4", label: "Theme 4 — Minimal", preview_img: "theme4.jpg", is_dark: false, layout_kind: "minimal" },
    ThemeMeta { id: "5", label: "Theme 5 — Gradient SaaS", preview_img: "theme5.jpg", is_dark: false, layout_kind: "gradient" },
    ThemeMeta { id: "6", label: "Theme 6 — Creative Bento", preview_img: "theme6.jpg", is_dark: false, layout_kind: "bento" },
    ThemeMeta { id: "7", label: "Theme 7 — Obsidian", preview_img: "theme7.jpg", is_dark: true, layout_kind: "split" },
    ThemeMeta { id: "8", label: "Theme 8 — Editorial", preview_img: "theme8.jpg", is_dark: false, layout_kind: "editorial" },
    ThemeMeta { id: "9", label: "Theme 9 — Barber / Salon", preview_img: "theme9.jpg", is_dark: true, layout_kind: "gradient" },
    ThemeMeta { id: "10", label: "Theme 10 — Medical / Clinic", preview_img: "theme10.jpg", is_dark: false, layout_kind: "clean" },
    ThemeMeta { id: "11", label: "Theme 11 — Consultant", preview_img: "theme11.jpg", is_dark: false, layout_kind: "sidebar" },
    ThemeMeta { id: "12", label: "Theme 12 — Modern Agency", preview_img: "theme12.jpg", is_dark: true, layout_kind: "bento" },
];

pub fn normalize_theme_id(raw: Option<&str>) -> &'static str {
    let key = raw.unwrap_or("1").trim().to_lowercase();
    for t in PROFILE_THEMES {
        if t.id == key {
            return t.id;
        }
    }
    if key == "home_two" { "2" }
    else if key == "home_three" { "3" }
    else if key == "home_four" { "4" }
    else if key == "home_five" { "5" }
    else if key == "home_six" { "6" }
    else if key == "home_seven" { "7" }
    else if key == "home_eight" { "8" }
    else if key == "home_nine" { "9" }
    else if key == "home_ten" { "10" }
    else if key == "home_eleven" { "11" }
    else if key == "home_twelve" { "12" }
    else { "1" }
}

pub fn find_theme(raw: Option<&str>) -> &'static ThemeMeta {
    let id = normalize_theme_id(raw);
    PROFILE_THEMES.iter().find(|t| t.id == id).unwrap_or(&PROFILE_THEMES[2])
}

/// Generate distinct responsive CSS for any of the 14 profile themes (`light`, `dark`, `1..=12`).
pub fn profile_theme_css(theme_id: &str, accent: &str) -> String {
    let meta = find_theme(Some(theme_id));
    let (bg, card, text, muted, border) = if meta.is_dark {
        ("#0b1120", "#131c31", "#f1f5f9", "#94a3b8", "#1e293b")
    } else {
        ("#f8fafc", "#ffffff", "#0f172a", "#64748b", "#e2e8f0")
    };

    let layout_css = match meta.layout_kind {
        "split" => format!(
            ".hero{{background:{card};color:{text};padding:56px 24px;border-bottom:1px solid {border};display:flex;flex-wrap:wrap;align-items:center;justify-content:center;gap:28px;text-align:start}}\
             .hero h1{{color:{accent};margin:0 0 6px}}\
             .nav-sub a{{color:{text};border:1px solid {border};background:{bg}}}"
        ),
        "minimal" => format!(
            ".hero{{background:transparent;color:{text};padding:64px 20px 28px;text-align:center;border-bottom:2px solid {accent}}}\
             .avatar{{border-color:{accent}}}\
             .nav-sub a{{color:{accent};border:1px solid {accent};background:transparent}}\
             .card{{border-radius:4px;box-shadow:none}}"
        ),
        "gradient" => format!(
            ".hero{{background:radial-gradient(circle at top right,{accent},#0f172a 72%);color:#fff;padding:72px 20px;text-align:center}}\
             .nav-sub a{{color:#fff;border:1px solid rgba(255,255,255,.35);background:rgba(255,255,255,.08);backdrop-filter:blur(6px)}}\
             .card{{border-radius:18px;box-shadow:0 12px 28px rgba(15,23,42,.08)}}"
        ),
        "bento" => format!(
            ".hero{{background:linear-gradient(135deg,#0f172a,{accent});color:#fff;padding:52px 20px;text-align:center;border-radius:0 0 32px 32px}}\
             .grid{{grid-template-columns:repeat(auto-fill,minmax(240px,1fr));gap:14px}}\
             .card{{border-radius:20px;border:1px solid {border};transition:transform .15s}}\
             .card:hover{{transform:translateY(-3px)}}\
             .nav-sub a{{color:#fff;border:1px solid rgba(255,255,255,.35);background:rgba(255,255,255,.12)}}"
        ),
        "sidebar" => format!(
            ".page{{display:grid;grid-template-columns:300px 1fr;min-height:100vh}}\
             .hero{{background:#0f172a;color:#fff;padding:40px 24px;text-align:center;position:sticky;top:0;height:100vh;display:flex;flex-direction:column;justify-content:center;align-items:center}}\
             .nav-sub{{flex-direction:column;width:100%;max-width:220px}}\
             .nav-sub a{{color:#e2e8f0;border:1px solid #334155;text-align:center}}\
             @media(max-width:860px){{.page{{grid-template-columns:1fr}}.hero{{position:static;height:auto}}}}"
        ),
        "editorial" => format!(
            ".hero{{background:{card};color:{text};padding:60px 20px;text-align:center;border-top:6px solid {accent};border-bottom:1px solid {border}}}\
             h1,h2,h3{{font-family:Georgia,serif}}\
             .nav-sub a{{color:{text};border:1px solid {border}}}\
             .card{{border-radius:2px;border-left:3px solid {accent}}}"
        ),
        "clean" => format!(
            ".hero{{background:linear-gradient(180deg,{accent}1a,transparent);color:{text};padding:56px 20px;text-align:center;border-bottom:1px solid {border}}}\
             .avatar{{border-color:{accent}}}\
             .nav-sub a{{color:{accent};border:1px solid {accent}55;background:#fff}}\
             .card{{border-radius:14px;box-shadow:0 4px 14px rgba(15,23,42,.05)}}"
        ),
        _ => format!(
            ".hero{{background:linear-gradient(135deg,{accent},#0f172a);color:#fff;padding:60px 20px;text-align:center}}\
             .nav-sub a{{color:#fff;border:1px solid rgba(255,255,255,.4);background:rgba(255,255,255,.08)}}"
        ),
    };

    format!(
        ":root{{--accent:{accent};--bg:{bg};--card:{card};--text:{text};--muted:{muted};--border:{border}}}\
         *{{box-sizing:border-box}}\
         body{{margin:0;font-family:Vazirmatn,system-ui,-apple-system,sans-serif;background:var(--bg);color:var(--text);line-height:1.65}}\
         .avatar{{width:118px;height:118px;border-radius:50%;object-fit:cover;border:4px solid rgba(255,255,255,.35);margin-bottom:12px}}\
         .wrap{{max-width:1060px;margin:0 auto;padding:34px 20px}}\
         .grid{{display:grid;grid-template-columns:repeat(auto-fill,minmax(260px,1fr));gap:16px}}\
         .card{{background:var(--card);border:1px solid var(--border);border-radius:12px;padding:18px}}\
         .pf img{{width:100%;height:180px;object-fit:cover;border-radius:8px;margin-bottom:10px}}\
         .skill{{margin-bottom:12px}}.skill-top{{display:flex;justify-content:space-between;font-size:14px;margin-bottom:4px}}\
         .bar{{height:8px;background:var(--border);border-radius:99px;overflow:hidden}}.bar div{{height:100%;background:var(--accent)}}\
         .soc{{display:inline-block;color:inherit;border:1px solid currentColor;opacity:.85;padding:5px 12px;border-radius:99px;margin:4px;text-decoration:none;font-size:12px}}\
         .nav-sub{{margin-top:16px;display:flex;flex-wrap:wrap;justify-content:center;gap:8px}}\
         .nav-sub a{{padding:6px 14px;border-radius:99px;text-decoration:none;font-size:13px;font-weight:500}}\
         .wm-badge{{position:fixed;bottom:16px;right:16px;background:var(--accent);color:#fff;padding:8px 14px;border-radius:999px;font-size:12px;font-weight:600;text-decoration:none;box-shadow:0 6px 18px rgba(0,0,0,.18);z-index:50}}\
         .muted{{color:var(--muted);font-size:13px}}h2{{margin:36px 0 14px;border-bottom:2px solid var(--accent);display:inline-block;padding-bottom:4px}}\
         footer{{text-align:center;color:var(--muted);padding:30px 20px;font-size:13px;border-top:1px solid var(--border);margin-top:40px}}\
         {layout_css}"
    )
}

/// Distinct CSS for vCard templates `1..=10`.
pub fn vcard_template_css(template: i64, accent: &str) -> String {
    let t = template.clamp(1, 10);
    let (bg, card, text, radius, header_style) = match t {
        2 | 7 => ("#0f172a", "#1e293b", "#f8fafc", "20px", format!("background:linear-gradient(135deg,{accent},#020617)")),
        3 | 8 => ("#f8fafc", "#ffffff", "#0f172a", "8px", format!("background:#ffffff;color:{accent};border-bottom:4px solid {accent}")),
        4 | 9 => ("#ecfeff", "#ffffff", "#0f172a", "26px", format!("background:radial-gradient(circle,{accent},#0f172a)")),
        5 | 10 => ("#faf5ff", "#ffffff", "#0f172a", "14px", format!("background:linear-gradient(90deg,{accent},#1e293b)")),
        _ => ("#f1f5f9", "#ffffff", "#0f172a", "18px", format!("background:{accent};color:#fff")),
    };
    format!(
        "body{{margin:0;min-height:100vh;display:grid;place-items:center;background:{bg};color:{text};font-family:Vazirmatn,system-ui,sans-serif;padding:18px}}\
         .vcard{{background:{card};border-radius:{radius};max-width:430px;width:100%;overflow:hidden;box-shadow:0 20px 50px rgba(0,0,0,.15)}}\
         .top{{{header_style};padding:32px 22px;text-align:center}}\
         .body{{padding:22px}}.row{{padding:10px 0;border-bottom:1px solid rgba(148,163,184,.25);font-size:14px;display:flex;justify-content:space-between;gap:12px}}"
    )
}

/// Distinct CSS for CV templates `1` (Classic Single-Column) and `2` (Modern Two-Tone).
pub fn cv_template_css(template: i64, accent: &str) -> String {
    if template == 2 {
        format!(
            "body{{margin:0;background:#e2e8f0;font-family:Vazirmatn,system-ui,sans-serif;padding:24px}}\
             .sheet{{max-width:860px;margin:0 auto;background:#fff;display:grid;grid-template-columns:260px 1fr;min-height:700px;box-shadow:0 12px 32px rgba(0,0,0,.1);border-radius:10px;overflow:hidden}}\
             .side{{background:#0f172a;color:#fff;padding:30px 22px;border-top:6px solid {accent}}}\
             .main{{padding:34px}}\
             h1{{margin:0 0 6px;color:#fff}}h2{{color:{accent};margin:0 0 10px;border-bottom:2px solid {accent};display:inline-block}}\
             @media(max-width:720px){{.sheet{{grid-template-columns:1fr}}}}"
        )
    } else {
        format!(
            "body{{margin:0;background:#e2e8f0;font-family:Vazirmatn,system-ui,sans-serif;padding:24px}}\
             .sheet{{max-width:820px;margin:0 auto;background:#fff;padding:44px;border-top:6px solid {accent};box-shadow:0 10px 30px rgba(0,0,0,.08);border-radius:6px}}\
             h1{{margin:0 0 4px;color:{accent}}}hr{{border:0;border-top:1px solid #e2e8f0;margin:18px 0}}"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_twelve_themes_plus_light_dark_resolve_cleanly() {
        assert_eq!(PROFILE_THEMES.len(), 14);
        assert_eq!(normalize_theme_id(Some("home_nine")), "9");
        assert_eq!(normalize_theme_id(Some("dark")), "dark");
        assert_eq!(normalize_theme_id(Some("12")), "12");
        assert_eq!(normalize_theme_id(Some("unknown")), "1");
    }

    #[test]
    fn generated_theme_css_includes_accent_and_layout() {
        let css9 = profile_theme_css("9", "#e11d48");
        assert!(css9.contains("#e11d48"));
        assert!(css9.contains("#0b1120")); // dark theme 9
        let cv2 = cv_template_css(2, "#007bff");
        assert!(cv2.contains("grid-template-columns:260px 1fr"));
        let vc3 = vcard_template_css(3, "#10b981");
        assert!(vc3.contains("#10b981"));
    }
}
