<?php

namespace App\Http\Controllers\Front;

use App\Http\Controllers\Controller;
use App\Models\BasicExtended;
use App\Models\BasicSetting;
use App\Models\Bcategory;
use App\Models\Blog;
use App\Models\Faq;
use App\Models\Follower;
use App\Models\Language;
use App\Models\OfflineGateway;
use App\Models\Page;
use App\Models\Package;
use App\Models\Partner;
use App\Models\PaymentGateway;
use App\Models\Process;
use App\Models\Feature;
use App\Models\Seo;
use App\Models\Testimonial;
use App\Models\User\UserCv;
use App\Models\User\UserVcard;
use App\Models\User;
use App\Models\Subscriber;
use App\Models\HomePageText;
use App\Models\Ulink;
use App\Models\User\UserBasicSetting;
use App\Models\User\UserPermission;
use App\Http\Helpers\UserPermissionHelper;
use Carbon\Carbon;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\Auth;
use Illuminate\Support\Facades\Session;

/**
 * Read-only JSON mirror of the public Blade pages' data, plus thin JSON
 * wrappers around the real checkout/coupon/contact flows.
 *
 * Contract: every endpoint returns exactly what the corresponding Blade view
 * received from FrontendController — same fields, same translations, same
 * fallbacks — so the React pages render the same markup with the same data.
 */
class FrontApiController extends Controller
{
    /** Shared bootstrap: settings, menus, languages, auth state, urls. */
    public function bootstrap()
    {
        [$bs, $be, $currentLang, $langs] = $this->settings();

        $menus = @json_decode($bs->menu, true) ?: [];

        $popups = $currentLang->popups()->where('status', 1)
            ->orderBy('serial_number', 'ASC')
            ->get([
                'id', 'type', 'delay', 'image', 'background_image', 'title', 'text',
                'button_url', 'button_text', 'button_color', 'background_color',
                'end_date', 'end_time',
            ]);

        $user = null;
        if (Auth::check()) {
            $u = Auth::user();
            $user = [
                'id' => $u->id,
                'name' => trim(($u->first_name ?? '') . ' ' . ($u->last_name ?? '')),
            ];
        }

        return response()->json([
            'bs' => [
                'website_title' => $bs->website_title,
                'logo' => $bs->logo,
                'footer_logo' => $bs->footer_logo,
                'favicon' => $bs->favicon,
                'breadcrumb' => $bs->breadcrumb,
                'base_color' => $bs->base_color,
                'preloader_status' => $bs->preloader_status,
                'preloader' => $bs->preloader,
                'footer_text' => $bs->footer_text,
                'footer_top' => (int) $bs->top_footer_section,
                'useful_links_title' => $bs->useful_links_title,
                'newsletter_title' => $bs->newsletter_title,
                'newsletter_subtitle' => $bs->newsletter_subtitle,
                'copyright_text' => replaceBaseUrl($bs->copyright_text ?? ''),
                'copyright_section' => (int) $bs->copyright_section,
                'watermark' => [
                    'status' => $bs->watermark_status ?? 0,
                    'text' => $bs->watermark_text ?? '',
                    'url' => $bs->watermark_url ?? '',
                    'image' => $bs->watermark_image ?? '',
                    'base' => 'assets/front/img/',
                ],
                'enamad' => [
                    'status' => $bs->enamad_status ?? 0,
                    'site_id' => $bs->enamad_site_id ?? '',
                    'code' => $bs->enamad_code ?? '',
                    'logo_type' => $bs->enamad_logo_type ?? 'auto',
                ],
                'user_registraion_status' => (int) $bs->user_registraion_status,
                'user_registration_deactive_img' => $bs->user_registration_deactive_img,
                'user_registration_deactive_text' => $bs->user_registration_deactive_text,
                'is_recaptcha' => (int) $bs->is_recaptcha,
                'recaptcha_site_key' => $bs->google_recaptcha_site_key,
                'cookie_alert_status' => (int) ($be->cookie_alert_status ?? 0),
                'whatsapp' => [
                    'enabled' => (int) $bs->is_whatsapp === 1,
                    'number' => $bs->whatsapp_number,
                    'header_title' => $bs->whatsapp_header_title,
                    'popup_message' => $bs->whatsapp_popup_message,
                    'popup' => (int) $bs->whatsapp_popup,
                ],
                'tawkto' => [
                    'enabled' => (int) $bs->is_tawkto === 1,
                    'script' => $bs->tawk_to_script,
                ],
                'cookie_consent' => [
                    'message' => trans('cookie-consent::texts.message'),
                    'agree' => trans('cookie-consent::texts.agree'),
                ],
            ],
            'rtl' => (int) $currentLang->rtl,
            'lang' => $currentLang->code,
            'langs' => $langs,
            'menus' => $menus,
            'user' => $user,
            'socials' => $this->socials(),
            'ulinks' => Ulink::where('language_id', $currentLang->id)->orderby('id', 'desc')->get(['name', 'url']),
            'popups' => $popups,
            'csrf' => csrf_token(),
            'translations' => $this->translations($currentLang->code),
            'flash' => [
                'success' => session('success'),
                'error' => session('error'),
                'warning' => session('warning'),
                'login_err' => session('err'),
            ],
            'old' => old() ?: [],
            'errors' => session('errors') ? session('errors')->getMessages() : [],
            'urls' => [
                'base' => url('/'),
                'login' => route('user.login'),
                'dashboard' => route('user-dashboard'),
                'pricing' => route('front.pricing'),
                'register' => route('front.register.view', ['status' => 'STATUS', 'id' => 'ID']),
                'blogs' => route('front.blogs'),
                'blogdetails' => route('front.blogdetails', ['id' => 'ID', 'slug' => 'SLUG']),
                'templates' => route('front.templates'),
                'cvtemplates' => route('front.cv.templates'),
                'vcards' => route('front.vcards'),
                'users' => route('front.user.view'),
                'contact' => route('front.contact'),
                'faqs' => route('front.faq.view'),
                'userDetail' => $this->detailsUrlTemplate(),
                'dynamicPage' => route('front.dynamicPage', ['slug' => 'SLUG']),
                'changeLanguage' => route('changeLanguage', ''),
                'usernameCheck' => route('front.username.check', ['username' => 'USERNAME']),
                'success' => route('success.page'),
            ],
        ]);
    }

