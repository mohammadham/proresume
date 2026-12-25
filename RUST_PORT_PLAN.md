# پلن انتقال ProResume از Laravel PHP به Laravel Rust

> نسخه: ۱.۰ — تاریخ: ۲۰۲۶/۱۲/۲۱
> منبع گراف: [`docs/rust-port/PROJECT_GRAPH.md`](docs/rust-port/PROJECT_GRAPH.md) و [`docs/rust-port/project-graph.json`](docs/rust-port/project-graph.json)
> گزارش تغییرات (فقط اضافه‌شدنی): [`RUST_PORT_CHANGES.md`](RUST_PORT_CHANGES.md)
> وضعیت مسیرها: [`docs/rust-port/PARITY.md`](docs/rust-port/PARITY.md)

## ۱. خلاصه اجرایی

ProResume یک سرویس SaaS چندمستأجری (رزومه‌ساز، وی‌کارت، سایت شخصی، وبلاگ، نوبت‌دهی و فروش اشتراک) است که روی Laravel 9 (PHP 8.3) و MariaDB با ۸۰ جدول اجرا می‌شود. در برنچ `react-frontend`، بخش عمومی سایت به یک SPA سبک React 18 (حدود ۲۷۰۰ خط، بدون کتابخانه UI) منتقل شده و پنل کاربر و ادمین هنوز Blade هستند.

هدف: ساخت یک اپلیکیشن **Laravel for Rust** (کرِیت `laravel-rust` نسخه ۰٫۴) در پوشه `rust/` که همان سایت، همان قالب‌ها، همان داده‌ها و همان امکانات را ارائه می‌دهد، **بدون هیچ تغییری در کد اصلی PHP**. نسخه PHP تا زمان تأیید کامل تطابق، دست‌نخورده و قابل اجرا باقی می‌ماند و دو نسخه در کنار هم روی یک دیتابیس اجرا می‌شوند (Rust روی پورت ۸۰۱۰، PHP روی ۸۰۰۱).

## ۲. یافته‌های گراف پروژه

| شاخص | مقدار |
|---|---:|
| فایل‌های PHP (کنترلر/مدل/کانفیگ/روت) | ۱۱۷۰ |
| کنترلرها | ۱۵۸ |
| مدل‌ها | ۷۷ |
| مهاجرت‌ها (database + updater) | ۸۸ |
| ویوهای Blade | ۷۷۸ |
| مسیرهای تعریف‌شده (route:list) | ۸۴۲ |
| جداول دیتابیس زنده | ۸۰ |
| فایل‌های SPA ری‌اکت | ۱۸ (۲۷۰۰ خط) |
| فایل‌های ترجمه JSON | ۱۳ (سه فضای نام admin/user/front در سه زبان en/ar/fa) |
| درگاه‌های پرداخت | ۲۵ درگاه آنلاین + درگاه‌های آفلاین (۶ درگاه ایرانی: زرین‌پال، زیبال، آیدی‌پی، نکست‌پی، پی‌آی‌آر، ملت) |

### لایه‌ها و جریان درخواست

1. **عمومی (SPA):** مرورگر → `/api/front/*` (در `routes/react_front.php`، کنترلر `FrontApiController`) → مدل‌ها → MariaDB. روت‌های صفحه‌ای SPA توسط `SpaController` پوسته HTML را با CSS/JS قالب کلاسیک و `__SITEBASE__` برمی‌گردانند.
2. **عمومی (Blade):** روت‌های `front.*` → `FrontendController` (۱۸۵۰ خط) → ویوهای `resources/views/front/*`.
3. **میکروسایت کاربران:** `/{username}`، `/{username}/cv/{id}`، `/{username}/vcard/{id}`، وبلاگ/نمونه‌کار/خدمات/نوبت‌دهی مستأجر → `FrontendController` + ویوهای `user-front`، `vcard`، `cv`.
4. **پنل کاربر:** `/user/*` (۷۵ کنترلر) → `app/Http/Controllers/User/*` → ویوهای `resources/views/user/*`.
5. **پنل ادمین:** `/admin/*` (۵۰ کنترلر) → `app/Http/Controllers/Admin/*` → ویوهای `resources/views/admin/*`.
6. **پرداخت:** `routes/payment_gateways.php` + `Front\CheckoutController` + `Payment\*` و `User\Payment\*`.
7. **API موبایل:** `/api/v1/*` با Sanctum (`API\AuthController`, `ProviderController`, `AppointmentController`).

