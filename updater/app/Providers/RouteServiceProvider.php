<?php

namespace App\Providers;

use Illuminate\Cache\RateLimiting\Limit;
use Illuminate\Foundation\Support\Providers\RouteServiceProvider as ServiceProvider;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\RateLimiter;
use Illuminate\Support\Facades\Route;

class RouteServiceProvider extends ServiceProvider
{
    /**
     * This namespace is applied to your controller routes.
     *
     * In addition, it is set as the URL generator's root namespace.
     *
     * @var string
     */
    protected $namespace = 'App\Http\Controllers';

    /**
     * The path to the "home" route for your application.
     *
     * @var string
     */
    public const HOME = '/home';

    /**
     * Register any application services.
     *
     * @return void
     */
    public function register()
    {
        parent::register();

        // Routes declared inside a `Route::domain(...)` group build their absolute
        // URL from the route domain, so on a sub-directory install
        // (http://localhost/proresume/) `URL::forceRootUrl()` never applies to
        // them and every generated link silently drops the prefix. `format()`
        // funnels every URL root through UrlGenerator::formatHostUsing, so hook
        // that to re-attach the APP_URL path. With no path in APP_URL - a normal
        // root install - this is a no-op.
        $this->app->extend('url', function ($url, $app) {
            $basePath = rtrim((string) parse_url((string) $app['config']['app.url'], PHP_URL_PATH), '/');

            if ($basePath !== '') {
                $url->formatHostUsing(function ($root) use ($basePath) {
                    if ($root === '' || str_ends_with($root, $basePath)) {
                        return $root;
                    }

                    return $root . $basePath;
                });
            }

            return $url;
        });
    }

    /**
     * Define your route model bindings, pattern filters, etc.
     *
     * @return void
     */
    public function boot()
    {
        //
        \Route::pattern('domain', '[a-z0-9.\-]+'); 
        parent::boot();

        // /enamad/verify and /enamad/verify/manual are public and CSRF-exempt
        // because Enamad itself posts to them, so they cannot be authenticated
        // - and each accepted call spends one HTTPS round trip on
        // api.enamad.ir (enamad.api.timeout, 30s). Unbounded, that endpoint is
        // a free amplifier aimed at a third party and a fast way to rewrite
        // enamad_status. Thirty a minute leaves the admin button and Enamad's
        // own callbacks plenty of room while capping the abuse; keying by IP
        // keeps one impatient office behind NAT from locking out the site.
        RateLimiter::for('enamad-verify', function (Request $request) {
            return Limit::perMinute(30)->by($request->ip());
        });
    }

    /**
     * Define the routes for the application.
     *
     * @return void
     */
    public function map()
    {
        $this->mapApiRoutes();

        // Gateway callbacks are registered BEFORE the web routes on purpose.
        // On a path-based install routes/web.php re-registers a whole group with
        // a '/{username}' prefix, which produces catch-alls like
        // '/{username}/success'. Laravel keeps the first matching route, so if
        // web.php went first it would swallow /zarinpal/success, /zibal/success
        // ... and the customer would land on a 404 instead of their receipt.
        $this->mapPaymentGatewayRoutes();

        $this->mapWebRoutes();

        //
    }

    /**
     * Define the "web" routes for the application.
     *
     * These routes all receive session state, CSRF protection, etc.
     *
     * @return void
     */
    protected function mapWebRoutes()
    {
        Route::middleware('web')
             ->namespace($this->namespace)
             ->group(base_path('routes/web.php'));
    }

    /**
     * Define the "api" routes for the application.
     *
     * These routes are typically stateless.
     *
     * @return void
     */
    protected function mapPaymentGatewayRoutes()
    {
        Route::middleware('web')
             ->namespace($this->namespace)
             ->group(base_path('routes/payment_gateways.php'));
    }

    protected function mapApiRoutes()
    {
        Route::prefix('api')
             ->middleware('api')
             ->namespace($this->namespace)
             ->group(base_path('routes/api.php'));
    }
}
