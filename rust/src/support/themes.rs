//! Multi-theme CSS, category taxonomy & SVG miniature preview system:
//! - Unified Iranian trending category taxonomy (`THEME_CATEGORIES`)
//! - 20 tenant profile/microsite themes (`light`, `dark`, `1..=12`, plus 6 Iranian RTL-ready themes)
//! - 16 vCard templates (`1..=10` modernized + `11..=16` Iranian categories)
//! - 8 CV templates (`1..=2` modernized + `3..=8` Iranian categories)
//!
//! Pure Rust SSR — zero external dependencies, instant TTFB, full responsive
//! mobile layout, RTL-safe logical CSS properties, and `prefers-reduced-motion`.

use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct ThemeCategory {
    pub slug: &'static str,
    pub name_fa: &'static str,
    pub name_en: &'static str,
    pub description_fa: &'static str,
}

pub static THEME_CATEGORIES: &[ThemeCategory] = &[
    ThemeCategory {
        slug: "doctors",
        name_fa: "پزشکان و کلینیک‌ها",
        name_en: "Doctors & Clinics",
        description_fa: "قالب‌های تخصصی پزشکان، دندانپزشکان، مطب‌ها و کلینیک‌های درمانی با نوبت‌دهی آنلاین",
    },
    ThemeCategory {
        slug: "beauty",
        name_fa: "سالن‌های زیبایی و آرایشگاه‌ها",
        name_en: "Beauty & Hair Salons",
        description_fa: "قالب‌های لوکس و مدرن برای سالن‌های زیبایی، آرایشگاه‌ها و کلینیک‌های پوست و مو",
    },
    ThemeCategory {
        slug: "coaches",
        name_fa: "مربیان، مشاوران و روانشناسان",
        name_en: "Coaches & Consultants",
        description_fa: "طراحی آرام و حرفه‌ای برای روانشناسان، مربیان کسب‌وکار، کوچ‌ها و مدرسان",
    },
    ThemeCategory {
        slug: "tech",
        name_fa: "توسعه‌دهندگان، طراحان و فریلنسرها",
        name_en: "Tech & Freelancers",
        description_fa: "چیدمان بنتو و مدرن برای برنامه‌نویسان، طراحان محصول و فریلنسرها",
    },
    ThemeCategory {
        slug: "commerce",
        name_fa: "فروشگاه‌های اینستاگرامی و بیولینک",
        name_en: "Social-Commerce & Bio-Link",
        description_fa: "مناسب فروشگاه‌های اینستاگرامی، کانال‌های تلگرامی و صفحات بیولینک فروش",
    },
    ThemeCategory {
        slug: "services",
        name_fa: "خدمات فنی، املاک و وکالت",
        name_en: "Services, Real Estate & Legal",
        description_fa: "ساختار رسمی و اعتمادساز برای وکلا، مشاوران املاک، مهندسان و خدمات فنی",
    },
    ThemeCategory {
        slug: "general",
        name_fa: "عمومی و کلاسیک",
        name_en: "General & Classic",
        description_fa: "قالب‌های چندمنظوره و کلاسیک برای رزومه، نمونه‌کار و معرفی شخصی",
    },
];

#[derive(Debug, Clone, Copy, Serialize)]
pub struct ThemeMeta {
    pub id: &'static str,
    pub label: &'static str,
    pub name_fa: &'static str,
    pub category: &'static str,
    pub description_fa: &'static str,
    pub preview_img: &'static str,
    pub is_dark: bool,
    pub layout_kind: &'static str,
    pub accent_default: &'static str,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct VcardTemplateMeta {
    pub id: i64,
    pub label: &'static str,
    pub name_fa: &'static str,
    pub category: &'static str,
    pub description_fa: &'static str,
    pub is_dark: bool,
    pub accent_default: &'static str,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct CvTemplateMeta {
    pub id: i64,
    pub label: &'static str,
    pub name_fa: &'static str,
    pub category: &'static str,
    pub description_fa: &'static str,
    pub is_dark_sidebar: bool,
    pub accent_default: &'static str,
}