نکته‌های مهم داده‌ای که در پیاده‌سازی لحاظ شده‌اند:
- در `basic_settings` ستون‌های `menu` و `website_facebook` و … وجود ندارند؛ بنابراین خروجی bootstrap در PHP برای `menus` و `socials` آرایه خالی است و Rust باید **عیناً** همان را برگرداند.
- `basic_settings` و `basic_extendeds` چند ردیفی (به‌ازای هر زبان) هستند؛ `FrontApiController` برای bootstrap از `firstOrFail()` استفاده می‌کند اما `format_price()` و ترجمه‌ها بر اساس زبان جاری کار می‌کنند.
- `users` ستون `name` ندارد؛ در `templates` مقدار `name` ممکن است `null` باشد و کارت کاربران از `first_name + last_name` ساخته می‌شود.
- `detailsUrl` در PHP برابر `//{WEBSITE_HOST}/{username}` است (بدون پروتکل و پورت).
- رمزهای عبور با bcrypt ذخیره شده‌اند؛ توکن‌های Sanctum در `personal_access_tokens` با هش SHA-256 نگهداری می‌شوند.

## ۳. اصول انتقال

1. **عدم آسیب به اصل:** هیچ فایلی از Laravel PHP، `public/`، `resources/`، `.env` و دیتابیس اصلی تغییر نمی‌کند. همه کد جدید در `rust/`، `tools/rust-port/`، `docs/rust-port/` و دو فایل MD جدید است.
2. **هم‌زیستی:** Rust تا پایان انتقال روی پورت جدا اجرا می‌شود و می‌تواند پشت یک ریورس‌پروکسی مسیرهای پورت‌شده را تحویل بگیرد؛ بقیه مسیرها به PHP پروکسی می‌شوند.
3. **مالکیت اسکیما:** تا پیش از تأیید مهاجرت‌های Rust، اسکیما در اختیار PHP است. Rust روی دیتابیس موجود فقط با SQL خام کار می‌کند و مهاجرت مخرب اجرا نمی‌کند.
4. **تطابق رفتاری، نه ترجمه تحت‌اللفظی:** هر پاسخ JSON و هر صفحه باید همان شکل، همان کلیدها، همان مقادیر و همان کد وضعیت PHP را بدهد (تست تطابق با خروجی ضبط‌شده PHP).
5. **ثبت تغییرات:** هر تغییر در انتهای `RUST_PORT_CHANGES.md` ثبت می‌شود.

## ۴. معماری مقصد (Laravel for Rust)

```
rust/
├─ Cargo.toml                  laravel-rust 0.4 (features: database-mysql, database-sqlite)
├─ .env                        APP_URL=http://127.0.0.1:8010، DATABASE_URL=mariadb://root@127.0.0.1:3306/proresume
├─ frontend/                   کپی SPA ری‌اکت (base=/react/) — قابل ارتقا و تکمیل
├─ public/react/               خروجی بیلد SPA که Rust سرو می‌کند
├─ resources/lang/*.json       کپی فایل‌های ترجمه جلویی (default/en/ar/fa/vcard)
└─ src/
   ├─ app.rs                   Application::configure + روت‌ها + میان‌افزار
   ├─ routes/web.rs            /api/front/*، صفحات SPA، /assets/*، تغییر زبان
   ├─ routes/api.rs            /api/v1/* (احراز هویت توکنی، ارائه‌دهندگان، نوبت‌ها)
   ├─ http/handlers/front_api.rs   پورت ۱:۱ FrontApiController
   ├─ http/handlers/spa.rs         پوسته SPA + تغییر زبان + flash
   ├─ http/handlers/assets.rs      سرو دارایی‌های قالب از ../public (فقط خواندن)
   ├─ http/handlers/api_v1.rs      API موبایل
   └─ support/                 ترجمه، URL، دسترسی داده (db::query! + FromRow)
```

