<?php

use App\Http\Controllers\Front\FrontApiController;
use App\Http\Controllers\Front\SpaController;
use Illuminate\Support\Facades\Route;

/*
|--------------------------------------------------------------------------
| React frontend (public site only - admin & user panels stay on Blade)
|--------------------------------------------------------------------------
|
| Two halves live here:
|
|  1. The JSON API (api/front/*) is ALWAYS registered. It mirrors, field for
|     field, the data each front/*.blade.php view receives, and wraps the
|     real checkout/coupon/contact flows - the money path itself is unchanged.
|
|  2. The SPA-serving routes replace the migrated public GET routes only when
|     REACT_FRONT=1 (and the frontend/dist build exists). They are registered
|     AFTER routes/web.php, so with REACT_FRONT off, nothing changes at all.
|
*/

// ---------- 1. JSON API (always on) ----------
Route::prefix('api/front')->middleware('web')->group(function () {
    Route::get('/bootstrap', [FrontApiController::class, 'bootstrap']);
    Route::get('/home', [FrontApiController::class, 'home']);
    Route::get('/pricing', [FrontApiController::class, 'pricing']);
    Route::get('/register/{status}/{id}', [FrontApiController::class, 'step1']);
    Route::post('/register', [FrontApiController::class, 'register']);
    Route::get('/check-username/{username}', [FrontApiController::class, 'checkUsername']);
    Route::get('/checkout-summary', [FrontApiController::class, 'checkoutSummary']);
    Route::post('/membership-checkout', [FrontApiController::class, 'membershipCheckout']);
    Route::post('/coupon', [FrontApiController::class, 'coupon']);
    Route::post('/payment-instructions', [FrontApiController::class, 'paymentInstructions']);
    Route::get('/blogs', [FrontApiController::class, 'blogs']);
    Route::get('/blogs/{slug}/{id}', [FrontApiController::class, 'blogDetails']);
    Route::get('/contact', [FrontApiController::class, 'contact']);
    Route::post('/contact-message', [FrontApiController::class, 'contactMessage']);
    Route::post('/subscribe', [FrontApiController::class, 'subscribe']);
    Route::get('/faqs', [FrontApiController::class, 'faqs']);
    Route::get('/templates', [FrontApiController::class, 'templates']);
    Route::get('/cv-templates', [FrontApiController::class, 'cvtemplates']);
    Route::get('/vcards', [FrontApiController::class, 'vcards']);
    Route::get('/users', [FrontApiController::class, 'users']);
    Route::get('/pages/{slug}', [FrontApiController::class, 'dynamicPage']);
    Route::post('/flash-clear', [FrontApiController::class, 'flashClear']);
});

// ---------- 2. SPA hosting (only when enabled) ----------
if (env('REACT_FRONT') === '1') {

    // Built asset files (base in the build is the /REACTBASE/ placeholder).
    Route::get('/react/{path}', [SpaController::class, 'asset'])->where('path', '.*');

    // The migrated public routes now render the React app.
    Route::get('/', [SpaController::class, 'serve']);
    Route::get('/templates', [SpaController::class, 'serve']);
    Route::get('/website-templates', [SpaController::class, 'serve']);
    Route::get('/cv-templates', [SpaController::class, 'serve']);
    Route::get('/vcards', [SpaController::class, 'serve']);
    Route::get('/users', [SpaController::class, 'serve']);
    Route::get('/contact', [SpaController::class, 'serve']);
    Route::get('/faqs', [SpaController::class, 'serve']);
    Route::get('/blogs', [SpaController::class, 'serve']);
    Route::get('/pricing', [SpaController::class, 'serve']);
    Route::get('/blog/{slug}/{id}', [SpaController::class, 'serve']);
    Route::get('/p/{slug}', [SpaController::class, 'serve']);
    Route::get('/registration/step-1/{status}/{id}', [SpaController::class, 'serve']);
    Route::get('/registration/final-step', [SpaController::class, 'serve']);
    Route::get('/success', [SpaController::class, 'serve']);
    Route::get('/login', [SpaController::class, 'serve']);
}