pub static PROFILE_THEMES: &[ThemeMeta] = &[
    ThemeMeta {
        id: "dr-clinic",
        label: "Doctors & Clinics — Medical Modern",
        name_fa: "پزشک و کلینیک مدرن",
        category: "doctors",
        description_fa: "چیدمان پزشکی شفاف با نوار اطلاعات مطب، نظام پزشکی و دکمه برجسته رزرو نوبت",
        preview_img: "dr-clinic.svg",
        is_dark: false,
        layout_kind: "dr-clinic",
        accent_default: "#0f766e",
    },
    ThemeMeta {
        id: "beauty-studio",
        label: "Beauty & Salon — Rose Champagne",
        name_fa: "سالن زیبایی و آرایشگاه",
        category: "beauty",
        description_fa: "طراحی لطیف رزگلد و شامپاینی برای منوی خدمات زیبایی، گالری نمونه کار و رزرو وقت",
        preview_img: "beauty-studio.svg",
        is_dark: false,
        layout_kind: "beauty-studio",
        accent_default: "#be185d",
    },
    ThemeMeta {
        id: "coach-mentor",
        label: "Coach & Psychologist — Calm Sage",
        name_fa: "مربی، مشاور و روانشناس",
        category: "coaches",
        description_fa: "طراحی سرمه‌ای و سبزآبی آرامش‌بخش با تایم‌لاین سوابق و رزرو جلسه مشاوره",
        preview_img: "coach-mentor.svg",
        is_dark: false,
        layout_kind: "coach-mentor",
        accent_default: "#0d9488",
    },
    ThemeMeta {
        id: "tech-bento",
        label: "Tech & Freelancer — Dark Bento",
        name_fa: "توسعه‌دهنده و فریلنسر (بنتو)",
        category: "tech",
        description_fa: "گرید بنتو تیره و مهندسی با نمایش مهارت‌ها، پروژه‌ها و پیوندهای گیت‌هاب",
        preview_img: "tech-bento.svg",
        is_dark: true,
        layout_kind: "tech-bento",
        accent_default: "#38bdf8",
    },
    ThemeMeta {
        id: "bio-shop",
        label: "Social-Commerce — Bio-Link Stack",
        name_fa: "بیولینک و فروشگاه اینستاگرام",
        category: "commerce",
        description_fa: "موبایل‌محور و متمرکز با دکمه‌های تلگرام، اینستاگرام، واتساپ و معرفی خدمات فروش",
        preview_img: "bio-shop.svg",
        is_dark: false,
        layout_kind: "bio-shop",
        accent_default: "#e11d48",
    },
    ThemeMeta {
        id: "pro-services",
        label: "Services, Legal & Real Estate — Navy Gold",
        name_fa: "وکالت، املاک و خدمات فنی",
        category: "services",
        description_fa: "ساختار رسمی سرمه‌ای و طلایی برای اعتمادسازی، تماس سریع و درخواست مشاوره",
        preview_img: "pro-services.svg",
        is_dark: false,
        layout_kind: "pro-services",
        accent_default: "#1e3a8a",
    },
    ThemeMeta {
        id: "light",
        label: "Light Classic",
        name_fa: "کلاسیک روشن",
        category: "general",
        description_fa: "چیدمان استاندارد روشن و خوانا برای معرفی حرفه‌ای",
        preview_img: "light_theme.png",
        is_dark: false,
        layout_kind: "classic",
        accent_default: "#007bff",
    },
    ThemeMeta {
        id: "dark",
        label: "Dark Studio",
        name_fa: "استودیو تیره",
        category: "general",
        description_fa: "تم تیره با کنتراست بالا مناسب عکاسان و طراحان",
        preview_img: "dark_theme.png",
        is_dark: true,
        layout_kind: "classic",
        accent_default: "#38bdf8",
    },
    ThemeMeta {
        id: "1",
        label: "Theme 1 — Executive",
        name_fa: "قالب ۱ — مدیریتی",
        category: "general",
        description_fa: "طراحی متمرکز و رسمی مناسب مدیران و متخصصان",
        preview_img: "theme1.jpg",
        is_dark: false,
        layout_kind: "centered",
        accent_default: "#2563eb",
    },
    ThemeMeta {
        id: "2",
        label: "Theme 2 — Split Hero",
        name_fa: "قالب ۲ — هدر دو ستونه",
        category: "general",
        description_fa: "معرفی دو ستونه با تمرکز بر تصویر و اطلاعات تماس",
        preview_img: "theme2.jpg",
        is_dark: false,
        layout_kind: "split",
        accent_default: "#0f766e",
    },
    ThemeMeta {
        id: "3",
        label: "Theme 3 — Midnight",
        name_fa: "قالب ۳ — نیمه‌شب",
        category: "general",
        description_fa: "سایدبار ثابت تیره با نمایش بخش‌های رزومه",
        preview_img: "theme3.jpg",
        is_dark: true,
        layout_kind: "sidebar",
        accent_default: "#6366f1",
    },
    ThemeMeta {
        id: "4",
        label: "Theme 4 — Minimal",
        name_fa: "قالب ۴ — مینیمال",
        category: "general",
        description_fa: "طراحی ساده و خلوت با خط تأکید رنگی",
        preview_img: "theme4.jpg",
        is_dark: false,
        layout_kind: "minimal",
        accent_default: "#0f172a",
    },
    ThemeMeta {
        id: "5",
        label: "Theme 5 — Gradient SaaS",
        name_fa: "قالب ۵ — گرادینت مدرن",
        category: "general",
        description_fa: "هدر گرادینت مدرن با کارت‌های سایه‌دار",
        preview_img: "theme5.jpg",
        is_dark: false,
        layout_kind: "gradient",
        accent_default: "#7c3aed",
    },
    ThemeMeta {
        id: "6",
        label: "Theme 6 — Creative Bento",
        name_fa: "قالب ۶ — بنتو خلاق",
        category: "general",
        description_fa: "کارت‌های بنتو و انیمیشن ظریف هنگام اسکرول",
        preview_img: "theme6.png",
        is_dark: false,
        layout_kind: "bento",
        accent_default: "#0284c7",
    },
    ThemeMeta {
        id: "7",
        label: "Theme 7 — Obsidian",
        name_fa: "قالب ۷ — ابسیدین تیره",
        category: "general",
        description_fa: "معرفی دو ستونه در پس‌زمینه تیره و حرفه‌ای",
        preview_img: "theme7.png",
        is_dark: true,
        layout_kind: "split",
        accent_default: "#f59e0b",
    },
    ThemeMeta {
        id: "8",
        label: "Theme 8 — Editorial",
        name_fa: "قالب ۸ — تحریریه",
        category: "general",
        description_fa: "چیدمان مجله‌ای و تایپوگرافی خوانا برای نویسندگان",
        preview_img: "theme8.png",
        is_dark: false,
        layout_kind: "editorial",
        accent_default: "#b91c1c",
    },
    ThemeMeta {
        id: "9",
        label: "Theme 9 — Barber / Salon",
        name_fa: "قالب ۹ — آرایشگاه تیره",
        category: "beauty",
        description_fa: "قالب تیره و شیک مناسب آرایشگاه‌های مردانه و استودیوها",
        preview_img: "theme9.png",
        is_dark: true,
        layout_kind: "gradient",
        accent_default: "#d97706",
    },
    ThemeMeta {
        id: "10",
        label: "Theme 10 — Medical / Clinic",
        name_fa: "قالب ۱۰ — کلینیک روشن",
        category: "doctors",
        description_fa: "قالب روشن و تمیز مناسب مطب و مراکز درمانی",
        preview_img: "theme10.png",
        is_dark: false,
        layout_kind: "clean",
        accent_default: "#0d9488",
    },
    ThemeMeta {
        id: "11",
        label: "Theme 11 — Consultant",
        name_fa: "قالب ۱۱ — مشاور",
        category: "coaches",
        description_fa: "ستون کناری معرفی و بخش‌بندی شفاف خدمات مشاوره",
        preview_img: "theme11.png",
        is_dark: false,
        layout_kind: "sidebar",
        accent_default: "#0f766e",
    },
    ThemeMeta {
        id: "12",
        label: "Theme 12 — Modern Agency",
        name_fa: "قالب ۱۲ — آژانس مدرن",
        category: "tech",
        description_fa: "چیدمان تیره آژانسی با کارت‌های نمونه‌کار",
        preview_img: "theme12.png",
        is_dark: true,
        layout_kind: "bento",
        accent_default: "#22d3ee",
    },
];