- **فرانت‌اند:** همان SPA ری‌اکت (سبک، بدون وابستگی اضافه) در `rust/frontend` بیلد و توسط Rust سرو می‌شود. ارتقاهای بعدی (کدسپلیت، حذف jQuery از مسیرهای SPA، Preact در صورت نیاز) در همین پوشه انجام می‌شود.
- **دیتابیس:** اتصال مستقیم به MariaDB موجود با `mariadb://`. برای تست‌های خودکار Rust از SQLite/دیتابیس آزمایشی استفاده می‌شود.
- **نشست:** کوکی رمزنگاری‌شده Laravel Rust (`SESSION_DRIVER=cookie`) با توکن CSRF سازگار با هدر `X-CSRF-TOKEN` که SPA می‌فرستد. نشست‌های PHP قابل انتقال نیستند (طبیعی است؛ کاربران دوباره وارد می‌شوند).
- **دارایی‌ها:** مسیر `/assets/{*path}` از `../public/assets` (فقط خواندن) سرو می‌کند؛ `style-base-color.php` به‌صورت CSS ایستا با رنگ پویا تولید می‌شود.

## ۵. نقشه راه فازها

### فاز ۰ — گراف، پلن و لاگ (انجام شد)
- استخراج گراف ایستا از PHP/Blade/روت‌ها/مهاجرت‌ها/SPA و تولید `PROJECT_GRAPH.md` + `project-graph.json`.
- تهیه این پلن و فایل `RUST_PORT_CHANGES.md`.
- راه‌اندازی MariaDB و سرور PHP مرجع (`127.0.0.1:8001`) و ضبط پاسخ‌های مرجع `/api/front/*`.

### فاز ۱ — اسکلت Rust، سرو SPA و API عمومی (هسته اصلی)
- ساخت اپ Laravel Rust 0.4 در `rust/`، اتصال به MariaDB، حذف کدهای نمونه (Inertia/Welcome).
- کپی و بیلد SPA ری‌اکت در `rust/frontend` با `base: '/react/'` و سرو آن در `rust/public/react`.
- پورت کامل `FrontApiController` (۲۱ اندپوینت):
  - خواندنی: `bootstrap`, `home`, `pricing`, `register/{status}/{id}`, `check-username/{username}`, `checkout-summary`, `blogs`, `blogs/{slug}/{id}`, `contact`, `faqs`, `templates`, `cv-templates`, `vcards`, `users`, `pages/{slug}`.
  - نوشتنی: `subscribe`, `contact-message`, `coupon`, `flash-clear`, `register`, `membership-checkout` (در گام بعدی: اتصال به درگاه).
- سرو صفحات عمومی SPA و `/assets/*` و `/changelanguage/{lang}`.
- تست تطابق با خروجی PHP (نرمال‌سازی هاست/پورت).

### فاز ۲ — ثبت‌نام، ورود، چک‌اوت و درگاه‌های ایرانی
- پورت `FrontendController@checkout` و `CheckoutController@checkout/coupon/paymentInstruction`.
- ورود/ثبت‌نام کاربر (`/login`, `/register`, `/forgot`) با نشست Rust و هش bcrypt سازگار با PHP.
- درگاه‌های ایرانی به ترتیب: زرین‌پال، زیبال، آیدی‌پی، زرین‌پال/نکست‌پی، پی‌آی‌آر، ملت (کال‌بک‌ها در `routes/api.rs` و تأیید امضای سروربه‌سرور).
- ایمیل تراکنشی با `laravel::mail` (جایگزین `MegaMailer` و قالب‌های `email_templates`).