    /** Mirror of Laravel's JSON translation files (default.json + {lang}.json). */
    private function translations(string $code): array
    {
        $default = [];
        $defaultPath = resource_path('lang/default.json');
        if (is_file($defaultPath)) {
            $default = json_decode((string) file_get_contents($defaultPath), true) ?: [];
        }
        $path = resource_path('lang/' . $code . '.json');
        $lang = is_file($path) ? (json_decode((string) file_get_contents($path), true) ?: []) : [];
        return $lang + $default;
    }

    private function detailsUrlTemplate(): string
    {
        // detailsUrl() builds a user-site link; mirror its shape for the SPA.
        $user = User::where('status', 1)->first();
        if ($user) {
            $url = detailsUrl($user);
            // replace the username segment with a placeholder
            return preg_replace('/' . preg_quote($user->username, '/') . '/', 'USERNAME', $url, 1);
        }
        return url('/') . '/USERNAME';
    }

    private function settings(): array
    {
        $currentLang = null;
        if (session()->has('lang')) {
            $currentLang = Language::where('code', session()->get('lang'))->first();
        }
        if (is_null($currentLang)) {
            $currentLang = Language::where('is_default', 1)->first();
        }
        $langs = Language::get(['code', 'name'])->map(fn ($l) => ['code' => $l->code, 'name' => $l->name])->all();
        return [BasicSetting::firstOrFail(), BasicExtended::firstOrFail(), $currentLang, $langs];
    }

    private function socials()
    {
        $bs = BasicSetting::first();
        $socials = [];
        foreach (['facebook', 'twitter', 'instagram', 'linkedin', 'youtube'] as $net) {
            $url = $bs->{'website_' . $net} ?? null;
            if (!empty($url)) {
                $socials[] = ['icon' => 'fab fa-' . $net, 'url' => $url];
            }
        }
        return $socials;
    }

