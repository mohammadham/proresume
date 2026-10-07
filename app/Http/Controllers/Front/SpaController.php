<?php

namespace App\Http\Controllers\Front;

use App\Http\Controllers\Controller;
use App\Models\BasicSetting;
use App\Models\Language;
use Symfony\Component\HttpFoundation\Response;

/**
 * Serves the built React SPA (frontend/dist) for the migrated public routes.
 *
 * The dist tree is built with the placeholder base `/REACTBASE/` (see
 * frontend/vite.config.js). At serve time every occurrence is replaced with
 * the runtime asset prefix `url('/') . 'react/'`, so the same build works at
 * any install path (domain root or a subdirectory like /proresume/).
 *
 * index.html additionally gets the site's own <head> additions (favicon and
 * the exact same CSS files front/layout.blade.php loads), so the React pages
 * are visually identical to the Blade pages.
 */
class SpaController extends Controller
{
    private const BASE_PLACEHOLDER = '/REACTBASE/';

    public static function assetPrefix(): string
    {
        // Trailing slash matters: the placeholder is "/REACTBASE/", so
        // "/REACTBASE/assets/app.js" must become "<base>/react/assets/app.js".
        return rtrim(url('/'), '/') . '/react/';
    }

    /** Serve an asset file from frontend/dist (js/css/images). */
    public function asset($path)
    {
        $file = realpath($this->distPath($path));
        $dist = realpath($this->distPath(''));
        if ($file === false || $dist === false || strpos($file, $dist) !== 0 || !is_file($file)) {
            abort(404);
        }

        $mime = match (strtolower(pathinfo($file, PATHINFO_EXTENSION))) {
            'js', 'mjs' => 'text/javascript',
            'css' => 'text/css',
            'html' => 'text/html',
            'svg' => 'image/svg+xml',
            'png' => 'image/png',
            'jpg', 'jpeg' => 'image/jpeg',
            'gif' => 'image/gif',
            'webp' => 'image/webp',
            'ico' => 'image/x-icon',
            'woff' => 'font/woff',
            'woff2' => 'font/woff2',
            'map' => 'application/json',
            default => 'application/octet-stream',
        };

        $content = (string) file_get_contents($file);
        if (in_array($mime, ['text/javascript', 'text/css', 'text/html', 'application/json'], true)) {
            $content = str_replace(self::BASE_PLACEHOLDER, self::assetPrefix(), $content);
        }

        return new Response($content, 200, [
            'Content-Type' => $mime,
            'Cache-Control' => 'public, max-age=3600',
        ]);
    }

    /** Serve the SPA entry for any migrated front route. */
    public function serve()
    {
        $file = $this->distPath('index.html');
        if (!is_file($file)) {
            // SPA not built yet - fall back to a clear message instead of a white page.
            return new Response(
                '<h3>React frontend build is missing.</h3>'
                . '<p>Run <code>cd frontend && npm install && npm run build</code>.</p>',
                503,
                ['Content-Type' => 'text/html; charset=utf-8']
            );
        }

        $bs = BasicSetting::first();

        $head = '<meta name="csrf-token" content="' . csrf_token() . '">'
            . '<script>window.__SITEBASE__ = "__SITEBASE__";</script>';
        if ($bs) {
            $head .= '<link rel="shortcut icon" href="' . asset('assets/front/img/' . $bs->favicon) . '" type="image/png">'
                . '<link rel="stylesheet" href="' . asset('assets/front/css/plugin.min.css') . '">'
                . '<link rel="stylesheet" href="' . asset('assets/front/css/default.css') . '">'
                . '<link rel="stylesheet" href="' . asset('assets/front/css/style.css') . '">'
                . '<link href="' . asset('assets/front/css/style-base-color.php') . '?color=' . $bs->base_color . '" rel="stylesheet">';
        }
        if ($this->currentRtl() === 1) {
            $head .= '<link rel="stylesheet" href="' . asset('assets/front/css/rtl-style.css') . '">';
        }

        // The exact same script stack front/layout.blade.php loads, so the
        // theme's own jQuery plugins (slick, magnificPopup, toastr, wow,
        // niceSelect, LazyLoad) are available to the React pages.
        $scripts = ''
            . '<script src="' . asset('assets/front/js/vendor/modernizr-3.6.0.min.js') . '"></script>'
            . '<script src="' . asset('assets/front/js/vendor/jquery-3.4.1.min.js') . '"></script>'
            . '<script src="' . asset('assets/front/js/plugin.min.js') . '"></script>'
            . '<script>"use strict"; var rtl = ' . $this->currentRtl() . '; var mainurl = ' . json_encode(url('/')) . '; var vap_pub_key = ' . json_encode((string) env('VAPID_PUBLIC_KEY')) . ';</script>'
            . '<script src="' . asset('assets/front/js/enable-push.js') . '"></script>'
            . '<script src="' . asset('assets/front/js/main.js') . '"></script>';

        $html = (string) file_get_contents($file);
        $html = str_replace('</head>', $head . '</head>', $html);
        $html = str_replace('</body>', $scripts . '</body>', $html);
        $html = str_replace(
            ['"__SITEBASE__"', self::BASE_PLACEHOLDER],
            [json_encode(url('/')), self::assetPrefix()],
            $html
        );
        // Same title the front layout blade sets; React pages update it per-route.
        $html = str_replace('__SITE_TITLE__', $bs ? (string) $bs->website_title : '', $html);

        return new Response($html, 200, ['Content-Type' => 'text/html; charset=utf-8']);
    }

    /** Current language rtl flag (mirrors the front controllers' lang lookup). */
    private function currentRtl(): int
    {
        $lang = null;
        if (session()->has('lang')) {
            $lang = Language::where('code', session()->get('lang'))->first();
        }
        if (is_null($lang)) {
            $lang = Language::where('is_default', 1)->first();
        }
        return $lang ? (int) $lang->rtl : 0;
    }

    private function distPath(string $relative): string
    {
        return base_path('frontend/dist/' . ltrim(str_replace(['..', "\\"], '', $relative), '/'));
    }
}