### فاز ۳ — API موبایل `/api/v1/*`
- `register`, `login`, `logout`, `profile` با توکن سازگار Sanctum (`id|plain` + SHA-256 در `personal_access_tokens`).
- `providers`, `providers/map`, `providers/{id}`.
- `appointments/slots/{provider}`, `appointments` (ثبت)، `appointments` (لیست من).

### فاز ۴ — پنل کاربر
- داشبورد، پروفایل، تنظیمات پایه، تم/رنگ، زبان، منو، سوشال، QR، گالری، فرایند کار، ویژگی‌ها.
- سازنده رزومه (CV) و بخش‌ها، وی‌کارت و زیرمجموعه‌ها (خدمات/پروژه‌ها/نظرات/درباره/رنگ/کلیدواژه)، وبلاگ، نمونه‌کار، خدمات، مهارت‌ها، دستاوردها، تجربیات، تحصیلات، نظرات مشتریان، دنبال‌کننده‌ها، دامنه/زیردامنه، ایمیل‌ها، تیکت/مشتریان، درگاه‌های کاربر، API Integration.
- الگو: هر کنترلر PHP → یک ماژول handler در Rust + ویوهای Jinja یا صفحات Inertia/React در صورت لزوم.

### فاز ۵ — پنل ادمین
- ۵۰ کنترلر ادمین: تنظیمات، زبان‌ها (۱۷۷۰ خط)، بسته‌ها، درگاه‌ها، کاربران، وبلاگ‌ها، صفحات، قالب‌ها، کوپن‌ها، گزارش پرداخت، پاپ‌آپ، SEO، سایت‌مپ، ایمیل‌ها، نقش‌ها و دسترسی‌ها.
- پورت ماژول‌به‌ماژول با تست تطابق روی همان دیتابیس.

### فاز ۶ — میکروسایت کاربران و قالب‌ها
- `/{username}` و زیرصفحه‌های مستأجر (درباره، خدمات، نمونه‌کار، وبلاگ، تماس، وی‌کارت، رزومه، نوبت‌دهی) با موتور قالب Jinja لاراول Rust یا SPA.
- پیش‌نمایش قالب‌های سایت/CV/vCard و صفحه‌های پویا.

### فاز ۷ — جاب‌ها، کرون، اعلان‌ها، انماد
- `ExpiredUser`, `PaymentDigest`, `EnamadDigest`, `VerifyEnamad` → دستورات کنسول و تسک‌های زمان‌بندی‌شده Laravel Rust.
- وبهوک/پوش، تأیید انماد، وب‌سرویس‌های همگام‌سازی، آپدیتر.

### فاز ۸ — تطابق نهایی و سوییچ
- تست تطابق کامل مسیرها (status/content-type/بدنه/تغییرات دیتابیس) روی کپی دیتابیس.
- ریورس‌پروکسی تدریجی: مسیرهای پورت‌شده به Rust، بقیه به PHP.
- در پایان: اجرای مستقل Rust، توقف PHP، مستندسازی دیپلوی.

## ۶. نگاشت مفاهیم Laravel PHP ↔ Laravel Rust

