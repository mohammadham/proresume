use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{admin_cms, admin_crud, admin_crud_more, admin_panel, admin_roles, appointments_front, assets, auth, checkout, cron, domains, extras, front_api, gateway_plugins, gateways, microsite, misc, ops, seo, spa, user_appointments, user_crud, user_crud_more, user_integrations, user_panel, user_seo, user_themes};

pub fn routes(route: &mut Router) {
    // ---------- SPA hosting (public front routes) ----------
    route.get("/", spa::serve);
    route.get("/templates", spa::serve);
    route.get("/website-templates", spa::serve);
    route.get("/cv-templates", spa::serve);
    route.get("/vcards", spa::serve);
    route.get("/users", spa::serve);
    route.get("/contact", spa::serve);
    route.get("/faqs", spa::serve);
    route.get("/blogs", spa::serve);
    route.get("/pricing", spa::serve);
    route.get("/blog/{slug}/{id}", spa::serve);
    route.get("/p/{slug}", spa::serve);
    route.get("/registration/step-1/{status}/{id}", spa::serve);
    route.get("/registration/final-step", spa::serve);
    route.get("/success", spa::serve);
    route.get("/membership/trial/success", spa::serve);
    route.get("/membership/offline/success", spa::serve);
    route.get("/login", spa::serve);
    // --- PART 1 AUTH & THROTTLE ---
    route
        .post("/login", checkout::login)
        .middleware(Throttle::per_minute(10).bucket("web-login"));
    route.get("/user/logout", auth::logout);
    route.post("/user/logout", auth::logout);
    route.prefix("/user").group(|route| {
        route.get("/dashboard", user_panel::dashboard);
        route.get("/profile", user_panel::profile_form);
        route.post("/profile-update", user_panel::profile_update);
        route.get("/change-password", user_panel::password_form);
        route.post("/update-password", user_panel::password_update);
        route.post("/change-status", user_panel::toggle_status);
        route.get("/payment-log", user_panel::payment_log);
        route.get("/follower-list", user_panel::follower_list);
        route.get("/following-list", user_panel::following_list);
        route.get("/skills", user_crud::skills_index);
        route.post("/skills/store", user_crud::skills_store);
        route.post("/skills/{id}/delete", user_crud::skills_delete);
        route.get("/services", user_crud::services_index);
        route.post("/services/store", user_crud::services_store);
        route.post("/services/{id}/delete", user_crud::services_delete);
        route.get("/portfolios", user_crud::portfolios_index);
        route.post("/portfolios/store", user_crud::portfolios_store);
        route.post("/portfolios/{id}/delete", user_crud::portfolios_delete);
        route.get("/socials", user_crud::socials_index);
        route.post("/socials/store", user_crud::socials_store);
        route.post("/socials/{id}/delete", user_crud::socials_delete);
        route.get("/appointments", user_appointments::appointments_index);
        route.get("/appointments/export", user_appointments::appointments_export);
        route.post("/appointments/{id}/status", user_appointments::appointments_status);
        route.post("/appointments/{id}/payment", user_appointments::appointments_payment);
        route.get("/time-slots", user_appointments::time_slots_index);
        route.post("/time-slots/store", user_appointments::time_slots_store);
        route.post("/time-slots/generate", user_appointments::time_slots_generate);
        route.post("/time-slots/{id}/delete", user_appointments::time_slots_delete);
        route.get("/appointment-settings", user_appointments::appointment_settings);
        route.post("/appointment-settings/update", user_appointments::appointment_settings_update);
        route.post("/appointment-settings/reset-serial", user_appointments::appointment_settings_reset_serial);
        route.post("/appointment-categories/store", user_appointments::appointment_categories_store);
        route.post("/appointment-categories/{id}/delete", user_appointments::appointment_categories_delete);
        route.get("/basic-settings", user_crud_more::settings_index);
        route.post("/basic-settings/update", user_crud_more::settings_update);
        route.get("/job-experiences", user_crud_more::exp_index);
        route.post("/job-experiences/store", user_crud_more::exp_store);
        route.post("/job-experiences/{id}/delete", user_crud_more::exp_delete);
        route.get("/educations", user_crud_more::edu_index);
        route.post("/educations/store", user_crud_more::edu_store);
        route.post("/educations/{id}/delete", user_crud_more::edu_delete);
        route.get("/achievements", user_crud_more::ach_index);
        route.post("/achievements/store", user_crud_more::ach_store);
        route.post("/achievements/{id}/delete", user_crud_more::ach_delete);
        route.get("/testimonials", user_crud_more::testi_index);
        route.post("/testimonials/store", user_crud_more::testi_store);
        route.post("/testimonials/{id}/delete", user_crud_more::testi_delete);
        route.get("/blogs", user_crud_more::blogs_index);
        route.post("/blogs/store", user_crud_more::blogs_store);
        route.post("/blogs/{id}/delete", user_crud_more::blogs_delete);
        route.get("/vcards", user_crud_more::vcards_index);
        route.post("/vcards/store", user_crud_more::vcards_store);
        route.get("/vcards/{id}/edit", user_crud_more::vcards_edit);
        route.post("/vcards/{id}/update", user_crud_more::vcards_update);
        route.post("/vcards/{id}/delete", user_crud_more::vcards_delete);
        route.get("/cvs", user_crud_more::cvs_index);
        route.post("/cvs/store", user_crud_more::cvs_store);
        route.get("/cvs/{id}/edit", user_crud_more::cvs_edit);
        route.post("/cvs/{id}/update", user_crud_more::cvs_update);
        route.post("/cvs/{id}/sections/store", user_crud_more::cv_sections_store);
        route.post("/cvs/{id}/sections/{sec_id}/delete", user_crud_more::cv_sections_delete);
        route.post("/cvs/{id}/delete", user_crud_more::cvs_delete);
        route.get("/domains", domains::user_domains_index);
        route.post("/domains/request", domains::user_domains_request);
        route.get("/messages", extras::user_messages_index);
        route.post("/messages/{id}/delete", extras::user_messages_delete);
        route.get("/holidays", user_appointments::holidays_index);
        route.post("/holidays/store", user_appointments::holidays_store);
        route.post("/holidays/{id}/delete", user_appointments::holidays_delete);
        route.get("/days", user_appointments::days_index);
        route.post("/days/{id}/toggle", user_appointments::days_toggle);
        route.get("/qr-code", ops::user_qr_codes);
        route.get("/api-integration", user_integrations::index);
        route.post("/api-integration/update", user_integrations::update);
        route.post("/api-integration/regenerate-key", user_integrations::regenerate_key);
        route.post("/api-integration/profile", user_integrations::update_profile);
        route.get("/api-integration/cities/{province_id}", user_integrations::cities);
        route.get("/watermark-enamad", user_integrations::wm_enamad_index);
        route.post("/watermark-enamad/update", user_integrations::wm_enamad_update);
        route.get("/seo", user_seo::index);
        route.post("/seo/update", user_seo::update);
        route.get("/themes", user_themes::themes_index);
        route.post("/themes/update", user_themes::themes_update);
        route.post("/profile/photo", user_themes::upload_photo);
    });
    route.get("/password/reset", spa::serve);
    route.get("/password/reset/{token}/email/{email}", spa::serve);
    route
        .post("/password/email", auth::send_reset_link)
        .middleware(Throttle::per_minute(5).bucket("password-email"));
    route
        .post("/password/reset", auth::reset_password)
        .middleware(Throttle::per_minute(10).bucket("password-reset"));
    route.get("/forgot", spa::serve);
    route
        .post("/forgot", auth::send_reset_link)
        .middleware(Throttle::per_minute(5).bucket("password-email"));
    route.get("/subcheck", cron::subcheck);
    route.get("/check-payment", cron::check_payment);

    // ---------- Admin Panel (SSR, zero Node dependency) ----------
    route.get("/admin", admin_panel::login_form);
    route.prefix("/admin").group(|route| {
        route.get("/login", admin_panel::login_form);
        route
            .post("/login", admin_panel::login_submit)
            .middleware(Throttle::per_minute(8).bucket("admin-login"));
        route.get("/logout", admin_panel::logout);
        route.get("/dashboard", admin_panel::dashboard);
        route.get("/register-user", admin_panel::users_list);
        route.post("/register-user/{id}/status", admin_panel::user_toggle_status);
        route.get("/packages", admin_panel::packages_list);
        route.post("/packages/store", admin_crud_more::package_store);
        route.post("/packages/{id}/toggle", admin_crud_more::package_toggle);
        route.post("/packages/{id}/delete", admin_crud_more::package_delete);
        route.get("/blogs", admin_crud_more::blogs_index);
        route.post("/blogs/store", admin_crud_more::blogs_store);
        route.post("/blogs/{id}/delete", admin_crud_more::blogs_delete);
        route.get("/basic-settings", admin_crud_more::settings_index);
        route.post("/basic-settings/update", admin_crud_more::settings_update);
        route.get("/menus", admin_crud_more::menus_index);
        route.post("/menus/update", admin_crud_more::menus_update);
        route.get("/roles", admin_crud_more::roles_index);
        route.post("/roles/store", admin_roles::roles_store);
        route.post("/roles/{id}/delete", admin_roles::roles_delete);
        route.get("/admins", admin_crud_more::admins_index);
        route.post("/admins/{id}/toggle", admin_roles::admins_toggle);
        route.get("/seo", admin_crud_more::seo_index);
        route.post("/seo/update", admin_crud_more::seo_update);
        route.get("/popups", admin_crud_more::popups_index);
        route.post("/popups/{id}/toggle", admin_crud_more::popup_toggle);
        route.get("/domains", domains::admin_domains_index);
        route.post("/domains/{id}/status", domains::admin_domains_status);
        route.get("/socials", domains::admin_socials_index);
        route.post("/socials/store", domains::admin_socials_store);
        route.post("/socials/{id}/delete", domains::admin_socials_delete);
        route.get("/mail-templates", extras::admin_mail_templates);
        route.post("/mail-templates/{id}/update", extras::admin_mail_templates_update);
        route.get("/offline-gateways", extras::admin_offline_gateways);
        route.post("/offline-gateways/{id}/toggle", extras::admin_offline_gateways_toggle);
        route.get("/ulinks", extras::admin_ulinks_index);
        route.post("/ulinks/store", extras::admin_ulinks_store);
        route.post("/ulinks/{id}/delete", extras::admin_ulinks_delete);
        route.get("/cache-clear", ops::admin_cache_clear);
        route.get("/push-notification", ops::admin_push_page);
        route.post("/languages/store", admin_cms::languages_store);
        route.post("/languages/{id}/default", admin_cms::languages_default);
        route.get("/features", admin_cms::features_index);
        route.post("/features/store", admin_cms::features_store);
        route.post("/features/{id}/delete", admin_cms::features_delete);
        route.get("/testimonials", admin_cms::testimonials_index);
        route.post("/testimonials/{id}/delete", admin_cms::testimonials_delete);
        route.get("/partners", admin_cms::partners_index);
        route.post("/partners/{id}/delete", admin_cms::partners_delete);
        route.get("/processes", admin_cms::processes_index);
        route.post("/processes/store", admin_cms::processes_store);
        route.post("/processes/{id}/delete", admin_cms::processes_delete);
        route.get("/payment-log", admin_panel::payment_log);
        route.get("/gateways", admin_panel::gateways_list);
        route.get("/gateways/plugins", gateway_plugins::admin_plugins_index);
        route.get("/transactions", gateway_plugins::admin_transactions_index);
        route.post("/card-to-card/{id}/decision", gateway_plugins::admin_c2c_decision);
        route.post("/gateways/{id}/toggle", admin_crud::gateway_toggle);
        route.get("/coupons", admin_panel::coupons_list);
        route.post("/coupons/store", admin_crud::coupon_store);
        route.post("/coupons/{id}/delete", admin_crud::coupon_delete);
        route.get("/pages", admin_crud::pages_index);
        route.post("/pages/store", admin_crud::pages_store);
        route.post("/pages/{id}/delete", admin_crud::pages_delete);
        route.get("/faqs", admin_crud::faqs_index);
        route.post("/faqs/store", admin_crud::faqs_store);
        route.post("/faqs/{id}/delete", admin_crud::faqs_delete);
        route.get("/languages", admin_panel::languages_list);
        route.get("/subscribers", admin_panel::subscribers_list);
        route.post("/subscribers/{id}/delete", admin_crud::subscriber_delete);
    });

    // ---------- Web routes of the PHP reference that the SPA shares ----------
    route.get("/check/{username}/username", front_api::check_username);
    route.post("/subscribe", front_api::subscribe);
    route.post("/coupon", front_api::coupon_web);
    route.post("/payment/instructions", front_api::payment_instructions);
    route
        .post("/admin/contact-msg", misc::contact_web)
        .middleware(Throttle::per_minute(5).bucket("admin-contact"));
    route.post("/push", misc::push_store);
    route.get("/register/mode/{mode}/verify/{token}", misc::verify_email);
    route.get("/register/verify/{token}", misc::verify_email_legacy);
    // ---------- Online payment gateway callbacks (no CSRF, like PHP) ----------
    let no_csrf = |route: &mut laravel::routing::Route| {
        route.without_middleware::<laravel::http::middleware::PreventRequestForgery>();
    };
    no_csrf(route.get("/zarinpal/success", gateways::zarinpal_success));
    no_csrf(route.post("/zarinpal/success", gateways::zarinpal_success));
    route.get("/zarinpal/cancel/membership", gateways::zarinpal_cancel);
    no_csrf(route.get("/zibal/success", gateways::zibal_success));
    no_csrf(route.post("/zibal/success", gateways::zibal_success));
    route.get("/zibal/cancel/membership", gateways::zibal_cancel);
    no_csrf(route.get("/idpay/success", gateways::idpay_success));
    no_csrf(route.post("/idpay/success", gateways::idpay_success));
    route.get("/idpay/cancel/membership", gateways::idpay_cancel);
    no_csrf(route.get("/nextpay/success", gateways::nextpay_success));
    no_csrf(route.post("/nextpay/success", gateways::nextpay_success));
    route.get("/nextpay/cancel/membership", gateways::nextpay_cancel);
    no_csrf(route.get("/payir/success", gateways::payir_success));
    no_csrf(route.post("/payir/success", gateways::payir_success));
    route.get("/payir/cancel/membership", gateways::payir_cancel);
    no_csrf(route.get("/mellat/success", gateways::mellat_success));
    no_csrf(route.post("/mellat/success", gateways::mellat_success));
    route.get("/mellat/cancel/membership", gateways::mellat_cancel);
    // --- PART 2 GATEWAYS ---
    route.get("/stripe/success", gateways::stripe_success);
    route.get("/stripe/cancel/membership", gateways::stripe_cancel);
    no_csrf(route.post("/stripe/webhook", gateways::stripe_webhook));
    route.get("/paypal/success", gateways::paypal_success);
    route.get("/paypal/cancel/membership", gateways::paypal_cancel);
    no_csrf(route.get("/iyzico/success", gateways::iyzico_success));
    no_csrf(route.post("/iyzico/success", gateways::iyzico_success));
    route.get("/iyzico/cancel/membership", gateways::iyzico_cancel);
    // ---------- Pluggable gateways: BalePay, Card-to-Card, Crypto ----------
    route.get("/api/gateways/plugins", gateway_plugins::api_plugins_list);
    no_csrf(route.get("/balepay/success", gateway_plugins::balepay_success));
    no_csrf(route.post("/balepay/success", gateway_plugins::balepay_success));
    route.get("/balepay/cancel/membership", gateway_plugins::balepay_cancel);
    route.get("/card-to-card/pay/{tx_id}", gateway_plugins::c2c_page);
    route.post("/card-to-card/submit", gateway_plugins::c2c_submit);
    route.get("/card-to-card/cancel", gateway_plugins::c2c_cancel);
    no_csrf(route.post("/nowpayments/ipn", gateway_plugins::nowpayments_ipn));
    route.get("/nowpayments/cancel", gateway_plugins::nowpayments_cancel);

    route.get("/enamad/status", misc::enamad_status);
    route.get("/enamad/logo", misc::enamad_logo);
    route.post("/enamad/verify", misc::enamad_verify);
    route.post("/enamad/verify/manual", misc::enamad_verify);

    // ---------- Shared site assets, service worker, previews and language switch ----------
    route.get("/sw.js", misc::service_worker_js);
    route.get("/preview/theme/{id}", microsite::preview_theme);
    route.get("/preview/vcard/{id}", microsite::preview_vcard);
    route.get("/preview/cv/{id}", microsite::preview_cv);
    route.get("/changelanguage/{lang}", front_api::change_language);
    route.get("/robots.txt", seo::robots_txt);
    route.get("/sitemap.xml", seo::sitemap_xml);
    route.get("/llms.txt", seo::llms_txt);
    route.get("/assets/{*path}", assets::serve);
    route.get("/react/{*path}", assets::spa_asset);

    // ---------- JSON API for the SPA (mirror of FrontApiController) ----------
    route.prefix("/api/front").group(|route| {
        route.get("/bootstrap", front_api::bootstrap);
        route.get("/home", front_api::home);
        route.get("/pricing", front_api::pricing);
        route.get("/register/{status}/{id}", front_api::step1);
        route
            .post("/register", front_api::register)
            .middleware(Throttle::per_minute(10).bucket("front-register"));
        route.get("/check-username/{username}", front_api::check_username);
        route.get("/checkout-summary", front_api::checkout_summary);
        route
            .post("/membership-checkout", checkout::membership_checkout)
            .middleware(Throttle::per_minute(10).bucket("membership-checkout"));
        route.post("/coupon", front_api::coupon);
        route.post("/payment-instructions", front_api::payment_instructions);
        route.get("/blogs", front_api::blogs);
        route.get("/blogs/{slug}/{id}", front_api::blog_details);
        route.get("/contact", front_api::contact);
        route.post("/contact-message", front_api::contact_message);
        route.post("/subscribe", front_api::subscribe);
        route.get("/faqs", front_api::faqs);
        route.get("/templates", front_api::templates);
        route.get("/cv-templates", front_api::cv_templates);
        route.get("/vcards", front_api::vcards);
        route.get("/users", front_api::users);
        route.get("/pages/{slug}", front_api::dynamic_page);
        route.post("/flash-clear", front_api::flash_clear);
    });

    // ---------- Tenant microsites (must stay AFTER all static routes) ----------
    route.get("/{username}/vcard/{id}/vcf", microsite::vcard_vcf);
    route.get("/{username}/vcard/{id}", microsite::vcard);
    route.get("/{username}/cv/{id}", microsite::cv);
    route.get("/{username}/appointment", appointments_front::booking_page);
    route.get("/{username}/appointment/slots", appointments_front::booking_slots);
    route
        .post("/{username}/appointment/book", appointments_front::booking_submit)
        .middleware(Throttle::per_minute(10).bucket("appointment-book"));
    route.get("/{username}/appointment/receipt/{code}", appointments_front::booking_receipt);
    route
        .get("/{username}/appointment/track", appointments_front::booking_track)
        .middleware(Throttle::per_minute(20).bucket("appointment-track"));
    route.post("/{username}/appointment/cancel", appointments_front::booking_cancel);
    route.get("/{username}/llms.txt", user_seo::microsite_llms_txt);
    route.get("/{username}/blogs", microsite::blogs);
    route.get("/{username}/services", extras::microsite_services);
    route.get("/{username}/portfolios", extras::microsite_portfolios);
    route.get("/{username}/contact", microsite::contact_form);
    route
        .post("/{username}/contact", microsite::contact_submit)
        .middleware(Throttle::per_minute(5).bucket("tenant-contact"));
    route.get("/{username}", microsite::profile);

    route.fallback(async || laravel::abort(404));
}