    public function home()
    {
        [$bs, $be, $currentLang] = $this->settings();
        $lang_id = $currentLang->id;

        $featured = User::where([['featured', 1], ['status', 1]])
            ->whereHas('memberships', function ($q) {
                $q->where('status', '=', 1)
                    ->where('start_date', '<=', Carbon::now()->format('Y-m-d'))
                    ->where('expire_date', '>=', Carbon::now()->format('Y-m-d'));
            })->orderBy('feature_time', 'DESC')->get();

        $templates = User::where([['preview_template', 1], ['status', 1], ['online_status', 1]])
            ->whereHas('memberships', function ($q) {
                $q->where('status', '=', 1)
                    ->where('start_date', '<=', Carbon::now()->format('Y-m-d'))
                    ->where('expire_date', '>=', Carbon::now()->format('Y-m-d'));
            })->orderBy('template_serial_number', 'ASC')->get();

        $blogs = Blog::where('language_id', $lang_id)->orderBy('id', 'DESC')->take(2)->get();

        return response()->json([
            'seo' => Seo::where('language_id', $lang_id)->first(),
            'be' => [
                'hero_section_title' => $be->hero_section_title,
                'hero_section_text' => $be->hero_section_text,
                'hero_section_button_url' => $be->hero_section_button_url,
                'hero_section_button_text' => $be->hero_section_button_text,
                'hero_section_video_url' => $be->hero_section_video_url,
                'hero_img' => $be->hero_img,
                'package_features' => $be->package_features ? json_decode($be->package_features, true) : [],
                'base_currency_symbol' => $be->base_currency_symbol,
                'base_currency_symbol_position' => $be->base_currency_symbol_position,
            ],
            'bs' => [
                'intro_section' => (int) $bs->intro_section,
                'intro_main_image' => $bs->intro_main_image,
                'intro_title' => $bs->intro_title,
                'intro_subtitle' => $bs->intro_subtitle,
                'intro_text' => nl2br($bs->intro_text ?? ''),
                'feature_section' => (int) $bs->feature_section,
                'feature_title' => $bs->feature_title,
                'process_section' => (int) $bs->process_section,
                'work_process_title' => $bs->work_process_title,
                'work_process_subtitle' => $bs->work_process_subtitle,
                'templates_section' => (int) $bs->templates_section,
                'preview_templates_title' => $bs->preview_templates_title,
                'preview_templates_subtitle' => $bs->preview_templates_subtitle,
                'featured_users_section' => (int) $bs->featured_users_section,
                'featured_users_title' => $bs->featured_users_title,
                'featured_users_subtitle' => $bs->featured_users_subtitle,
                'pricing_section' => (int) $bs->pricing_section,
                'pricing_title' => $bs->pricing_title,
                'pricing_subtitle' => $bs->pricing_subtitle,
                'testimonial_section' => (int) $bs->testimonial_section,
                'testimonial_title' => $bs->testimonial_title,
                'testimonial_subtitle' => $bs->testimonial_subtitle,
                'news_section' => (int) $bs->news_section,
                'blog_title' => $bs->blog_title,
                'blog_subtitle' => $bs->blog_subtitle,
                'partners_section' => (int) $bs->partners_section,
            ],
            'processes' => Process::where('language_id', $lang_id)->orderBy('serial_number', 'ASC')->get(),
            'features' => Feature::where('language_id', $lang_id)->orderBy('serial_number', 'ASC')->get(),
            'featured_users' => $featured->map(fn ($u) => $this->userCard($u)),
            'templates' => $templates->map(fn ($u) => [
                'id' => $u->id,
                'username' => $u->username,
                'name' => $u->name,
                'template_name' => $u->template_name,
                'template_img' => $u->template_img,
                'url' => detailsUrl($u),
            ]),
            'testimonials' => Testimonial::where('language_id', $lang_id)->orderBy('serial_number', 'ASC')->get(),
            'blogs' => $blogs->map(fn ($b) => $this->blogCard($b)),
            'partners' => Partner::where('language_id', $lang_id)->orderBy('serial_number', 'ASC')->get(),
            'terms' => $this->terms(false),
            'allPfeatures' => $be->package_features ? json_decode($be->package_features, true) : [],
            'packages' => $this->packages(false),
        ]);
    }

    private function terms(bool $featuredOnly = true): array
    {
        $terms = [];
        $q = Package::query()->where('status', '1');
        if ($featuredOnly) {
            $q->where('featured', '1');
        }
        foreach (['monthly' => 'Monthly', 'yearly' => 'Yearly', 'lifetime' => 'Lifetime'] as $term => $label) {
            if ((clone $q)->where('term', $term)->count() > 0) {
                $terms[] = $label;
            }
        }
        return $terms;
    }

