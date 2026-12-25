use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::api_v1;

pub fn routes(route: &mut Router) {
    route.get("/user", api_v1::legacy_user);

    route.prefix("/v1").group(|route| {
        // --- PART 1 API THROTTLE ---
        route
            .post("/register", api_v1::register)
            .middleware(Throttle::per_minute(10).bucket("api-register"));
        route
            .post("/login", api_v1::login)
            .middleware(Throttle::per_minute(10).bucket("api-login"));
        route.post("/logout", api_v1::logout);
        route.get("/profile", api_v1::profile);

        route.get("/appointments/slots/{provider}", api_v1::appointment_slots);
        route.post("/appointments", api_v1::appointment_store);
        route.get("/appointments", api_v1::my_appointments);

        route.get("/providers", api_v1::providers_index);
        route.get("/providers/map", api_v1::providers_map);
        route.get("/providers/{id}", api_v1::providers_show);
    });
}