| Laravel PHP | Laravel Rust 0.4 | یادداشت |
|---|---|---|
| `Route::get(..., [C::class,'m'])` | `route.get("/path", handlers::m)` | هر روت به یک تابع handler |
| `Route::group(['prefix'=>...])` | `route.prefix("/x").group(\|route\| { ... })` | گروه‌های تودرتو پشتیبانی می‌شوند |
| Middleware `web` (نشست + CSRF) | گروه `web` در Laravel Rust | `/api/front/*` در `web.rs` ثبت می‌شود تا نشست داشته باشد |
| Sanctum Bearer token | بررسی دستی هدر + `personal_access_tokens` | توکن `id\|plain` و ستون `token = SHA2(plain,256)` |
| `session()` / `session()->flash()` | استخراج‌کننده `Session` (`get/put/forget/flash/token`) | کوکی رمزنگاری‌شده |
| `csrf_token()` | `session.token()` | در متا تگ و JSON bootstrap |
| Eloquent (`Model::where...`) | `laravel::db::query!` + `select_as::<Row>()` یا `#[model]` | برای تطابق دقیق JSON از SQL خام و ساختارهای `Serialize` استفاده می‌شود |
| `response()->json([...])` | `Json(json!({ ... }))` | همان شکل JSON |
| `__('key')` / `resources/lang/*.json` | تابع ترجمه در `support::i18n` | locale از نشست یا زبان پیش‌فرض |
| `format_price`, `detailsUrl`, `replaceBaseUrl` | `support::helpers` | پورت خط‌به‌خط |
| Blade (`@extends`, `@include`) | ویوهای Jinja (`resources/views/*.html`) یا SPA | ویوهای عمومی → SPA؛ پنل‌ها → Jinja/Inertia |
| `asset('assets/front/...')` | مسیر `/assets/{*path}` → `File::new("../public/assets/...")` | فقط خواندن از پوشه اصلی |
| `Hash::make` / `Hash::check` (bcrypt) | `laravel::hash` | سازگار با هش‌های bcrypt موجود |
| Queue/Job/Mail | `laravel::queue`, `laravel::mail` | فاز ۷ |

## ۷. اولویت مسیرها (بر اساس گراف)

| اولویت | محدوده | تعداد تقریبی | دلیل |
|---|---|---:|---|
| P0 | `/api/front/*` + صفحات SPA عمومی | ۲۱ + ۱۶ | کل سایت عمومی روی SPA است؛ سریع‌ترین برد با کمترین ریسک |
| P1 | API موبایل `/api/v1/*` | ۱۰ | مستقل و JSON خالص |
| P2 | ثبت‌نام/چک‌اوت/کوپن + درگاه‌های ایرانی | ~۱۵ | مسیر درآمد؛ نیازمند دقت بالا و تست پرداخت |
| P3 | پنل کاربر (ماژول‌های پرکاربرد: CV، vCard، وبلاگ، تنظیمات) | ~۳۰۰ | حجم بالا، ریسک متوسط |
| P4 | میکروسایت مستأجر و قالب‌ها | ~۴۰ | وابسته به ویوهای Blade |
| P5 | پنل ادمین | ~۲۵۰ | حجم بالا، ریسک کم (فقط ادمین) |
| P6 | درگاه‌های غیرایرانی، جاب‌ها، کرون، انماد، آپدیتر | ~۱۰۰ | در انتها برای حذف کامل PHP |

## ۸. ریسک‌ها و تصمیم‌ها

- **Laravel Rust در بتا است (۰٫۴):** API ممکن است تغییر کند؛ نسخه در `Cargo.toml` پین است و کد فقط با همان نسخه بیلد می‌شود.
- **Blade به Jinja:** ۷۷۸ ویو Blade مکانیکی قابل تبدیل نیستند؛ ابتدا SPA (که ویو ندارد) و سپس ویوهای پنل به‌صورت ماژولار.
- **پرداخت‌ها:** هیچ تست پرداخت واقعی بدون درخواست کاربر انجام نمی‌شود؛ کال‌بک‌ها با هارنس محلی تست می‌شوند.
- **نشست مشترک PHP/Rust:** ممکن نیست؛ در دوره هم‌زیستی، کاربران برای ورود به بخش Rust دوباره لاگین می‌کنند (کاربران مهمان و API توکنی بدون مشکل‌اند).
- **آپلود فایل:** مسیر `public/assets/front/img/user` و … مالکیت PHP می‌ماند؛ در فاز پنل، سرویس فایل Rust روی همان پوشه (با کنترل مسیر) کار می‌کند.
- **دیتابیس:** Rust هرگز `migrate:fresh` روی `proresume` اجرا نمی‌کند؛ تست‌های نوشتنی روی کپی دیتابیس انجام می‌شوند.

## ۹. معیار پذیرش هر فاز