    private function packages(bool $featuredOnly = true)
    {
        $q = Package::query()->where('status', '1');
        if ($featuredOnly) {
            $q->where('featured', '1');
        }
        return $q->get()->map(fn ($p) => $this->packageCard($p));
    }

    /** Mirror of the pricing card feature list logic in front/pricing + front/index. */
    private function packageCard($p): array
    {
        $pFeatures = json_decode($p->features, true);
        $themes = $p->themes ? count(json_decode($p->themes, true)) : 0;

        $items = [
            ['key' => 'Themes', 'checked' => $themes > 0, 'note' => $themes == 999999 ? 'unlimited' : ($themes > 0 ? "({$themes})" : '')],
        ];

        $allPfeatures = BasicExtended::select('package_features')->firstOrFail()->package_features;
        $allPfeatures = $allPfeatures ? json_decode($allPfeatures, true) : [];

        foreach ($allPfeatures as $feature) {
            $has = is_array($pFeatures) && in_array($feature, $pFeatures);
            switch ($feature) {
                case 'vCard':
                    $items[] = ['key' => 'vCard', 'checked' => $has && $p->number_of_vcards > 0, 'note' => empty($p->number_of_vcards) ? '' : ($p->number_of_vcards == 999999 ? 'unlimited' : "({$p->number_of_vcards})")];
                    break;
                case 'Blog':
                    $items[] = ['key' => 'Blog', 'checked' => $has && $p->number_of_blogs > 0, 'note' => empty($p->number_of_blogs) ? '' : ($p->number_of_blogs == 999999 ? 'unlimited' : "({$p->number_of_blogs})")];
                    $items[] = ['key' => 'Blog Category', 'checked' => (bool) $p->number_of_blog_categories, 'note' => $p->number_of_blog_categories == 999999 ? 'unlimited' : ($p->number_of_blog_categories > 0 ? " ({$p->number_of_blog_categories})" : '')];
                    break;
                case 'Portfolio':
                    $items[] = ['key' => 'Portfolio', 'checked' => $has && $p->number_of_portfolios > 0, 'note' => empty($p->number_of_portfolios) ? '' : ($p->number_of_portfolios == 999999 ? 'unlimited' : "({$p->number_of_portfolios})")];
                    $items[] = ['key' => 'Portfolio Category', 'checked' => (bool) $p->number_of_portfolio_categories, 'note' => $p->number_of_portfolio_categories == 999999 ? 'unlimited' : ($p->number_of_portfolio_categories > 0 ? " ({$p->number_of_portfolio_categories})" : '')];
                    break;
                case 'Service':
                    $items[] = ['key' => 'Service', 'checked' => $has && $p->number_of_services > 0, 'note' => empty($p->number_of_services) ? '' : ($p->number_of_services == 999999 ? 'unlimited' : "({$p->number_of_services})")];
                    break;
                case 'Skill':
                    $items[] = ['key' => 'Skill', 'checked' => $has && $p->number_of_skills > 0, 'note' => empty($p->number_of_skills) ? '' : ($p->number_of_skills == 999999 ? 'unlimited' : "({$p->number_of_skills})")];
                    break;
                case 'Experience':
                    $items[] = ['key' => 'Experience', 'checked' => $has && $p->number_of_job_expriences > 0, 'note' => empty($p->number_of_skills) ? '' : ($p->number_of_skills == 999999 ? 'unlimited' : "({$p->number_of_skills})")];
                    break;
                case 'Custom Domain':
                case 'Subdomain':
                case 'QR Builder':
                case 'Online CV & Export':
                case 'Follow/Unfollow':
                case 'Achievements':
                case 'Testimonial':
                case 'Appointment':
                case 'Google Analytics':
                case 'Disqus':
                case 'WhatsApp':
                case 'Facebook Pixel':
                case 'Tawk.to':
                    $items[] = ['key' => $feature, 'checked' => $has, 'note' => ''];
                    break;
            }
        }

        $items[] = ['key' => 'Languages', 'checked' => !empty($p->number_of_languages) && $p->number_of_languages > 0, 'note' => $p->number_of_languages == 999999 ? 'unlimited' : ($p->number_of_languages > 0 ? " ({$p->number_of_languages})" : '')];
        $items[] = ['key' => 'Education', 'checked' => !empty($p->number_of_education) && $p->number_of_education > 0, 'note' => $p->number_of_education == 999999 ? 'unlimited' : ($p->number_of_education > 0 ? " ({$p->number_of_education})" : '')];

        $trial = $p->is_trial === '1' && $p->price != 0;
        $price = $p->price == 0 ? null : format_price($p->price);

        return [
            'id' => $p->id,
            'title' => __($p->title),
            'term' => __($p->term),
            'term_raw' => $p->term,
            'price' => $price,
            'trial' => $trial,
            'trial_days' => $p->trial_days,
            'items' => $items,
            'url' => route('front.register.view', ['status' => 'regular', 'id' => $p->id]),
            'trial_url' => $trial ? route('front.register.view', ['status' => 'trial', 'id' => $p->id]) : null,
        ];
    }

