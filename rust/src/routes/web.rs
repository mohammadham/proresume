use laravel::prelude::*;

use crate::http::handlers::{assets, checkout, front_api, misc, spa};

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
    route.post("/login", checkout::login);

    // ---------- Web routes of the PHP reference that the SPA shares ----------
    route.get("/check/{username}/username", front_api::check_username);
    route.post("/subscribe", front_api::subscribe);
    route.post("/coupon", front_api::coupon);
    route.post("/payment/instructions", front_api::payment_instructions);
    route.post("/admin/contact-msg", front_api::contact_message);
    route.post("/push", misc::push_store);
    route.get("/register/mode/{mode}/verify/{token}", misc::verify_email);
    route.get("/register/verify/{token}", misc::verify_email_legacy);
    route.get("/enamad/status", misc::enamad_status);
    route.get("/enamad/logo", misc::enamad_logo);
    route
        .post("/enamad/verify", misc::enamad_verify)
        .without_middleware::<laravel::http::middleware::PreventRequestForgery>();
    route
        .post("/enamad/verify/manual", misc::enamad_verify)
        .without_middleware::<laravel::http::middleware::PreventRequestForgery>();

    // ---------- Shared site assets and language switch ----------
    route.get("/changelanguage/{lang}", front_api::change_language);
    route.get("/assets/{*path}", assets::serve);
    route.get("/react/{*path}", assets::spa_asset);

    // ---------- JSON API for the SPA (mirror of FrontApiController) ----------
    route.prefix("/api/front").group(|route| {
        route.get("/bootstrap", front_api::bootstrap);
        route.get("/home", front_api::home);
        route.get("/pricing", front_api::pricing);
        route.get("/register/{status}/{id}", front_api::step1);
        route.post("/register", front_api::register);
        route.get("/check-username/{username}", front_api::check_username);
        route.get("/checkout-summary", front_api::checkout_summary);
        route.post("/membership-checkout", checkout::membership_checkout);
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

    route.fallback(async || laravel::abort(404));
}