pub static VCARD_TEMPLATES: &[VcardTemplateMeta] = &[
    VcardTemplateMeta { id: 11, label: "vCard 11 — Doctors & Clinics", name_fa: "کارت ویزیت پزشک و کلینیک", category: "doctors", description_fa: "کارت دیجیتال مطب با آدرس، شماره تماس، ذخیره مخاطب و رزرو نوبت آنلاین", is_dark: false, accent_default: "#0f766e" },
    VcardTemplateMeta { id: 12, label: "vCard 12 — Beauty & Hair Salon", name_fa: "کارت ویزیت سالن زیبایی و آرایشگاه", category: "beauty", description_fa: "طراحی رزگلد لوکس با نمایش خدمات زیبایی، گالری و رزرو وقت", is_dark: false, accent_default: "#be185d" },
    VcardTemplateMeta { id: 13, label: "vCard 13 — Coach & Psychologist", name_fa: "کارت ویزیت مشاور و روانشناس", category: "coaches", description_fa: "کارت ویزیت آرام و اعتمادساز با مدارک، معرفی و لینک رزرو جلسه", is_dark: false, accent_default: "#0d9488" },
    VcardTemplateMeta { id: 14, label: "vCard 14 — Tech & Freelancer", name_fa: "کارت ویزیت برنامه‌نویس و طراح", category: "tech", description_fa: "کارت تیره بنتو با پیوند گیت‌هاب، نمونه‌کارها و تماس سریع", is_dark: true, accent_default: "#38bdf8" },
    VcardTemplateMeta { id: 15, label: "vCard 15 — Social-Commerce Bio-Link", name_fa: "بیولینک فروشگاه اینستاگرام و تلگرام", category: "commerce", description_fa: "بیولینک فروشگاهی با دسترسی مستقیم تلگرام، اینستاگرام، واتساپ و محصولات", is_dark: false, accent_default: "#e11d48" },
    VcardTemplateMeta { id: 16, label: "vCard 16 — Services, Legal & Real Estate", name_fa: "کارت ویزیت وکیل، املاک و خدمات", category: "services", description_fa: "کارت رسمی سرمه‌ای و طلایی برای تماس مستقیم و مسیریابی دفتر", is_dark: false, accent_default: "#1e3a8a" },
    VcardTemplateMeta { id: 1, label: "vCard 1 — Classic Card", name_fa: "کارت ۱ — کلاسیک", category: "general", description_fa: "طراحی روشن و کلاسیک با نوار تماس سریع", is_dark: false, accent_default: "#2563eb" },
    VcardTemplateMeta { id: 2, label: "vCard 2 — Obsidian Dark", name_fa: "کارت ۲ — ابسیدین تیره", category: "general", description_fa: "کارت دیجیتال تیره با کنتراست مدرن", is_dark: true, accent_default: "#38bdf8" },
    VcardTemplateMeta { id: 3, label: "vCard 3 — Crisp Border", name_fa: "کارت ۳ — حاشیه شفاف", category: "general", description_fa: "مینیمال سفید با خط رنگی برند", is_dark: false, accent_default: "#0f766e" },
    VcardTemplateMeta { id: 4, label: "vCard 4 — Aqua Radial", name_fa: "کارت ۴ — شعاعی فیروزه‌ای", category: "general", description_fa: "پس‌زمینه گرادینت ملایم و گوشه‌های گرد", is_dark: false, accent_default: "#0891b2" },
    VcardTemplateMeta { id: 5, label: "vCard 5 — Royal Split", name_fa: "کارت ۵ — دوگانه رویال", category: "general", description_fa: "هدر ترکیبی حرفه‌ای برای مدیران", is_dark: false, accent_default: "#7c3aed" },
    VcardTemplateMeta { id: 6, label: "vCard 6 — Rose Soft", name_fa: "کارت ۶ — رز ملایم", category: "general", description_fa: "رنگ‌پردازی گرم و لطیف برای برندهای شخصی", is_dark: false, accent_default: "#e11d48" },
    VcardTemplateMeta { id: 7, label: "vCard 7 — Neon Indigo", name_fa: "کارت ۷ — نئون نیلی", category: "general", description_fa: "تم تیره با هاله نوری نیلی", is_dark: true, accent_default: "#818cf8" },
    VcardTemplateMeta { id: 8, label: "vCard 8 — Minimal Paper", name_fa: "کارت ۸ — کاغذ مینیمال", category: "general", description_fa: "سبک تایپوگرافی تمیز و ساده", is_dark: false, accent_default: "#334155" },
    VcardTemplateMeta { id: 9, label: "vCard 9 — Emerald Glass", name_fa: "کارت ۹ — شیشه‌ای زمردی", category: "general", description_fa: "حس شیشه‌ای مات با رنگ سبز زمردی", is_dark: false, accent_default: "#059669" },
    VcardTemplateMeta { id: 10, label: "vCard 10 — Sky Executive", name_fa: "کارت ۱۰ — اجرایی آسمانی", category: "general", description_fa: "طراحی ساختاریافته و رسمی", is_dark: false, accent_default: "#0284c7" },
];

pub static CV_TEMPLATES: &[CvTemplateMeta] = &[
    CvTemplateMeta { id: 3, label: "CV 3 — Medical & Clinical", name_fa: "رزومه پزشکی و بالینی", category: "doctors", description_fa: "رزومه استاندارد پزشکان و کادر درمان با بخش سوابق بیمارستانی و مقالات", is_dark_sidebar: false, accent_default: "#0f766e" },
    CvTemplateMeta { id: 4, label: "CV 4 — Beauty & Stylist", name_fa: "رزومه آرایشگری و زیبایی", category: "beauty", description_fa: "رزومه شیک با تاکید بر مدارک فنی‌حرفه‌ای، دوره‌ها و تخصص‌های زیبایی", is_dark_sidebar: false, accent_default: "#be185d" },
    CvTemplateMeta { id: 5, label: "CV 5 — Coach & Psychologist", name_fa: "رزومه مربی و روانشناس", category: "coaches", description_fa: "ساختار خوانا و متعادل برای ارائه پروانه‌های تخصصی و کارگاه‌ها", is_dark_sidebar: false, accent_default: "#0d9488" },
    CvTemplateMeta { id: 6, label: "CV 6 — Tech & Developer", name_fa: "رزومه مهندسی و فناوری", category: "tech", description_fa: "رزومه ATS-پسند دو ستونه با هدر تیره و نمایش مهارت‌های فنی", is_dark_sidebar: true, accent_default: "#2563eb" },
    CvTemplateMeta { id: 7, label: "CV 7 — Business & Growth", name_fa: "رزومه فروش، بازاریابی و کسب‌وکار", category: "commerce", description_fa: "رزومه متمرکز بر دستاوردهای عددی، مدیریت فروش و برندینگ", is_dark_sidebar: false, accent_default: "#e11d48" },
    CvTemplateMeta { id: 8, label: "CV 8 — Legal, Real Estate & Services", name_fa: "رزومه حقوقی، املاک و خدمات", category: "services", description_fa: "رزومه رسمی اداری فارسی مناسب وکلا، مشاوران و کارشناسان رسمی", is_dark_sidebar: true, accent_default: "#1e3a8a" },
    CvTemplateMeta { id: 1, label: "CV 1 — Classic Executive Two-Column", name_fa: "رزومه ۱ — کلاسیک دو ستونه", category: "general", description_fa: "چیدمان کلاسیک دو ستونه مناسب چاپ A4 و فایل PDF", is_dark_sidebar: false, accent_default: "#2563eb" },
    CvTemplateMeta { id: 2, label: "CV 2 — Modern Dark Sidebar", name_fa: "رزومه ۲ — سایدبار تیره مدرن", category: "general", description_fa: "سایدبار تیره حرفه‌ای با تایم‌لاین تمیز و چاپی", is_dark_sidebar: true, accent_default: "#0f766e" },
];

pub fn normalize_theme_id(raw: Option<&str>) -> &'static str {
    let key = raw.unwrap_or("1").trim().to_lowercase();
    for t in PROFILE_THEMES {
        if t.id == key {
            return t.id;
        }
    }
    match key.as_str() {
        "home_two" => "2",
        "home_three" => "3",
        "home_four" => "4",
        "home_five" => "5",
        "home_six" => "6",
        "home_seven" => "7",
        "home_eight" => "8",
        "home_nine" => "9",
        "home_ten" => "10",
        "home_eleven" => "11",
        "home_twelve" => "12",
        _ => "1",
    }
}

pub fn find_theme(raw: Option<&str>) -> &'static ThemeMeta {
    let id = normalize_theme_id(raw);
    PROFILE_THEMES
        .iter()
        .find(|t| t.id == id)
        .unwrap_or(&PROFILE_THEMES[8])
}

#[allow(dead_code)]
pub fn find_vcard_template(id: i64) -> &'static VcardTemplateMeta {
    let clamped = id.clamp(1, 16);
    VCARD_TEMPLATES
        .iter()
        .find(|v| v.id == clamped)
        .unwrap_or(&VCARD_TEMPLATES[6])
}

#[allow(dead_code)]
pub fn find_cv_template(id: i64) -> &'static CvTemplateMeta {
    let clamped = id.clamp(1, 8);
    CV_TEMPLATES
        .iter()
        .find(|c| c.id == clamped)
        .unwrap_or(&CV_TEMPLATES[6])
}

pub fn category_meta(slug: &str) -> &'static ThemeCategory {
    THEME_CATEGORIES
        .iter()
        .find(|c| c.slug == slug)
        .unwrap_or(&THEME_CATEGORIES[6])
}