1. `cargo build` بدون خطا و `cargo test` سبز.
2. پاسخ هر اندپوینت پورت‌شده با خروجی ضبط‌شده PHP (پس از نرمال‌سازی میزبان/پورت) برابر باشد.
3. نوشتن‌ها فقط روی کپی دیتابیس تست شوند تا اصل دست‌نخورده بماند.
4. سرور Rust روی `127.0.0.1:8010` بالا بیاید و صفحات SPA با همان CSS/JS و داده‌های واقعی رندر شوند.
5. ثبت هر تغییر در `RUST_PORT_CHANGES.md`.

## ۱۰. وضعیت به‌روزرسانی‌شده اجرا (تا بخش ۴۵)

- **فازهای ۰ تا ۳ (اسکلت Rust، SPA عمومی `/api/front/*`، ورود/بازیابی رمز، چک‌اوت + ۶ درگاه ایرانی + بله‌پی/کارت‌به‌کارت/کریپتو + Stripe/PayPal/Iyzico، ایمیل SMTP و API موبایل `/api/v1/*`):** پیاده‌سازی و تأییدشده.
- **فازهای ۴ تا ۶ (پنل کاربر SSR، پنل ادمین SSR، میکروسایت مستأجر، ۲۰ قالب پروفایل + ۱۶ vCard + ۸ CV، و سامانه نوبت‌دهی شمسی):** پیاده‌سازی و با تست E2E مرورگر زنده تأییدشده (بخش‌های ۲۱ تا ۴۳).
- **فاز ۷ (کرون و ایناماد) + سخت‌سازی امنیتی Part 1 (بخش ۴۴):** هدرهای امنیتی سراسری، CORS محدودشده، ریت‌لیمیت مسیرهای حساس، اعتبارسنجی `magic bytes` و `attachment` برای آپلودها، حذف نشت `api_key`/PII و اعمال `abilities`/انقضای توکن در API v1، ضدشمارش ایمیل در بازیابی رمز، توکن یک‌بارمصرف تأیید ایمیل، محافظت CSRF/ادمین روی ایناماد با `site.safe_host()` و محافظت `CRON_SECRET`/ارسال غیرتکراری در کران‌جاب‌ها انجام شد (`65 passed; 0 failed`).
- **تکمیل و سخت‌سازی چک‌اوت، درگاه‌های بین‌المللی/افزونه‌ای و `front_api` — Part 2 (بخش ۴۵):** تراکنش اتمیک `db::transaction` در `checkout::store()`، مسدودسازی دورزدن trial/کوپن بین‌پکیجی/قیمت/تاریخ و تفکیک `status=0` از `locked_until` در ورود، پیاده‌سازی **Stripe** (Checkout + `stripe_webhook`)، **PayPal** (REST v2) و **Iyzico**، سخت‌سازی **BalePay** / **کارت‌به‌کارت** (claim اتمیک `FOR UPDATE` ادمین) / **NOWPayments** (HMAC-SHA512 مرتب‌شده + کنترل مبلغ)، پیاده‌سازی `inquiry`/`refund`/`reconcile_pending_transactions` متصل به `cron::check_payment` و رفع باگ‌های `front_api.rs` (تاریخ جلالی و نامحدود فارسی، `Experience`، `per_page <= 50`، `is_reserved_slug`، `recaptcha_ok`، و ریدایرکت هم‌مبدأ `change_language`) انجام و در **`cargo test --lib` (`78 passed; 0 failed; 0 warnings`)** با دست‌نخورده‌ماندن کامل کدهای PHP تأیید شد.
- **باقی‌مانده برای پارت‌های بعدی ممیزی و ارتقا:** تکمیل ۱۶ درگاه بین‌المللی باقی‌مانده و درگاه‌های پرداخت کاربر، ارسال Push ادمین، ارتقاهای بعدی بک‌اند/فرانت‌اند طبق `docs/rust-port/AUDIT_AND_UPGRADE_BACKLOG.md` و بیلد/تایید زنده نهایی روی سرور `127.0.0.1:8010`.