    public function pricing()
    {
        [$bs, $be, $currentLang] = $this->settings();

        return response()->json([
            'seo' => Seo::where('language_id', $currentLang->id)->first(),
            'bex' => [
                'base_currency_symbol' => $be->base_currency_symbol,
                'base_currency_symbol_position' => $be->base_currency_symbol_position,
            ],
            'terms' => $this->terms(false),
            'allPfeatures' => $be->package_features ? json_decode($be->package_features, true) : [],
            'packages' => $this->packages(false),
        ]);
    }

    public function step1($status, $id)
    {
        Session::forget('coupon');
        Session::forget('coupon_amount');
        if (Auth::check()) {
            return response()->json(['redirect' => route('user.plan.extend.index')]);
        }
        [$bs] = $this->settings();
        $package = Package::findOrFail($id);
        $features = !empty($package->features) ? json_decode($package->features, true) : [];
        $hasSubdomain = is_array($features) && in_array('Subdomain', $features);

        return response()->json([
            'status' => $status,
            'id' => $id,
            'package' => ['id' => $package->id, 'title' => __($package->title)],
            'hasSubdomain' => $hasSubdomain,
            'website_host' => env('WEBSITE_HOST'),
            'registration_open' => (int) $bs->user_registraion_status === 1,
            'deactive_img' => $bs->user_registration_deactive_img,
            'deactive_text' => $bs->user_registration_deactive_text,
        ]);
    }

    public function checkUsername($username)
    {
        return response()->json(User::where('username', $username)->count() > 0);
    }

    /** JSON wrapper over FrontendController@checkout (front.checkout.view). */
    public function register(Request $request)
    {
        $response = app(FrontendController::class)->checkout($request);

        if ($response instanceof \Illuminate\Http\RedirectResponse) {
            $errors = $response->getSession()->get('errors');
            if ($errors && $errors->any()) {
                return response()->json(['errors' => $errors->getMessages()], 422);
            }
            return response()->json(['next' => route('front.registration.step2')]);
        }
        return $response;
    }

    /** Data for front.checkout (step2), read from the same session('data'). */
    public function checkoutSummary()
    {
        $data = session()->get('data');
        if (empty($data)) {
            return response()->json(['redirect' => route('front.pricing')]);
        }
        [$bs] = $this->settings();
        $package = $data['package'];
        $cAmount = session()->has('coupon_amount') ? session()->get('coupon_amount') : 0;

        $today = Carbon::today();
        $expire = $data['status'] === 'trial'
            ? $today->copy()->addDay($package->trial_days)->format('d-m-Y')
            : match ($package->term) {
                'daily' => $today->copy()->addDay()->format('d-m-Y'),
                'weekly' => $today->copy()->addWeek()->format('d-m-Y'),
                'monthly' => $today->copy()->addMonth()->format('d-m-Y'),
                'lifetime' => Carbon::maxValue()->format('d-m-Y'),
                default => $today->copy()->addYear()->format('d-m-Y'),
            };

        $methods = PaymentGateway::query()->where('status', 1)->get(['name'])
            ->merge(OfflineGateway::where('status', 1)->get(['name']));

        return response()->json([
            'username' => $data['username'],
            'email' => $data['email'],
            'status' => $data['status'],
            'id' => $data['id'],
            'coupon_amount' => $cAmount,
            'coupon_applied' => session()->has('coupon'),
            'package' => [
                'id' => $package->id,
                'title' => __($package->title),
                'price' => $package->price,
                'price_formatted' => format_price($package->price),
                'term' => $package->term,
                'trial_days' => $package->trial_days,
            ],
            'start_date' => $today->format('d-m-Y'),
            'expire_date' => $expire,
            'payment_methods' => $methods->pluck('name'),
            'offline_names' => OfflineGateway::where('status', 1)->pluck('name')->all(),
            'recaptcha' => (int) $bs->is_recaptcha,
            'submit_url' => route('front.membership.checkout'),
            'instructions_url' => route('front.payment.instructions'),
            'coupon_url' => route('front.membership.coupon'),
            'stripe_key' => $this->stripeKey(),
            'anet' => $this->anetInfo(),
        ]);
    }

