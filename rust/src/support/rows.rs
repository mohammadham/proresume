//! Row structs for SQL queries. Field names match the column aliases in each
//! SELECT, and the derive serializes them the way the PHP models did.
#![allow(dead_code)]

use laravel::db;
use serde::Serialize;

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct LanguageRow {
    pub id: i64,
    pub name: Option<String>,
    pub code: Option<String>,
    pub is_default: i64,
    pub rtl: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct MiniUserRow {
    pub id: i64,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct UsernameRow {
    pub username: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct BasicSettingRow {
    pub id: i64,
    pub website_title: Option<String>,
    pub logo: Option<String>,
    pub footer_logo: Option<String>,
    pub favicon: Option<String>,
    pub breadcrumb: Option<String>,
    pub base_color: Option<String>,
    pub preloader_status: i64,
    pub preloader: Option<String>,
    pub footer_text: Option<String>,
    pub top_footer_section: i64,
    pub useful_links_title: Option<String>,
    pub newsletter_title: Option<String>,
    pub newsletter_subtitle: Option<String>,
    pub copyright_text: Option<String>,
    pub copyright_section: i64,
    pub watermark_status: i64,
    pub watermark_text: Option<String>,
    pub watermark_url: Option<String>,
    pub watermark_image: Option<String>,
    pub enamad_status: i64,
    pub enamad_site_id: Option<String>,
    pub enamad_code: Option<String>,
    pub enamad_logo_type: Option<String>,
    pub user_registraion_status: i64,
    pub user_registration_deactive_img: Option<String>,
    pub user_registration_deactive_text: Option<String>,
    pub is_recaptcha: i64,
    pub google_recaptcha_site_key: Option<String>,
    pub is_whatsapp: i64,
    pub whatsapp_number: Option<String>,
    pub whatsapp_header_title: Option<String>,
    pub whatsapp_popup_message: Option<String>,
    pub whatsapp_popup: i64,
    pub is_tawkto: i64,
    pub tawk_to_script: Option<String>,
    pub is_disqus: i64,
    pub disqus_shortname: Option<String>,
    pub contact_text: Option<String>,
    pub intro_section: i64,
    pub intro_main_image: Option<String>,
    pub intro_title: Option<String>,
    pub intro_subtitle: Option<String>,
    pub intro_text: Option<String>,
    pub feature_section: i64,
    pub feature_title: Option<String>,
    pub process_section: i64,
    pub work_process_title: Option<String>,
    pub work_process_subtitle: Option<String>,
    pub templates_section: i64,
    pub preview_templates_title: Option<String>,
    pub preview_templates_subtitle: Option<String>,
    pub featured_users_section: i64,
    pub featured_users_title: Option<String>,
    pub featured_users_subtitle: Option<String>,
    pub pricing_section: i64,
    pub pricing_title: Option<String>,
    pub pricing_subtitle: Option<String>,
    pub testimonial_section: i64,
    pub testimonial_title: Option<String>,
    pub testimonial_subtitle: Option<String>,
    pub news_section: i64,
    pub blog_title: Option<String>,
    pub blog_subtitle: Option<String>,
    pub partners_section: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct BasicExtendedRow {
    pub id: i64,
    pub language_id: Option<i64>,
    pub cookie_alert_status: i64,
    pub base_currency_symbol: Option<String>,
    pub base_currency_symbol_position: Option<String>,
    pub hero_section_title: Option<String>,
    pub hero_section_text: Option<String>,
    pub hero_section_button_text: Option<String>,
    pub hero_section_button_url: Option<String>,
    pub hero_section_video_url: Option<String>,
    pub hero_img: Option<String>,
    pub contact_addresses: Option<String>,
    pub contact_numbers: Option<String>,
    pub contact_mails: Option<String>,
    pub package_features: Option<String>,
    pub to_mail: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct CurrencyRow {
    pub base_currency_symbol: Option<String>,
    pub base_currency_symbol_position: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct SeoRow {
    pub id: i64,
    pub language_id: Option<i64>,
    pub home_meta_keywords: Option<String>,
    pub home_meta_description: Option<String>,
    pub profiles_meta_keywords: Option<String>,
    pub profiles_meta_description: Option<String>,
    pub pricing_meta_keywords: Option<String>,
    pub pricing_meta_description: Option<String>,
    pub blogs_meta_keywords: Option<String>,
    pub blogs_meta_description: Option<String>,
    pub faqs_meta_keywords: Option<String>,
    pub faqs_meta_description: Option<String>,
    pub contact_meta_keywords: Option<String>,
    pub contact_meta_description: Option<String>,
    pub login_meta_keywords: Option<String>,
    pub login_meta_description: Option<String>,
    pub forget_password_meta_keywords: Option<String>,
    pub forget_password_meta_description: Option<String>,
    pub checkout_meta_keywords: Option<String>,
    pub checkout_meta_description: Option<String>,
    pub vcard_meta_keywords: Option<String>,
    pub vcard_meta_description: Option<String>,
    pub templates_meta_keywords: Option<String>,
    pub templates_meta_description: Option<String>,
    pub cv_meta_keywords: Option<String>,
    pub cv_meta_description: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct PackageRow {
    pub id: i64,
    pub title: Option<String>,
    pub price: f64,
    pub term: Option<String>,
    pub featured: Option<String>,
    pub is_trial: Option<String>,
    pub trial_days: Option<i64>,
    pub status: Option<String>,
    pub features: Option<String>,
    pub number_of_vcards: Option<i64>,
    pub number_of_blogs: Option<i64>,
    pub number_of_blog_categories: Option<i64>,
    pub number_of_services: Option<i64>,
    pub number_of_skills: Option<i64>,
    pub number_of_portfolios: Option<i64>,
    pub number_of_portfolio_categories: Option<i64>,
    pub number_of_languages: Option<i64>,
    pub number_of_job_expriences: Option<i64>,
    pub number_of_education: Option<i64>,
    pub themes: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct UserCardRow {
    pub id: i64,
    pub username: Option<String>,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub photo: Option<String>,
    pub city: Option<String>,
    pub country: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct TemplateUserRow {
    pub id: i64,
    pub username: Option<String>,
    pub template_name: Option<String>,
    pub template_img: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct SocialRow {
    pub icon: Option<String>,
    pub url: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct MenuRow {
    pub menus: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct PageSlugRow {
    pub id: i64,
    pub slug: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct PermissionRow {
    pub permissions: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct PackageIdRow {
    pub package_id: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct ProcessRow {
    pub id: i64,
    pub language_id: Option<i64>,
    pub image: Option<String>,
    pub title: Option<String>,
    pub serial_number: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct FeatureRow {
    pub id: i64,
    pub language_id: i64,
    pub icon: Option<String>,
    pub title: Option<String>,
    pub text: Option<String>,
    pub serial_number: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct TestimonialRow {
    pub id: i64,
    pub language_id: Option<i64>,
    pub image: Option<String>,
    pub comment: Option<String>,
    pub name: Option<String>,
    pub rank: Option<String>,
    pub serial_number: Option<i64>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct PartnerRow {
    pub id: i64,
    pub language_id: i64,
    pub image: String,
    pub url: String,
    pub serial_number: i64,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct PopupRow {
    pub id: i64,
    #[serde(rename = "type")]
    pub popup_type: i64,
    pub delay: i64,
    pub image: Option<String>,
    pub background_image: Option<String>,
    pub title: Option<String>,
    pub text: Option<String>,
    pub button_url: Option<String>,
    pub button_text: Option<String>,
    pub button_color: Option<String>,
    pub background_color: Option<String>,
    pub end_date: Option<String>,
    pub end_time: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct UlinkRow {
    pub name: Option<String>,
    pub url: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct BlogCardRow {
    pub id: i64,
    pub slug: Option<String>,
    pub title: Option<String>,
    pub cat_id: Option<i64>,
    pub cat_name: Option<String>,
    pub main_image: Option<String>,
    pub created_label: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct FaqCardRow {
    pub question: Option<String>,
    pub answer: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct BcategoryCardRow {
    pub id: i64,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct PageRow {
    pub name: Option<String>,
    pub title: Option<String>,
    pub body: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct BlogDetailsRow {
    pub id: i64,
    pub title: Option<String>,
    pub main_image: Option<String>,
    pub content: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct CvCardRow {
    pub id: i64,
    pub preview_template_name: Option<String>,
    pub preview_template_image: Option<String>,
    pub username: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct OfflineGatewayRow {
    pub name: Option<String>,
    pub short_description: Option<String>,
    pub instructions: Option<String>,
    pub is_receipt: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct NameRow {
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct GatewayInfoRow {
    pub keyword: Option<String>,
    pub information: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct IdInformationRow {
    pub information: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct CouponRow {
    pub id: i64,
    pub code: Option<String>,
    #[serde(rename = "type")]
    pub coupon_type: Option<String>,
    pub value: Option<f64>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub packages: Option<String>,
    pub maximum_uses_limit: Option<String>,
    pub total_uses: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct CountRow {
    pub c: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct DateRow {
    pub d: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct OkRow {
    pub ok: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct UserIdRow {
    pub user_id: Option<i64>,
}

// ---------- API v1 rows ----------

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct ApiIntegrationRow {
    pub id: i64,
    pub user_id: Option<i64>,
    pub api_key: Option<String>,
    pub is_active: i64,
    pub app_type: Option<String>,
    pub settings: Option<String>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

/// Public-safe representation of `api_integrations` omitting `api_key`.
#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct PublicApiIntegrationRow {
    pub id: i64,
    pub user_id: Option<i64>,
    pub is_active: i64,
    pub app_type: Option<String>,
    pub settings: Option<String>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

/// Public-safe provider projection omitting `verification_link`, `login_attempts`,
/// `login_attempt_time`, and private PII (`email`, `phone`).
#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct PublicProviderRow {
    pub id: i64,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub photo: Option<String>,
    pub username: Option<String>,
    pub service_type: Option<String>,
    pub specialty: Option<String>,
    pub city: Option<String>,
    pub district: Option<String>,
    pub lat: Option<String>,
    pub lng: Option<String>,
    pub state: Option<String>,
    pub address: Option<String>,
    pub country: Option<String>,
    pub zip_code: Option<String>,
    pub featured: i64,
    pub preview_template: i64,
    pub template_img: Option<String>,
    pub template_serial_number: i64,
    pub feature_time: Option<String>,
    pub online_status: i64,
    pub subdomain_status: i64,
    pub template_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct AuthUserRow {
    pub id: i64,
    pub email: Option<String>,
    pub password: Option<String>,
    pub status: i64,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct TokenIdRow {
    pub id: i64,
    pub tokenable_id: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct ProviderRow {
    pub id: i64,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub photo: Option<String>,
    pub username: Option<String>,
    pub service_type: Option<String>,
    pub specialty: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub city: Option<String>,
    pub district: Option<String>,
    pub lat: Option<String>,
    pub lng: Option<String>,
    pub state: Option<String>,
    pub address: Option<String>,
    pub country: Option<String>,
    pub zip_code: Option<String>,
    pub featured: i64,
    pub preview_template: i64,
    pub template_img: Option<String>,
    pub template_serial_number: i64,
    pub feature_time: Option<String>,
    pub status: i64,
    pub online_status: i64,
    pub verification_link: Option<String>,
    pub email_verified: i64,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
    pub subdomain_status: i64,
    pub login_attempts: i64,
    pub login_attempt_time: Option<String>,
    pub template_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct MapProviderRow {
    pub id: i64,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub lat: Option<String>,
    pub lng: Option<String>,
    pub city: Option<String>,
    pub address: Option<String>,
    pub photo: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct CustomerRow {
    pub id: i64,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub email: Option<String>,
    pub password: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct BasicSettingUserRow {
    pub user_id: i64,
    pub appointment_price: Option<f64>,
    pub serial_reset: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct TimeSlotRow {
    pub id: i64,
    pub user_id: Option<i64>,
    pub day: Option<String>,
    pub start: Option<String>,
    pub end: Option<String>,
    pub max_booking: Option<i64>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct BookingTimeRow {
    pub time: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct CategoryPriceRow {
    pub appointment_price: Option<f64>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct CategoryRow {
    pub id: i64,
    pub user_id: Option<i64>,
    pub language_id: Option<i64>,
    pub name: Option<String>,
    pub image: Option<String>,
    pub appointment_price: Option<String>,
    pub is_featured: Option<i64>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct UserFullNameRow {
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub email: Option<String>,
    pub password: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct AppointmentRow {
    pub id: i64,
    pub customer_id: Option<i64>,
    pub user_id: Option<i64>,
    pub serial_number: Option<String>,
    pub name: Option<String>,
    pub email: Option<String>,
    pub date: Option<String>,
    pub time: Option<String>,
    pub amount: Option<String>,
    pub due_amount: Option<String>,
    pub transaction_id: Option<String>,
    pub transaction_details: Option<String>,
    pub category_id: Option<i64>,
    pub details: Option<String>,
    pub currency: Option<String>,
    pub receipt: Option<String>,
    pub payment_method: Option<String>,
    pub status: Option<i64>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
    pub total_amount: Option<String>,
    pub payment_status: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct AppointmentProviderRow {
    pub id: i64,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub photo: Option<String>,
    pub username: Option<String>,
    pub service_type: Option<String>,
    pub specialty: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub city: Option<String>,
    pub district: Option<String>,
    pub lat: Option<String>,
    pub lng: Option<String>,
    pub state: Option<String>,
    pub address: Option<String>,
    pub country: Option<String>,
    pub zip_code: Option<String>,
    pub featured: i64,
    pub preview_template: i64,
    pub template_img: Option<String>,
    pub template_serial_number: i64,
    pub feature_time: Option<String>,
    pub status: i64,
    pub online_status: i64,
    pub verification_link: Option<String>,
    pub email_verified: i64,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
    pub subdomain_status: i64,
    pub login_attempts: i64,
    pub login_attempt_time: Option<String>,
    pub template_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct DesignationRow {
    pub user_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct SlotIdRow {
    pub id: i64,
}