/// Generate distinct responsive CSS for all 20 profile themes (`light`, `dark`, `1..=12`, and 6 Iranian categories).
pub fn profile_theme_css(theme_id: &str, accent: &str) -> String {
    let meta = find_theme(Some(theme_id));
    let (bg, card, text, muted, border) = match meta.layout_kind {
        "dr-clinic" => ("#f0fdfa", "#ffffff", "#0f172a", "#475569", "#ccfbf1"),
        "beauty-studio" => ("#fff8f6", "#ffffff", "#291820", "#7c5c67", "#f5d0da"),
        "coach-mentor" => ("#f5f7f6", "#ffffff", "#14222b", "#526570", "#d5e2df"),
        "tech-bento" => ("#070b14", "#111827", "#f8fafc", "#94a3b8", "#1f2937"),
        "bio-shop" => ("#fdf2f8", "#ffffff", "#18181b", "#52525b", "#fbcfe8"),
        "pro-services" => ("#f4f6fa", "#ffffff", "#0f172a", "#475569", "#cbd5e1"),
        _ if meta.is_dark => ("#0b1120", "#131c31", "#f1f5f9", "#94a3b8", "#1e293b"),
        _ => ("#f8fafc", "#ffffff", "#0f172a", "#64748b", "#e2e8f0"),
    };

    let layout_css = match meta.layout_kind {
        "dr-clinic" => format!(
            ".hero{{background:linear-gradient(135deg,#ffffff 0%,#e6fffa 100%);color:{text};padding:52px 24px;border-bottom:1px solid {border};display:flex;flex-wrap:wrap;align-items:center;justify-content:center;gap:28px;text-align:start}}\
             .avatar{{border-color:{accent};box-shadow:0 12px 30px rgba(15,118,110,.15)}}\
             .hero h1{{color:#0f172a;margin:0 0 6px;font-weight:800}}\
             .pill-row{{display:flex;flex-wrap:wrap;gap:8px;margin:10px 0}}\
             .pill{{background:#ccfbf1;color:#0f766e;padding:4px 12px;border-radius:999px;font-size:12.5px;font-weight:600}}\
             .cta-primary{{display:inline-flex;align-items:center;gap:8px;background:{accent};color:#fff;padding:11px 22px;border-radius:12px;text-decoration:none;font-weight:700;font-size:14px;box-shadow:0 10px 24px rgba(15,118,110,.22);transition:transform .12s ease-out}}\
             .cta-primary:active{{transform:scale(0.97)}}\
             .nav-sub a{{color:{accent};border:1px solid {border};background:#fff}}\
             .card{{border-radius:18px;box-shadow:0 6px 20px rgba(15,23,42,.04)}}"
        ),
        "beauty-studio" => format!(
            ".hero{{background:radial-gradient(circle at top start,#ffe4e6,#fff1f2 55%,#fff8f6 100%);color:{text};padding:58px 24px;text-align:center;border-bottom:1px solid {border}}}\
             .avatar{{border-color:#e11d48;box-shadow:0 14px 32px rgba(190,24,93,.16)}}\
             .pill-row{{display:flex;flex-wrap:wrap;justify-content:center;gap:8px;margin:10px 0}}\
             .pill{{background:#fce7f3;color:#9d174d;padding:4px 12px;border-radius:999px;font-size:12.5px;font-weight:600}}\
             .cta-primary{{display:inline-flex;align-items:center;gap:8px;background:linear-gradient(135deg,{accent},#db2777);color:#fff;padding:11px 24px;border-radius:999px;text-decoration:none;font-weight:700;font-size:14px;box-shadow:0 10px 24px rgba(190,24,93,.22)}}\
             .nav-sub a{{color:#9d174d;border:1px solid #fbcfe8;background:rgba(255,255,255,.8);backdrop-filter:blur(8px)}}\
             .card{{border-radius:20px;box-shadow:0 8px 24px rgba(190,24,93,.05)}}"
        ),
        "coach-mentor" => format!(
            ".hero{{background:linear-gradient(160deg,#0f172a 0%,#134e4a 100%);color:#f8fafc;padding:60px 24px;text-align:center}}\
             .avatar{{border-color:rgba(255,255,255,.4)}}\
             .pill-row{{display:flex;flex-wrap:wrap;justify-content:center;gap:8px;margin:10px 0}}\
             .pill{{background:rgba(255,255,255,.14);color:#ecfeff;padding:4px 12px;border-radius:999px;font-size:12.5px;font-weight:600}}\
             .cta-primary{{display:inline-flex;align-items:center;gap:8px;background:#14b8a6;color:#042f2e;padding:11px 24px;border-radius:12px;text-decoration:none;font-weight:700;font-size:14px}}\
             .nav-sub a{{color:#ecfeff;border:1px solid rgba(255,255,255,.28);background:rgba(255,255,255,.08)}}\
             .card{{border-radius:16px;border-inline-start:4px solid {accent}}}"
        ),
        "tech-bento" => format!(
            ".hero{{background:radial-gradient(circle at 20% 20%,rgba(56,189,248,.18),transparent 50%),#0b1120;color:#f8fafc;padding:56px 24px;text-align:center;border-bottom:1px solid #1e293b}}\
             .avatar{{border-color:{accent};box-shadow:0 0 0 6px rgba(56,189,248,.12)}}\
             .pill-row{{display:flex;flex-wrap:wrap;justify-content:center;gap:8px;margin:10px 0}}\
             .pill{{background:#1e293b;color:#7dd3fc;border:1px solid #334155;padding:4px 12px;border-radius:8px;font-size:12px;font-weight:600}}\
             .cta-primary{{display:inline-flex;align-items:center;gap:8px;background:{accent};color:#082f49;padding:10px 20px;border-radius:10px;text-decoration:none;font-weight:700;font-size:14px}}\
             .grid{{grid-template-columns:repeat(auto-fill,minmax(240px,1fr));gap:14px}}\
             .card{{border-radius:20px;background:rgba(17,24,39,.9);border:1px solid #1f2937;transition:transform .14s ease-out}}\
             .card:hover{{transform:translateY(-2px);border-color:{accent}}}\
             .nav-sub a{{color:#e2e8f0;border:1px solid #334155;background:#0f172a}}"
        ),
        "bio-shop" => format!(
            ".wrap{{max-width:680px}}\
             .hero{{background:linear-gradient(135deg,{accent},#9333ea);color:#fff;padding:48px 20px;text-align:center;border-radius:0 0 32px 32px}}\
             .pill-row{{display:flex;flex-wrap:wrap;justify-content:center;gap:8px;margin:10px 0}}\
             .pill{{background:rgba(255,255,255,.18);color:#fff;padding:4px 12px;border-radius:999px;font-size:12.5px;font-weight:600}}\
             .cta-primary{{display:inline-flex;align-items:center;gap:8px;background:#fff;color:{accent};padding:11px 24px;border-radius:999px;text-decoration:none;font-weight:800;font-size:14px;box-shadow:0 8px 20px rgba(0,0,0,.15)}}\
             .nav-sub a{{color:#fff;border:1px solid rgba(255,255,255,.35);background:rgba(255,255,255,.12)}}\
             .grid{{grid-template-columns:1fr}}\
             .card{{border-radius:18px;box-shadow:0 8px 24px rgba(15,23,42,.05)}}"
        ),
        "pro-services" => format!(
            ".hero{{background:linear-gradient(135deg,#0f172a 0%,#1e3a8a 100%);color:#f8fafc;padding:54px 24px;text-align:center;border-bottom:4px solid #d97706}}\
             .avatar{{border-color:#fbbf24}}\
             .pill-row{{display:flex;flex-wrap:wrap;justify-content:center;gap:8px;margin:10px 0}}\
             .pill{{background:rgba(251,191,36,.16);color:#fde68a;border:1px solid rgba(251,191,36,.35);padding:4px 12px;border-radius:8px;font-size:12.5px;font-weight:600}}\
             .cta-primary{{display:inline-flex;align-items:center;gap:8px;background:#d97706;color:#fff;padding:11px 22px;border-radius:10px;text-decoration:none;font-weight:700;font-size:14px}}\
             .nav-sub a{{color:#f8fafc;border:1px solid rgba(255,255,255,.3);background:rgba(255,255,255,.08)}}\
             .card{{border-radius:12px;border-top:3px solid {accent}}}"
        ),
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
             h1,h2,h3{{font-family:Vazirmatn,Georgia,serif}}\
             .nav-sub a{{color:{text};border:1px solid {border}}}\
             .card{{border-radius:2px;border-inline-start:3px solid {accent}}}"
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
         body{{margin:0;font-family:'Vazirmatn','Plus Jakarta Sans',system-ui,-apple-system,sans-serif;background:var(--bg);color:var(--text);line-height:1.7;-webkit-font-smoothing:antialiased}}\
         [dir=\"rtl\"] body,[dir=\"rtl\"] h1,[dir=\"rtl\"] h2,[dir=\"rtl\"] h3{{letter-spacing:0}}\
         .avatar{{width:118px;height:118px;border-radius:50%;object-fit:cover;border:4px solid rgba(255,255,255,.35);margin-bottom:12px}}\
         .avatar-fallback{{width:118px;height:118px;border-radius:50%;display:inline-grid;place-items:center;font-size:36px;font-weight:800;background:rgba(255,255,255,.18);color:inherit;border:4px solid rgba(255,255,255,.35);margin-bottom:12px}}\
         .wrap{{max-width:1060px;margin:0 auto;padding:34px 20px}}\
         .grid{{display:grid;grid-template-columns:repeat(auto-fill,minmax(260px,1fr));gap:16px}}\
         .card{{background:var(--card);border:1px solid var(--border);border-radius:14px;padding:18px}}\
         .pf img{{width:100%;height:180px;object-fit:cover;border-radius:10px;margin-bottom:10px}}\
         .skill{{margin-bottom:12px}}.skill-top{{display:flex;justify-content:space-between;font-size:14px;margin-bottom:4px}}\
         .bar{{height:8px;background:var(--border);border-radius:99px;overflow:hidden}}.bar div{{height:100%;background:var(--accent)}}\
         .soc{{display:inline-block;color:inherit;border:1px solid currentColor;opacity:.88;padding:5px 12px;border-radius:99px;margin:4px;text-decoration:none;font-size:12.5px}}\
         .nav-sub{{margin-top:16px;display:flex;flex-wrap:wrap;justify-content:center;gap:8px}}\
         .nav-sub a{{padding:7px 15px;border-radius:99px;text-decoration:none;font-size:13px;font-weight:600;transition:transform .1s ease-out}}\
         .nav-sub a:active{{transform:scale(0.97)}}\
         .cta-primary{{display:inline-flex;align-items:center;gap:8px;background:var(--accent);color:#fff;padding:11px 22px;border-radius:12px;text-decoration:none;font-weight:700;font-size:14px;border:1px solid rgba(255,255,255,.3);box-shadow:0 8px 20px rgba(15,23,42,.18);transition:transform .12s ease-out}}\
         .cta-primary:active{{transform:scale(0.97)}}\
         .wm-badge{{position:fixed;bottom:16px;inset-inline-end:16px;background:var(--accent);color:#fff;padding:8px 14px;border-radius:999px;font-size:12px;font-weight:600;text-decoration:none;box-shadow:0 6px 18px rgba(0,0,0,.18);z-index:50}}\
         .muted{{color:var(--muted);font-size:13px}}h2{{margin:36px 0 14px;border-bottom:2px solid var(--accent);display:inline-block;padding-bottom:4px}}\
         footer{{text-align:center;color:var(--muted);padding:30px 20px;font-size:13px;border-top:1px solid var(--border);margin-top:40px}}\
         @media(prefers-reduced-motion:reduce){{*{{transition:none!important;animation:none!important}}}}\
         {layout_css}"
    )
}

/// Distinct modern CSS for vCard templates `1..=16`.
pub fn vcard_template_css(template: i64, accent: &str) -> String {
    let t = template.clamp(1, 16);
    let (bg, card, text, muted, border, radius, header_style, pill_bg) = match t {
        11 => (
            "linear-gradient(180deg,#ecfeff 0%,#f8fafc 100%)",
            "#ffffff",
            "#0f172a",
            "#475569",
            "#ccfbf1",
            "24px",
            format!("background:linear-gradient(135deg,{accent},#0f766e);color:#fff"),
            "#ccfbf1",
        ),
        12 => (
            "linear-gradient(180deg,#fff1f2 0%,#fff8f6 100%)",
            "#ffffff",
            "#291820",
            "#7c5c67",
            "#fbcfe8",
            "26px",
            format!("background:linear-gradient(135deg,{accent},#be185d);color:#fff"),
            "#fce7f3",
        ),
        13 => (
            "linear-gradient(180deg,#f0fdfa 0%,#f1f5f9 100%)",
            "#ffffff",
            "#0f172a",
            "#475569",
            "#cbd5e1",
            "22px",
            format!("background:linear-gradient(135deg,#0f172a,{accent});color:#fff"),
            "#e0f2fe",
        ),
        14 => (
            "#070b14",
            "#111827",
            "#f8fafc",
            "#94a3b8",
            "#1f2937",
            "22px",
            format!("background:radial-gradient(circle at top right,{accent}44,#0f172a 70%);color:#f8fafc;border-bottom:1px solid #1f2937"),
            "#1e293b",
        ),
        15 => (
            "linear-gradient(160deg,#fdf2f8,#fef3c7 120%)",
            "#ffffff",
            "#18181b",
            "#52525b",
            "#f4d0e0",
            "28px",
            format!("background:linear-gradient(135deg,{accent},#9333ea);color:#fff"),
            "#fae8ff",
        ),
        16 => (
            "#f1f5f9",
            "#ffffff",
            "#0f172a",
            "#475569",
            "#cbd5e1",
            "18px",
            format!("background:linear-gradient(135deg,#0f172a,{accent});color:#fff;border-bottom:4px solid #d97706"),
            "#fef3c7",
        ),
        2 | 7 => (
            "#0b1120",
            "#131c31",
            "#f8fafc",
            "#94a3b8",
            "#1e293b",
            "22px",
            format!("background:linear-gradient(135deg,{accent},#020617);color:#fff"),
            "#1e293b",
        ),
        3 | 8 => (
            "#f8fafc",
            "#ffffff",
            "#0f172a",
            "#64748b",
            "#e2e8f0",
            "14px",
            format!("background:#ffffff;color:{accent};border-bottom:4px solid {accent}"),
            "#f1f5f9",
        ),
        4 | 9 => (
            "#ecfeff",
            "#ffffff",
            "#0f172a",
            "#475569",
            "#cffafe",
            "26px",
            format!("background:radial-gradient(circle at top,{accent},#0f172a);color:#fff"),
            "#cffafe",
        ),
        5 | 10 => (
            "#faf5ff",
            "#ffffff",
            "#0f172a",
            "#475569",
            "#e9d5ff",
            "18px",
            format!("background:linear-gradient(90deg,{accent},#1e293b);color:#fff"),
            "#f3e8ff",
        ),
        6 => (
            "#fff1f2",
            "#ffffff",
            "#0f172a",
            "#64748b",
            "#fecdd3",
            "24px",
            format!("background:linear-gradient(135deg,#fb7185,{accent});color:#fff"),
            "#ffe4e6",
        ),
        _ => (
            "#f1f5f9",
            "#ffffff",
            "#0f172a",
            "#64748b",
            "#e2e8f0",
            "20px",
            format!("background:linear-gradient(135deg,{accent},#0f172a);color:#fff"),
            "#eff6ff",
        ),
    };

    format!(
        ":root{{--accent:{accent};--card:{card};--text:{text};--muted:{muted};--border:{border};--pill:{pill_bg}}}\
         *{{box-sizing:border-box}}\
         body{{margin:0;min-height:100vh;display:flex;align-items:flex-start;justify-content:center;background:{bg};color:var(--text);font-family:'Vazirmatn','Plus Jakarta Sans',system-ui,sans-serif;padding:24px 14px;-webkit-font-smoothing:antialiased}}\
         .vcard{{background:var(--card);border:1px solid var(--border);border-radius:{radius};max-width:460px;width:100%;overflow:hidden;box-shadow:0 24px 60px rgba(15,23,42,.14)}}\
         .cover{{{header_style};padding:30px 22px 24px;text-align:center;position:relative;background-size:cover;background-position:center}}\
         .vc-avatar{{width:92px;height:92px;border-radius:50%;object-fit:cover;border:3px solid rgba(255,255,255,.85);box-shadow:0 8px 24px rgba(0,0,0,.22);margin-bottom:10px;background:rgba(255,255,255,.2)}}\
         .vc-initials{{width:92px;height:92px;border-radius:50%;display:inline-grid;place-items:center;font-size:28px;font-weight:800;border:3px solid rgba(255,255,255,.8);background:rgba(255,255,255,.18);margin-bottom:10px}}\
         .cover h1{{margin:0 0 4px;font-size:21px;font-weight:800}}\
         .cover p{{margin:0;font-size:13.5px;opacity:.92}}\
         .actions{{display:grid;grid-template-columns:repeat(auto-fit,minmax(92px,1fr));gap:8px;padding:14px 18px;border-bottom:1px solid var(--border)}}\
         .act{{display:flex;flex-direction:column;align-items:center;justify-content:center;gap:4px;padding:10px 6px;border-radius:12px;background:var(--pill);color:var(--text);text-decoration:none;font-size:12px;font-weight:700;border:0;cursor:pointer;font-family:inherit;transition:transform .1s ease-out}}\
         .act:active{{transform:scale(0.96)}}\
         .act-primary{{background:var(--accent);color:#fff;grid-column:1 / -1;flex-direction:row;padding:12px;font-size:14px}}\
         .body{{padding:18px 20px}}\
         .intro{{margin:0 0 14px;color:var(--muted);font-size:13.5px;line-height:1.7}}\
         .row{{padding:10px 0;border-bottom:1px solid var(--border);font-size:13.5px;display:flex;justify-content:space-between;align-items:center;gap:12px}}\
         .row:last-child{{border-bottom:0}}\
         .row strong{{color:var(--muted);font-weight:600;font-size:12.5px}}\
         .row a,.row span{{color:var(--text);text-decoration:none;word-break:break-word;text-align:end}}\
         .sec-title{{margin:20px 0 10px;font-size:14px;font-weight:800;color:var(--accent)}}\
         .mini-card{{border:1px solid var(--border);border-radius:14px;padding:12px;margin-bottom:10px}}\
         .mini-card h4{{margin:0 0 4px;font-size:14px}}\
         .mini-card p{{margin:0;color:var(--muted);font-size:12.5px}}\
         .info-links{{display:flex;flex-direction:column;gap:8px;margin-top:14px}}\
         .info-link{{display:flex;align-items:center;justify-content:space-between;padding:10px 12px;border-radius:12px;border:1px solid var(--border);text-decoration:none;color:var(--text);font-size:13px;font-weight:600}}\
         .info-dot{{width:10px;height:10px;border-radius:50%;display:inline-block;margin-inline-end:8px}}\
         .modal-backdrop{{position:fixed;inset:0;background:rgba(15,23,42,.55);backdrop-filter:blur(6px);display:none;place-items:center;padding:18px;z-index:60}}\
         .modal-backdrop.open{{display:grid}}\
         .modal-box{{background:#fff;color:#0f172a;border-radius:20px;padding:22px;max-width:340px;width:100%;text-align:center}}\
         .toast{{position:fixed;bottom:18px;left:50%;transform:translateX(-50%);background:#0f172a;color:#fff;padding:9px 16px;border-radius:999px;font-size:12.5px;display:none;z-index:70}}\
         @media(prefers-reduced-motion:reduce){{*{{transition:none!important}}}}"
    )
}

/// Distinct print-ready A4 CSS for CV templates `1..=8`.
pub fn cv_template_css(template: i64, accent: &str) -> String {
    let t = template.clamp(1, 8);
    let is_dark_side = matches!(t, 2 | 6 | 8);
    let (sheet_bg, side_bg, side_text, header_style) = match t {
        3 => ("#ffffff", "#f0fdfa", "#0f172a", format!("border-top:6px solid {accent}")),
        4 => ("#ffffff", "#fff1f2", "#291820", format!("border-top:6px solid {accent}")),
        5 => ("#ffffff", "#f0fdfa", "#134e4a", format!("border-top:6px solid {accent}")),
        6 => ("#ffffff", "#0f172a", "#f8fafc", format!("border-top:6px solid {accent}")),
        7 => ("#ffffff", "#fef2f2", "#18181b", format!("border-top:6px solid {accent}")),
        8 => ("#ffffff", "#0f172a", "#f8fafc", "border-top:6px solid #d97706".to_string()),
        2 => ("#ffffff", "#0f172a", "#f8fafc", format!("border-top:6px solid {accent}")),
        _ => ("#ffffff", "#f8fafc", "#0f172a", format!("border-top:6px solid {accent}")),
    };

    let side_heading_color = if is_dark_side { "#f8fafc" } else { accent };
    let side_muted = if is_dark_side { "#cbd5e1" } else { "#475569" };

    format!(
        ":root{{--accent:{accent}}}\
         *{{box-sizing:border-box}}\
         body{{margin:0;background:#e2e8f0;color:#0f172a;font-family:'Vazirmatn','Plus Jakarta Sans',system-ui,sans-serif;padding:24px 14px;line-height:1.65}}\
         .toolbar{{max-width:880px;margin:0 auto 14px;display:flex;justify-content:space-between;align-items:center;gap:10px;background:rgba(255,255,255,.88);backdrop-filter:blur(12px);padding:10px 16px;border-radius:14px;border:1px solid #cbd5e1}}\
         .toolbar a,.toolbar button{{background:var(--accent);color:#fff;border:0;padding:8px 14px;border-radius:9px;font:inherit;font-size:13px;font-weight:700;cursor:pointer;text-decoration:none}}\
         .toolbar .btn-light{{background:#fff;color:#0f172a;border:1px solid #cbd5e1}}\
         .sheet{{max-width:880px;margin:0 auto;background:{sheet_bg};display:grid;grid-template-columns:270px 1fr;min-height:760px;box-shadow:0 16px 40px rgba(15,23,42,.12);border-radius:14px;overflow:hidden;{header_style}}}\
         .side{{background:{side_bg};color:{side_text};padding:28px 22px}}\
         .side h1{{margin:0 0 4px;font-size:21px;font-weight:800;color:{side_heading_color}}}\
         .side .occ{{margin:0 0 16px;font-size:13.5px;color:{side_muted};font-weight:600}}\
         .side .cv-avatar{{width:94px;height:94px;border-radius:50%;object-fit:cover;border:3px solid var(--accent);margin-bottom:12px}}\
         .side .cv-initials{{width:94px;height:94px;border-radius:50%;display:inline-grid;place-items:center;font-size:28px;font-weight:800;background:var(--accent);color:#fff;margin-bottom:12px}}\
         .side h3{{margin:18px 0 8px;font-size:13px;text-transform:uppercase;letter-spacing:.03em;color:{side_heading_color};border-bottom:1px solid rgba(148,163,184,.3);padding-bottom:4px}}\
         [dir=\"rtl\"] .side h3{{letter-spacing:0}}\
         .contact-item{{font-size:12.5px;margin:6px 0;color:{side_muted};word-break:break-word;display:flex;align-items:center;gap:8px}}\
         .contact-dot{{width:8px;height:8px;border-radius:50%;flex-shrink:0}}\
         .main{{padding:30px 32px}}\
         .sec{{margin-bottom:22px;break-inside:avoid}}\
         .sec h2{{margin:0 0 12px;font-size:16px;font-weight:800;color:var(--accent);border-bottom:2px solid var(--accent);display:inline-block;padding-bottom:3px}}\
         .entry{{margin-bottom:12px;break-inside:avoid}}\
         .entry.timeline{{border-inline-start:3px solid var(--accent);padding-inline-start:12px}}\
         .entry-dur{{font-size:12px;color:#64748b;font-weight:600}}\
         .entry-title{{font-size:14.5px;font-weight:700;color:#0f172a}}\
         .entry-sub{{font-size:13px;color:var(--accent);font-weight:600}}\
         .entry-desc{{font-size:13px;color:#334155;white-space:pre-line;margin-top:4px}}\
         @media(max-width:740px){{.sheet{{grid-template-columns:1fr}}}}\
         @page{{size:A4;margin:12mm}}\
         @media print{{body{{background:#fff;padding:0}}.toolbar{{display:none!important}}.sheet{{box-shadow:none;border-radius:0;max-width:100%}}}}"
    )
}

/// Pure-Rust SVG miniature preview for Profile Themes (zero external files needed).
pub fn theme_preview_svg(meta: &ThemeMeta) -> String {
    let (bg, card, text, bar) = if meta.is_dark {
        ("#0f172a", "#1e293b", "#f8fafc", "#334155")
    } else {
        ("#f8fafc", "#ffffff", "#0f172a", "#e2e8f0")
    };
    let acc = meta.accent_default;
    let body = match meta.layout_kind {
        "sidebar" => format!(
            "<rect x=\"0\" y=\"0\" width=\"76\" height=\"140\" fill=\"#0f172a\"/>\
             <circle cx=\"38\" cy=\"34\" r=\"16\" fill=\"{acc}\"/>\
             <rect x=\"16\" y=\"60\" width=\"44\" height=\"6\" rx=\"3\" fill=\"#e2e8f0\"/>\
             <rect x=\"18\" y=\"74\" width=\"40\" height=\"5\" rx=\"2.5\" fill=\"#475569\"/>\
             <rect x=\"90\" y=\"16\" width=\"136\" height=\"46\" rx=\"8\" fill=\"{card}\" stroke=\"{bar}\"/>\
             <rect x=\"90\" y=\"72\" width=\"64\" height=\"52\" rx=\"8\" fill=\"{card}\" stroke=\"{bar}\"/>\
             <rect x=\"162\" y=\"72\" width=\"64\" height=\"52\" rx=\"8\" fill=\"{card}\" stroke=\"{bar}\"/>"
        ),
        "tech-bento" | "bento" => format!(
            "<rect x=\"12\" y=\"12\" width=\"216\" height=\"42\" rx=\"10\" fill=\"{acc}\"/>\
             <circle cx=\"34\" cy=\"33\" r=\"12\" fill=\"#ffffff\" fill-opacity=\"0.85\"/>\
             <rect x=\"54\" y=\"25\" width=\"82\" height=\"7\" rx=\"3.5\" fill=\"#ffffff\"/>\
             <rect x=\"54\" y=\"37\" width=\"54\" height=\"5\" rx=\"2.5\" fill=\"#ffffff\" fill-opacity=\"0.75\"/>\
             <rect x=\"12\" y=\"62\" width=\"104\" height=\"32\" rx=\"8\" fill=\"{card}\" stroke=\"{bar}\"/>\
             <rect x=\"124\" y=\"62\" width=\"104\" height=\"32\" rx=\"8\" fill=\"{card}\" stroke=\"{bar}\"/>\
             <rect x=\"12\" y=\"100\" width=\"68\" height=\"28\" rx=\"8\" fill=\"{card}\" stroke=\"{bar}\"/>\
             <rect x=\"86\" y=\"100\" width=\"68\" height=\"28\" rx=\"8\" fill=\"{card}\" stroke=\"{bar}\"/>\
             <rect x=\"160\" y=\"100\" width=\"68\" height=\"28\" rx=\"8\" fill=\"{card}\" stroke=\"{bar}\"/>"
        ),
        "bio-shop" => format!(
            "<rect x=\"52\" y=\"10\" width=\"136\" height=\"120\" rx=\"18\" fill=\"{card}\" stroke=\"{bar}\"/>\
             <rect x=\"52\" y=\"10\" width=\"136\" height=\"44\" rx=\"14\" fill=\"{acc}\"/>\
             <circle cx=\"120\" cy=\"42\" r=\"14\" fill=\"#ffffff\"/>\
             <rect x=\"74\" y=\"64\" width=\"92\" height=\"14\" rx=\"7\" fill=\"{acc}\" fill-opacity=\"0.16\"/>\
             <rect x=\"74\" y=\"84\" width=\"92\" height=\"14\" rx=\"7\" fill=\"{bar}\"/>\
             <rect x=\"74\" y=\"104\" width=\"92\" height=\"14\" rx=\"7\" fill=\"{bar}\"/>"
        ),
        _ => format!(
            "<rect x=\"0\" y=\"0\" width=\"240\" height=\"54\" fill=\"{acc}\"/>\
             <circle cx=\"120\" cy=\"36\" r=\"18\" fill=\"#ffffff\"/>\
             <rect x=\"72\" y=\"62\" width=\"96\" height=\"8\" rx=\"4\" fill=\"{text}\" fill-opacity=\"0.8\"/>\
             <rect x=\"16\" y=\"80\" width=\"64\" height=\"44\" rx=\"8\" fill=\"{card}\" stroke=\"{bar}\"/>\
             <rect x=\"88\" y=\"80\" width=\"64\" height=\"44\" rx=\"8\" fill=\"{card}\" stroke=\"{bar}\"/>\
             <rect x=\"160\" y=\"80\" width=\"64\" height=\"44\" rx=\"8\" fill=\"{card}\" stroke=\"{bar}\"/>"
        ),
    };
    format!(
        "<svg viewBox=\"0 0 240 140\" xmlns=\"http://www.w3.org/2000/svg\" role=\"img\" aria-label=\"{}\" style=\"width:100%;height:140px;display:block;border-radius:10px;background:{bg}\">{body}</svg>",
        meta.label,
    )
}

#[allow(dead_code)]
pub fn vcard_preview_svg(meta: &VcardTemplateMeta) -> String {
    let (bg, card, bar) = if meta.is_dark {
        ("#0f172a", "#1e293b", "#334155")
    } else {
        ("#f1f5f9", "#ffffff", "#e2e8f0")
    };
    let acc = meta.accent_default;
    format!(
        "<svg viewBox=\"0 0 240 140\" xmlns=\"http://www.w3.org/2000/svg\" role=\"img\" aria-label=\"{}\" style=\"width:100%;height:140px;display:block;border-radius:10px;background:{bg}\">\
         <rect x=\"64\" y=\"10\" width=\"112\" height=\"120\" rx=\"14\" fill=\"{card}\" stroke=\"{bar}\"/>\
         <rect x=\"64\" y=\"10\" width=\"112\" height=\"40\" rx=\"12\" fill=\"{acc}\"/>\
         <circle cx=\"120\" cy=\"46\" r=\"14\" fill=\"#ffffff\"/>\
         <rect x=\"84\" y=\"68\" width=\"72\" height=\"6\" rx=\"3\" fill=\"{acc}\"/>\
         <rect x=\"78\" y=\"82\" width=\"84\" height=\"12\" rx=\"6\" fill=\"{acc}\" fill-opacity=\"0.18\"/>\
         <rect x=\"78\" y=\"100\" width=\"84\" height=\"7\" rx=\"3.5\" fill=\"{bar}\"/>\
         <rect x=\"78\" y=\"112\" width=\"62\" height=\"7\" rx=\"3.5\" fill=\"{bar}\"/>\
         </svg>",
        meta.label,
    )
}

#[allow(dead_code)]
pub fn cv_preview_svg(meta: &CvTemplateMeta) -> String {
    let side = if meta.is_dark_sidebar { "#0f172a" } else { "#f1f5f9" };
    let acc = meta.accent_default;
    format!(
        "<svg viewBox=\"0 0 240 140\" xmlns=\"http://www.w3.org/2000/svg\" role=\"img\" aria-label=\"{}\" style=\"width:100%;height:140px;display:block;border-radius:10px;background:#e2e8f0\">\
         <rect x=\"36\" y=\"8\" width=\"168\" height=\"124\" rx=\"6\" fill=\"#ffffff\"/>\
         <rect x=\"36\" y=\"8\" width=\"54\" height=\"124\" rx=\"4\" fill=\"{side}\"/>\
         <rect x=\"36\" y=\"8\" width=\"168\" height=\"5\" fill=\"{acc}\"/>\
         <circle cx=\"63\" cy=\"32\" r=\"11\" fill=\"{acc}\"/>\
         <rect x=\"46\" y=\"52\" width=\"34\" height=\"5\" rx=\"2.5\" fill=\"#94a3b8\"/>\
         <rect x=\"46\" y=\"64\" width=\"30\" height=\"4\" rx=\"2\" fill=\"#cbd5e1\"/>\
         <rect x=\"102\" y=\"22\" width=\"68\" height=\"6\" rx=\"3\" fill=\"{acc}\"/>\
         <rect x=\"102\" y=\"36\" width=\"88\" height=\"22\" rx=\"4\" fill=\"#f8fafc\" stroke=\"#e2e8f0\"/>\
         <rect x=\"102\" y=\"66\" width=\"88\" height=\"22\" rx=\"4\" fill=\"#f8fafc\" stroke=\"#e2e8f0\"/>\
         <rect x=\"102\" y=\"96\" width=\"88\" height=\"22\" rx=\"4\" fill=\"#f8fafc\" stroke=\"#e2e8f0\"/>\
         </svg>",
        meta.label,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_themes_vcards_cvs_and_categories_resolve_cleanly() {
        assert_eq!(THEME_CATEGORIES.len(), 7);
        assert_eq!(PROFILE_THEMES.len(), 20);
        assert_eq!(VCARD_TEMPLATES.len(), 16);
        assert_eq!(CV_TEMPLATES.len(), 8);

        assert_eq!(normalize_theme_id(Some("home_nine")), "9");
        assert_eq!(normalize_theme_id(Some("dark")), "dark");
        assert_eq!(normalize_theme_id(Some("12")), "12");
        assert_eq!(normalize_theme_id(Some("dr-clinic")), "dr-clinic");
        assert_eq!(normalize_theme_id(Some("beauty-studio")), "beauty-studio");
        assert_eq!(normalize_theme_id(Some("coach-mentor")), "coach-mentor");
        assert_eq!(normalize_theme_id(Some("tech-bento")), "tech-bento");
        assert_eq!(normalize_theme_id(Some("bio-shop")), "bio-shop");
        assert_eq!(normalize_theme_id(Some("pro-services")), "pro-services");
        assert_eq!(normalize_theme_id(Some("unknown")), "1");

        // Every one of the 6 Iranian categories has >= 1 template across Profile, vCard, CV
        for slug in ["doctors", "beauty", "coaches", "tech", "commerce", "services"] {
            assert!(PROFILE_THEMES.iter().any(|t| t.category == slug), "missing profile theme for {slug}");
            assert!(VCARD_TEMPLATES.iter().any(|v| v.category == slug), "missing vcard for {slug}");
            assert!(CV_TEMPLATES.iter().any(|c| c.category == slug), "missing cv for {slug}");
        }

        // Fixed png extension for themes 6..=12
        for id in ["6", "7", "8", "9", "10", "11", "12"] {
            let t = find_theme(Some(id));
            assert!(t.preview_img.ends_with(".png"), "theme {id} should use .png");
        }
    }

    #[test]
    fn generated_theme_css_and_svg_are_valid() {
        let css9 = profile_theme_css("9", "#e11d48");
        assert!(css9.contains("#e11d48"));
        assert!(css9.contains("#0b1120"));

        let dr_css = profile_theme_css("dr-clinic", "#0f766e");
        assert!(dr_css.contains("#0f766e"));
        assert!(dr_css.contains("Vazirmatn"));

        let vc14 = vcard_template_css(14, "#38bdf8");
        assert!(vc14.contains("#38bdf8"));
        assert!(vc14.contains("#070b14"));

        let cv6 = cv_template_css(6, "#2563eb");
        assert!(cv6.contains("border-inline-start"));
        assert!(cv6.contains("@page{size:A4"));

        let light_css = profile_theme_css("light", "#007bff");
        assert!(light_css.contains(".cta-primary"));
        assert!(light_css.contains("#007bff"));

        let dark_css = profile_theme_css("dark", "#007bff");
        assert!(dark_css.contains(".cta-primary"));
        assert!(dark_css.contains("#007bff"));

        let svg = theme_preview_svg(find_theme(Some("tech-bento")));
        assert!(svg.starts_with("<svg"));
        assert!(svg.contains("</svg>"));
    }
}