    /** Mirror of the checkout blade: stripe publishable key from gateway info. */
    private function stripeKey(): string
    {
        $gateway = PaymentGateway::where('keyword', 'stripe')->first();
        $info = $gateway ? json_decode((string) $gateway->information) : null;
        return $info->key ?? '';
    }

    /** Mirror of the checkout blade: Authorize.net Accept.js config (gateway id 20). */
    private function anetInfo(): array
    {
        $anet = PaymentGateway::find(20);
        if (!$anet) {
            return ['public_key' => '', 'login_id' => '', 'test' => 0, 'src' => ''];
        }
        $info = method_exists($anet, 'convertAutoData') ? $anet->convertAutoData() : [];
        $test = (int) ($info['sandbox_check'] ?? 0);
        return [
            'public_key' => $info['public_key'] ?? '',
            'login_id' => $info['login_id'] ?? '',
            'test' => $test,
            'src' => $test === 1 ? 'https://jstest.authorize.net/v1/Accept.js' : 'https://js.authorize.net/v1/Accept.js',
        ];
    }

    /** JSON wrapper over Front\CheckoutController@checkout (front.membership.checkout). */
    public function membershipCheckout(Request $request)
    {
        $response = app(\App\Http\Controllers\Front\CheckoutController::class)->checkout($request);

        if ($response instanceof \Illuminate\Http\RedirectResponse) {
            $errors = $response->getSession()->get('errors');
            if ($errors && $errors->any()) {
                return response()->json(['errors' => $errors->getMessages()], 422);
            }
            // Gateway redirect or success page: the browser follows it.
            return response()->json(['redirect' => $response->getTargetUrl()]);
        }
        return $response;
    }

    /** JSON wrapper over Front\CheckoutController@coupon (front.membership.coupon). */
    public function coupon(Request $request)
    {
        $response = app(\App\Http\Controllers\Front\CheckoutController::class)->coupon($request);
        if ($response instanceof \Illuminate\Http\Response || is_string($response)) {
            return response()->json(['status' => (string) $response]);
        }
        return $response;
    }

    /** JSON wrapper over FrontendController@paymentInstruction. */
    public function paymentInstructions(Request $request)
    {
        return app(FrontendController::class)->paymentInstruction($request);
    }

    public function blogs(Request $request)
    {
        [$bs, $be, $currentLang] = $this->settings();
        $lang_id = $currentLang->id;

        $category = $request->category;
        $term = $request->term;

        $blogs = Blog::when($category, fn ($query, $category) => $query->where('bcategory_id', $category))
            ->when($term, fn ($query, $term) => $query->where('title', 'like', '%' . $term . '%'))
            ->when($currentLang, fn ($query, $currentLang) => $query->where('language_id', $currentLang->id))
            ->orderBy('serial_number', 'ASC')->paginate(3);

        return response()->json([
            'seo' => Seo::where('language_id', $lang_id)->first(),
            'bcats' => Bcategory::where('language_id', $lang_id)->where('status', 1)->orderBy('serial_number', 'ASC')->get(['id', 'name']),
            'blogs' => collect($blogs->items())->map(fn ($b) => $this->blogCard($b)),
            'current_page' => $blogs->currentPage(),
            'last_page' => $blogs->lastPage(),
            'total' => $blogs->total(),
        ]);
    }

    private function blogCard($b): array
    {
        return [
            'id' => $b->id,
            'slug' => $b->slug,
            'title' => $b->title,
            'category_id' => $b->bcategory->id ?? null,
            'category_name' => $b->bcategory->name ?? '',
            'created_at' => Carbon::parse($b->created_at)->format('F j, Y'),
            'main_image' => $b->main_image,
            'url' => route('front.blogdetails', ['id' => $b->id, 'slug' => $b->slug]),
        ];
    }

    public function blogDetails($slug, $id)
    {
        [$bs, $be, $currentLang] = $this->settings();
        $lang_id = $currentLang->id;
        $blog = Blog::findOrFail($id);

        return response()->json([
            'blog' => [
                'id' => $blog->id,
                'title' => $blog->title,
                'main_image' => $blog->main_image,
                'content' => replaceBaseUrl($blog->content),
                'share_url' => urlencode(url()->current()),
            ],
            'bcats' => Bcategory::where('status', 1)->where('language_id', $lang_id)->orderBy('serial_number', 'ASC')->get(['id', 'name']),
            'disqus' => ['enabled' => (int) $bs->is_disqus === 1, 'shortname' => $bs->disqus_shortname],
        ]);
    }

    public function contact()
    {
        [$bs, $be] = $this->settings();

        return response()->json([
            'seo' => Seo::where('language_id', session()->has('lang') ? session()->get('lang') : Language::where('is_default', 1)->first()->id)->first(),
            'addresses' => array_filter(explode(PHP_EOL, $be->contact_addresses ?? '')),
            'phones' => array_filter(explode(',', $be->contact_numbers ?? '')),
            'mails' => array_filter(explode(',', $be->contact_mails ?? '')),
            'contact_text' => $bs->contact_text,
            'is_recaptcha' => (int) $bs->is_recaptcha,
        ]);
    }

    /** JSON wrapper over FrontendController@adminContactMessage. */
    public function contactMessage(Request $request)
    {
        $response = app(FrontendController::class)->adminContactMessage($request);
        if ($response instanceof \Illuminate\Http\RedirectResponse) {
            $errors = $response->getSession()->get('errors');
            if ($errors && $errors->any()) {
                return response()->json(['errors' => $errors->getMessages()], 422);
            }
            return response()->json(['ok' => true, 'message' => __('Your message has been successfully sent.')]);
        }
        return $response;
    }

    public function subscribe(Request $request)
    {
        $validator = \Illuminate\Support\Facades\Validator::make($request->all(), [
            'email' => 'required|email|unique:subscribers',
        ]);
        if ($validator->fails()) {
            return response()->json(['errors' => $validator->getMessageBag()->toArray()]);
        }
        $subsc = new Subscriber;
        $subsc->email = $request->email;
        $subsc->save();
        return response()->json(['message' => __('You are subscribed successfully')], 200);
    }

    public function faqs()
    {
        [$bs, $be, $currentLang] = $this->settings();
        return response()->json([
            'seo' => Seo::where('language_id', $currentLang->id)->first(),
            'faqs' => Faq::where('language_id', $currentLang->id)->orderBy('serial_number', 'DESC')->get(['question', 'answer']),
        ]);
    }

    public function templates()
    {
        [$bs, $be, $currentLang] = $this->settings();
        $templates = User::where([['preview_template', 1], ['status', 1], ['online_status', 1]])
            ->whereHas('memberships', function ($q) {
                $q->where('status', '=', 1)
                    ->where('start_date', '<=', Carbon::now()->format('Y-m-d'))
                    ->where('expire_date', '>=', Carbon::now()->format('Y-m-d'));
            })->orderBy('template_serial_number', 'ASC')->get();

        return response()->json([
            'seo' => Seo::where('language_id', $currentLang->id)->first(),
            'templates_section' => (int) $bs->templates_section,
            'templates' => $templates->map(fn ($u) => [
                'id' => $u->id,
                'name' => $u->name,
                'template_name' => $u->template_name,
                'template_img' => $u->template_img,
                'url' => detailsUrl($u),
            ]),
        ]);
    }

    public function cvtemplates()
    {
        [$bs, $be, $currentLang] = $this->settings();
        $cvs = UserCv::where('status', '1')->where('preview_template_status', '1')
            ->orderBy('preview_template_serial_number', 'ASC')->get();

        return response()->json([
            'seo' => Seo::where('language_id', $currentLang->id)->first(),
            'cvs' => $cvs->map(fn ($c) => [
                'id' => $c->id,
                'preview_template_name' => $c->preview_template_name,
                'preview_template_image' => $c->preview_template_image,
                'url' => $c->user->username . '/cv/' . $c->id,
            ]),
        ]);
    }

    public function vcards()
    {
        [$bs, $be, $currentLang] = $this->settings();
        $vcards = UserVcard::where('status', '1')->where('preview_template_status', '1')
            ->orderBy('preview_template_serial_number', 'ASC')->get();

        return response()->json([
            'seo' => Seo::where('language_id', $currentLang->id)->first(),
            'vcards' => $vcards->map(fn ($v) => [
                'id' => $v->id,
                'preview_template_name' => $v->preview_template_name,
                'preview_template_image' => $v->preview_template_image,
                'url' => $v->user->username . '/vcard/' . $v->id,
            ]),
        ]);
    }

    /** Mirror of FrontendController@users (search filters + pagination). */
    public function users(Request $request)
    {
        [$bs, $be, $currentLang] = $this->settings();

        $userIds = [];
        if (!empty($request->designation)) {
            $userIds = HomePageText::where('designation', 'like', '%' . $request->designation . '%')
                ->select('user_id')->pluck('user_id')->unique()->all();
        }

        $users = User::where('status', 1)
            ->when($request->designation, fn ($q) => $q->whereIn('id', $userIds))
            ->when($request->search, function ($q) use ($request) {
                $s = $request->search;
                $q->where(function ($sub) use ($s) {
                    $sub->where('username', 'like', '%' . $s . '%')
                        ->orWhere('first_name', 'like', '%' . $s . '%')
                        ->orWhere('last_name', 'like', '%' . $s . '%');
                });
            })
            ->when($request->location, function ($q) use ($request) {
                $l = $request->location;
                $q->where(function ($sub) use ($l) {
                    $sub->where('city', 'like', '%' . $l . '%')
                        ->orWhere('country', 'like', '%' . $l . '%');
                });
            })
            ->orderBy('id', 'DESC')->paginate(9);

        return response()->json([
            'seo' => Seo::where('language_id', $currentLang->id)->first(),
            'users' => collect($users->items())->map(fn ($u) => $this->userCard($u, withCity: true)),
            'current_page' => $users->currentPage(),
            'last_page' => $users->lastPage(),
            'total' => $users->total(),
        ]);
    }

    private function userCard($u, bool $withCity = false): array
    {
        $permissions = [];
        $currentPackage = UserPermissionHelper::userPackage($u->id);
        if (!empty($currentPackage)) {
            $preferences = UserPermission::where([['user_id', $u->id], ['package_id', $currentPackage->package_id]])->first();
            $permissions = isset($preferences) ? json_decode($preferences->permissions, true) : [];
        }

        return [
            'id' => $u->id,
            'username' => $u->username,
            'name' => trim(($u->first_name ?? '') . ' ' . ($u->last_name ?? '')),
            'photo' => isset($u->photo) ? asset('assets/front/img/user/' . $u->photo) : asset('assets/admin/img/propics/blank_user.jpg'),
            'city' => $u->city ?? '',
            'country' => $u->country ?? '',
            'socials' => $u->social_media->map(fn ($s) => ['icon' => $s->icon, 'url' => $s->url]),
            'url' => detailsUrl($u),
            'can_follow' => in_array('Follow/Unfollow', (array) $permissions),
            'is_following' => Auth::check() && Follower::where('follower_id', Auth::id())->where('following_id', $u->id)->count() > 0,
            'follow_url' => route('user.follow', ['id' => $u->id]),
            'unfollow_url' => route('user.unfollow', $u->id),
        ];
    }

    public function dynamicPage($slug)
    {
        $page = Page::where('slug', $slug)->firstOrFail();
        return response()->json([
            'page' => ['name' => $page->name, 'title' => $page->title, 'body' => replaceBaseUrl($page->body)],
        ]);
    }

    /** Clears the one-shot session flashes after the SPA toasted them. */
    public function flashClear()
    {
        session()->forget(['success', 'error', 'warning', 'err']);
        return response()->json(['ok' => true]);
    }
}
