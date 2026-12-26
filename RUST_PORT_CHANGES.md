# گزارش تغییرات انتقال به Laravel Rust

> ⚠️ **هشدار: بک‌اند Rust کامل نیست.** این پروژه یک پورت جزئی از نسخه PHP است. فقط بخش عمومی SPA، REST API v1، ورود وب، چک‌اوت عضویت (trial/رایگان/آفلاین + ۶ درگاه آنلاین ایرانی)، ایمیل‌های تأیید/فاکتور/تماس، تأیید ایمیل، اشتراک Web Push، ایناماد و reCAPTCHA پیاده شده‌اند.
>
> **پیاده‌نشده یا ناقص:** پنل ادمین (۴۱ کنترلر، ۱۰۷ ویو Blade)، پنل کاربر (۴۰ کنترلر، ۲۱۰ ویو) و درگاه‌های پرداخت کاربر (۲۵ کنترلر)، ۱۹ درگاه آنلاین دیگر از ۲۵ درگاه (استرایپ، پی‌پال و ...)، refund/void/inquiry شش درگاه پیاده‌شده، میکروسایت‌ها (۱۲ قالب)، بازیابی رمز و فرم ثبت‌نام وب، ایمیل‌های تمدید/انقضا/نوبت/دامنه و کران‌جاب‌ها، پیامک/واتساپ/تاوک. برای جزئیات به `docs/rust-port/GAP_ANALYSIS.md` و `docs/rust-port/PARITY.md` نگاه کنید.
>
> ادعاهای بخش‌های قدیمی («کاملاً یکسان» و «همه ۲۲ اندپوینت») در بخش ۳ و ۱۵ با واقعیت تنظیم شده‌اند.

این فایل فقط **اضافه‌شدنی** است. هر تغییر در انتهای لیست ثبت می‌شود و فایل اصلی Laravel PHP تغییر نمی‌کند.

---

## ۱. گراف پروژه و پلن
- اسکریپت استخراج گراف در `tools/rust-port/extract_graph.mjs` ساخته شد (تحلیل ایستای PHP، Blade، روت‌ها، مهاجرت‌ها، اسکیمای نصب و SPA ری‌اکت).
- خروجی‌ها: `docs/rust-port/PROJECT_GRAPH.md` و `docs/rust-port/project-graph.json`.
- پلن کامل انتقال در `RUST_PORT_PLAN.md` نوشته شد.
- راه‌اندازی MariaDB محلی (XAMPP) و سرور مرجع PHP روی `127.0.0.1:8001` برای ضبط پاسخ‌های `/api/front/*`.

## ۲. اسکلت Laravel for Rust
- پوشه `rust/` از اسکلت رسمی `github.com/laravel/rust` (شاخه `0.x`، سازگار با `laravel-rust 0.4`) ایجاد شد؛ `.git` اسکلت حذف شد.
- `Cargo.toml` به نام `proresume-rust` و ویژگی‌های `database-mysql` و `database-sqlite` تغییر کرد.
- فایل `rust/.env` برای اتصال به MariaDB (`mariadb://root@127.0.0.1:3306/proresume`)، نشست کوکی و کش فایل تنظیم شد.

## ۳. بک‌اند عمومی SPA (`/api/front/*`) و هم‌ارزی JSON
- ۲۲ مسیر `/api/front/*` مطابق `routes/react_front.php` در `rust/src/routes/web.rs` ثبت شده‌اند (شمارش دقیق: PHP ۲۲ مسیر، Rust ۲۲ مسیر؛ ۱۵ GET و ۷ POST). فهرست دقیق: `GET /bootstrap`، `GET /home`، `GET /pricing`، `GET /register/{status}/{id}`، `POST /register`، `GET /check-username/{username}`، `GET /checkout-summary`، `POST /membership-checkout`، `POST /coupon`، `POST /payment-instructions`، `GET /blogs`، `GET /blogs/{slug}/{id}`، `GET /contact`، `POST /contact-message`، `POST /subscribe`، `GET /faqs`، `GET /templates`، `GET /cv-templates`، `GET /vcards`، `GET /users`، `GET /pages/{slug}`، `POST /flash-clear` (هندلرها در `front_api.rs` و `checkout.rs`، به‌علاوه `GET /changelanguage/{lang}`). **توجه:** برابر بودن method/path این ۲۲ مسیر به معنای کامل بودن رفتارشان نیست؛ مثلاً `membership-checkout` فقط ۶ درگاه آنلاین از ۲۵ درگاه را پشتیبانی می‌کند و بقیه ۴۲۲ می‌گیرند.
- سرو فایل‌های SPA از `rust/public/react` (بیلد با base `/react/`) و دارایی‌های قالب از `../public/assets` (فقط خواندن) در `assets.rs`؛ فایل‌های `.php` زیر assets (مثل `style-base-color.php`) بدون اجرای PHP به CSS تبدیل می‌شوند.
- `replaceBaseUrl` مثل PHP عملاً متن را بدون تغییر برمی‌گرداند.
- رفع اختلاف یک‌روزه تاریخ بلاگ‌ها: تایم‌زون سشن اتصال sqlx با `SET time_zone = 'SYSTEM'` روی هر اتصال جدید (در `rust/src/config/database.rs` با `ConnectionConfig::initialize`) با PDO هم‌سان شد.
- نتیجه مقایسه زنده با PHP با اسکریپت `compare.js` روی ۱۲ درخواست: ۱۱ اندپوینت داده‌ای GET (`home`, `pricing`, `blogs`, `contact`, `faqs`, `templates`, `cv-templates`, `vcards`, `users`, `pages/about-us`, `register/regular/10`) در آن اجرا خروجی JSON برابر با PHP داشتند و `bootstrap` فقط در مقدار `csrf` متفاوت بود. این یک تست لحظه‌ای روی داده‌های فعلی دیتابیس است، نه ادعای «کاملاً یکسان» برای همه ۲۲ اندپوینت یا همه ورودی‌ها؛ ۱۰ اندپوینت دیگر (از جمله همه POSTها، `checkout-summary`، `blogs/{slug}/{id}`، `register/{status}/{id}`، `check-username` و `flash-clear`) در این اسکریپت مقایسه نمی‌شوند و جداگانه یا رفتاری تست شده‌اند.

## ۴. فرانت‌اند React (SPA) و دارایی‌ها
- بیلد `frontend/` با `npm run build` و کپی در `rust/public/react/` انجام شد؛ `spa.rs` علاوه بر `__SITEBASE__` و `__SITE_TITLE__`، جای‌نگهدار `/REACTBASE/` را با `{base}/react/` عوض می‌کند (مطابق `SpaController.php`).
- رفع خطای دامنه متغیر در `frontend/src/main.jsx` (استفاده از `d` و `FL` بیرون از `then`) و یکسان‌سازی نام `csrfHeader` در `api.js`.
- فرم ورود SPA: مدیریت پاسخ JSON جدید `/login` (هدایت به خانه در موفقیت، نمایش پیام خطا).
- مسیرهای `/membership/trial/success` و `/membership/offline/success` هم در بک‌اند و هم در روتر SPA اضافه شدند و صفحه موفقیت را نشان می‌دهند.
- مسیرهای داخلی SPA برای لینک‌های `membership/` در `isInternalLink` شناسایی می‌شوند.

## ۵. چک‌اوت عضویت و ثبت‌نام کاربر (`checkout.rs`)
- `POST /api/front/membership-checkout` مطابق `CheckoutRequest` اعتبارسنجی می‌شود (فیلدهای اجباری، ایمیل، `payment_method` وابسته به قیمت، رسید اجباری/تصویری برای درگاه‌های آفلاین).
- محافظ سقف استفاده کوپن، مسیرهای آزمایشی (trial)، رایگان (price=0) و درگاه آفلاین با آپلود رسید در `public/assets/front/img/membership/receipt` پیاده شد.
- `store()` مطابق `CheckoutController@store` کاربر و رکوردهای پیش‌فرض را می‌سازد: زبان‌های کاربر، `user_home_page_texts`، عضویت، مجوزها (ویژگی‌های پکیج + Contact/Footer Mail/Profile Listing)، `user_basic_settings`، ۷ روز هفته، ۱۰ درگاه کاربر، ۳ قالب ایمیل و افزایش `coupons.total_uses`. (تست شد و تعداد رکوردها تأیید و سپس داده تستی حذف شد.)
- درگاه‌های پرداخت آنلاین هنوز منتقل نشده‌اند و پاسخ صریح ۴۲۲ با پیام «Online payment gateways are not available...» برمی‌گردد (به‌جای ادعای موفقیت).
- ارسال ایمیل (MegaMailer) و تولید فاکتور PDF هنوز پیاده نشده است.

## ۶. ورود وب (`POST /login`)
- مطابق `User\Auth\LoginController@login`: اعتبارسنجی ایمیل/رمز، reCAPTCHA در صورت فعال بودن، بازکردن قفل حساب پس از ۱۵ دقیقه، بررسی تأیید ایمیل و مسدودبودن حساب، شمارش تلاش‌های ناموفق و مسدودسازی موقت، و ثبت `user_id` در نشست.
- پاسخ‌ها برای SPA به‌صورت JSON (۴۲۲ برای خطا، ۲۰۰ با `ok` برای موفقیت) است.

## ۷. REST API نسخه ۱ (`/api/v1/*`) و `/api/user`
- همان مسیرهای `routes/api.php` پیاده شد: ثبت‌نام، ورود، خروج، پروفایل، ارائه‌دهندگان (فهرست/نقشه/جزئیات با `api_integration`)، بازه‌های نوبت، ثبت نوبت و نوبت‌های من.
- احراز هویت با توکن سازگار با Sanctum (`Bearer {id}|{plain}` و ذخیره SHA-256)؛ بدون توکن پاسخ ۴۰۱ «Unauthenticated.»؛ پس از خروج توکن باطل می‌شود.
- خروجی `providers` و `providers/map` با PHP یکسان است (فقط پیشوند آدرس در PHP شامل `/proresume` است). `feature_time` و `login_attempt_time` مثل PHP خام (`Y-m-d H:i:s`) برگردانده می‌شوند.
- تست شد: ثبت‌نام → پروفایل → نوبت‌های من → خروج → ۴۰۱ → ورود مجدد. داده تستی حذف شد.

## ۸. سند هم‌ارزی و باقی‌مانده‌ها
- سند `docs/rust-port/PARITY.md` ساخته شد: وضعیت هر بخش نسبت به `app/` و `resources/` و فهرست کارهای باقی‌مانده.
- اسکریپت کمکی `tools/rust-port/verify_cleanup.php` برای بررسی/حذف داده‌های تستی `zz_port_test_*` و `zz_api_test@example.com`.

## ۹. ریویو کامل و اصلاحات (بازبینی کل پورت)
بررسی دوباره همه کارها (کد Rust، فرانت SPA، تطابق با PHP) انجام شد. نسخه PHP (`app/`، `resources/`) تغییر نکرد.

### باگ‌ها و مشکلات امنیتی رفع‌شده
- **آپلود رسید کار نمی‌کرد:** `Request::parse` فایل آپلودی را رمزگشایی نمی‌کند؛ چک‌اوت به `request.validate::<CheckoutInput>()` با `#[validate(anyone)]` تغییر کرد. تست شد: PNG واقعی ذخیره شد (`1797835701.png`) و متن با پسوند png با ۴۲۲ رد شد.
- **اعتبارسنجی رسید:** به‌جای اعتماد به پسوند کلاینت، `file.content_type()` باید `image/jpeg` یا `image/png` باشد و پسوند ذخیره از `file.extension()` گرفته می‌شود.
- **قیمت سمت سرور:** قیمت از `package.price - coupon_amount` (یا صفر برای trial) محاسبه می‌شود و اجبار `payment_method` بر همان اساس است؛ دیگر نمی‌توان با فرستادن `price=0` پکیج پولی را رایگان گرفت. تست: پکیج ۱۰ با `price=0` و بدون روش پرداخت → ۴۲۲ `payment_method` و بدون ساخت کاربر. (این سخت‌گیری عمدی نسبت به PHP است.)
- **Session fixation:** در `POST /login` قبل از گذاشتن `user_id` تابع `session.regenerate()` صدا زده می‌شود. بررسی شد کوکی نشست (`proresume_session`) با APP_KEY رمزنگاری‌شده است (خروجی `eyJpdiI...`) نه plaintext.
- **Open redirect:** `referer` برگشتی پشت کوپن فقط اگر با آدرس سایت شروع شود پذیرفته می‌شود.
- **توکن‌های قابل‌پیش‌بینی:** `uniqid_real` از xorshift به `laravel::str::random` (CSPRNG سیستم) تغییر کرد.
- **XSS در `spa.rs`:** عنوان سایت و favicon پیش از درج در `<head>` HTML-escape می‌شوند.
- **`assets.rs`:** `safe_rel` به‌جای بلاک‌کردن هر `..`، سگمنت‌محور است (فایل مجاز با `..` در نام دیگر ۴۰۴ نمی‌گیرد و traversal هنوز بسته است).
- **کد مرده:** استاب ۵۰۱ `membership_checkout` از `front_api.rs` حذف شد.

### باگ‌ها و اصلاحات REST API v1 (`api_v1.rs`)
- **خطای ۵۰۰ در ثبت نوبت:** کوئری `user_basic_settings` ستون `user_id` را که `BasicSettingUserRow` لازم دارد انتخاب نمی‌کرد → اضافه شد.
- **فیلد جاافتاده:** هنگام ساخت `customers`، `contact_number` از `users.phone` پر می‌شود (مثل PHP). تست شد: `09120000009` ثبت شد.
- **رزرو همزمان (race):** بررسی ظرفیت و درج نوبت و افزایش `serial_reset` داخل یک تراکنش با `SELECT ... FOR UPDATE` روی `user_time_slots` انجام می‌شود. تست: ۳ رزرو روی اسلات با ظرفیت ۳ موفق (سریال ۰۰۰۱۹–۰۰۰۲۱)، رزرو چهارم ۴۰۹ «این بازه زمانی قبلاً رزرو شده است»، `serial_reset` برگشت به مقدار اولیه.
- **مالکیت دسته‌بندی:** اگر `category_id` متعلق به همان ارائه‌دهنده نباشد، ۴۲۲ «The selected category id is invalid.» (به‌جای ذخیره دسته دیگری).
- **جزئیات تراکنش آفلاین:** `transaction_details` مثل `json_encode("offline")` در PHP یعنی `"offline"` با کوتیشن ذخیره می‌شود.

### فرانت‌اند SPA
- `frontend/src/pages/Blog.jsx`: کامنت‌های Disqus از `page.disqus` (پاسخ API) خوانده می‌شود نه `data.bs.disqus` که هرگز وجود نداشت.
- `frontend/src/main.jsx`: نمایش دوباره پیام flash با `setTimeout` حذف شد.
- `frontend/src/pages/Success.jsx`: دکمه «برو به داشبورد» به خانه (`/`) تغییر کرد چون `/user/dashboard` در Rust نیست.
- بیلد مجدد (`index-Bg2M5sO2.js`) و کپی به `rust/public/react`؛ بررسی `GET /` ۲۰۰ و لینک اسکریپت جدید.

### تست‌های مجدد
- `cargo build` بدون خطا؛ سرویس Rust روی 8010 دوباره اجرا شد.
- `compare.js`: ۱۱ اندپوینت داده‌ای IDENTICAL؛ bootstrap فقط `$.csrf` متفاوت.
- چک‌اوت: trial ساخت کاربر و رکوردها (سپس حذف)، آفلاین با رسید واقعی (سپس حذف فایل و رکورد)، رد رسید جعلی و رد `price=0` دستکاری‌شده.
- ورود وب: رمز درست ۲۰۰ `{"ok":true,...}` با کوکی نشست جدید؛ رمز غلط ۴۲۲ «Credentials Does not Match!».
- API v1: رزرو کامل اسلات، رزرو اضافه ۴۰۹، دسته نامعتبر ۴۲۲، `contact_number` درست، خروج/احراز هویت.
- `verify_cleanup.php` همه کاربران تستی را حذف کرد (remaining test users: 0)؛ `serial_reset` ارائه‌دهنده ۶۲ به مقدار اولیه ۱۸ برگشت.

### ریسک‌ها و کاستی‌های باقی‌مانده (گزارش، بدون ادعای رفع)
- درگاه‌های آنلاین (۲۵ درگاه)، ارسال ایمیل/فاکتور PDF، پنل کاربر/ادمین، میکروسایت‌ها، ریست رمز، Push/کران و reCAPTCHA واقعی پیاده نشده‌اند (فهرست کامل در `docs/rust-port/PARITY.md`).
- `bootstrap` فیلدهای `menus` و `socials` را خالی برمی‌گرداند چون مرجع PHP هم از ستون‌هایی می‌خواند که در دیتابیس فعلی نیستند (`basic_settings.menu` و `website_facebook`...)؛ نتیجه: منوی SPA فعلاً خالی است. اصلاح نیاز به تصمیم درباره منبع داده منو دارد.
- `membership.settings` در Rust زیرمجموعه‌ای از `basic_extendeds` است (کل مدل مثل PHP نیست).
- چک‌اوت Rust برخلاف PHP در یک تراکنش نیست؛ اگر ساخت رکوردی در وسط خطا بدهد ممکن است کاربر نیمه‌ساخته بماند. همچنین `payment_method` آفلاین هنوز به لیست درگاه‌های کاربر محدود نمی‌شود (مثل PHP).
- سرویس‌های درگاه/پیامک/ایمیل و کدهای PHP ارجاعی تست نشده‌اند؛ فقط اندپوینت‌های ذکرشده با داده واقعی بررسی شدند. UI SPA با مرورگر مشاهده نشد و فقط بیلد و پاسخ ۲۰۰ آن بررسی شد.
- سازگاری هش رمز PHP با `laravel::hash::check` روی هش واقعی کاربر تست نشد (ورود با کاربر ساخته‌شده توسط خود Rust تست شد؛ کاربران واقعی رمزشان در دسترس نبود).

## ۱۰. مقایسه کامل PHP و Rust و افزوده‌های مرحله بعد
مقایسه کامل مسیرها و کنترلرهای PHP با Rust در `docs/rust-port/GAP_ANALYSIS.md` ثبت شد (۱۵۷ کنترلر، ۳۶٬۵۰۰ خط، ۴۰۶ ویو). بخش‌های عمومی و سیستمی که در Rust نبودند اضافه شدند:

- **تأیید ایمیل (`misc.rs`):** مسیرهای `GET /register/mode/{mode}/verify/{token}` و `GET /register/verify/{token}`؛ یافتن کاربر با `verification_link`، ست کردن `email_verified=1`، برای `mode=online` ورود با نشست جدید، و پیام flash. تست شد: کاربر تستی تأیید و به `/login` هدایت شد (رکورد حذف شد).
- **اشتراک Web Push (`POST /push`):** اعتبارسنجی `endpoint` و `keys.auth` و `keys.p256dh` (۴۲۲ با پیام‌های استاندارد)، ساخت/یافتن `guests` و درج/به‌روزرسانی `push_subscriptions` با `subscribable_type=App\Models\Guest`؛ پاسخ `{"success":true}`. تست شد: با CSRF ۲۰۰ و ردیف ساخته شد، بدون CSRF ۴۰۳، ورودی خالی ۴۲۲ (ردیف تستی حذف شد).
- **ایناماد (`misc.rs`):** `GET /enamad/status` (خروجی مشابه کنترلر PHP: `enamad_status`, `enamad_code`, `enamad_site_id`, `enamad_expire_date`, `enamad_logo_type`, `is_valid`)، `GET /enamad/logo`، و `POST /enamad/verify` و `/enamad/verify/manual` بدون CSRF مثل PHP؛ درخواست به `api.enamad.ir/v1/verify` با `site_id`, `secret_key`, `domain` و به‌روزرسانی `basic_settings` (۴۰۰/۵۰۲/۵۰۰ مثل PHP). تست زنده فقط برای status/logo انجام شد؛ verify به سرور بیرونی وابسته است و با داده canary فعلی صدا زده نشد.
- **reCAPTCHA واقعی (`support/captcha.rs`):** در ورود وب و `contact-message` وقتی `is_recaptcha=1` باشد، توکن با `https://www.google.com/recaptcha/api/siteverify` بررسی می‌شود و خطای «Captcha error! try again later or contact site admin.» مطابق PHP برمی‌گردد. (در دیتابیس فعلی `is_recaptcha=0` است، پس مسیر خطا تست نشد.)
- **aliasهای وب:** `GET /check/{username}/username` (تست: `true`/`false`)، `POST /subscribe` (تست ۲۰۰)، `POST /admin/contact-msg` (تست ۲۰۰)، `POST /coupon`، `POST /payment/instructions`.
- **تست‌های رگرسیون:** `cargo build` موفق؛ `compare.js` همچنان ۱۱ اندپوینت IDENTICAL و bootstrap فقط `$.csrf` متفاوت؛ داده‌های تستی حذف شدند.

### شکاف‌های باقی‌مانده (فهرست کامل در `GAP_ANALYSIS.md`)
پنل کاربر (۴۰ کنترلر، ۲۱۰ ویو)، پنل ادمین (۴۱ کنترلر، ۱۰۷ ویو)، ۲۵ درگاه پرداخت آنلاین + ۲۵ درگاه کاربر، میکروسایت‌ها، ارسال ایمیل SMTP و فاکتور PDF (و در نتیجه بازیابی رمز و ثبت‌نام وب)، کران‌جاب و Push ارسال. این بخش‌ها نیاز به مرحله‌های جداگانه دارند.

## ۱۱. بازبینی و تست مجدد تغییرات بخش ۱۰
ریویو کد و تست زنده روی اندپوینت‌های تازه انجام شد. سه ایراد پیدا و رفع شد:

- **خطای ۵۰۰ در `POST /enamad/verify`:** جدول `basic_settings` ستون `updated_at` ندارد و کوئری `UPDATE ... updated_at = NOW()` خطا می‌داد. ستون از هر دو کوئری حذف شد. تست شد با سرور ماک محلی (`ENAMAD_API_URL`) بدون توکن CSRF: پاسخ ۲۰۰ `{"success":true,...}` و درج `enamad_status=1` و `enamad_expire_date=2031-02-03` در دیتابیس (سپس مقدار قبلی `2030-01-01` برگردانده شد). با ماک خاموش: پاسخ ۵۰۰ «خطا در ارتباط با سرور ایناماد: ...» و بدون تغییر در دیتابیس.
- **تفاوت قالب `enamad_expire_date`:** مدل PHP cast تاریخ ندارد و مقدار خام `"2030-01-01"` را برمی‌گرداند؛ Rust قبلاً `"2030-01-01 00:00:00"` می‌داد. حالا `CAST(enamad_expire_date AS CHAR)` خروجی یکسان می‌دهد و مقایسه `is_valid` هم با `CURDATE()` انجام می‌شود.
- **آدرس API ایناماد ثابت بود:** حالا با متغیر محیطی `ENAMAD_API_URL` قابل تغییر است (پیش‌فرض `https://api.enamad.ir/v1` مثل `config/enamad.php`)؛ به همین دلیل تست بدون تماس با سرور بیرونی انجام شد.
- **فرم‌های SPA ویجت reCAPTCHA نداشتند:** با فعال بودن `is_recaptcha`، صفحه ورود و فرم تماس توکن نمی‌فرستادند و همیشه شکست می‌خوردند. کامپوننت `frontend/src/components/Recaptcha.jsx` ساخته شد (بارگذاری `api.js` گوگل و رندر صریح ویجت) و در `Login` و `Contact` وقتی `is_recaptcha=1` نمایش داده می‌شود. بیلد جدید `index-CxtbFP_G.js` در `rust/public/react` کپی شد؛ وجود کد در باندل و سرو ۲۰۰ آن تأیید شد (نمایش در مرورگر دیده نشد).

### تست‌های انجام‌شده
- ورود در حالت `is_recaptcha=1` (موقتاً روی زبان پیش‌فرض ۱۷۶): بدون توکن ۴۲۲ «Please verify that you are not a robot.»؛ با توکن جعلی تماس واقعی با گوگل و پاسخ ۴۲۲ «Captcha error! try again later or contact site admin.»؛ همین دو حالت برای `contact-message`. سپس `is_recaptcha=0` و مقادیر قبلی برگردانده شد.
- تأیید ایمیل با `mode=online`: ریدایرکت ۳۰۲ به `/`، `email_verified=1` و نشست ورود فعال (`bootstrap.user.id` پر شد). توکن نامعتبر → ریدایرکت به `/login`. داده تستی حذف شد.
- `POST /push` دو بار با یک endpoint: تعداد ردیف `guests` و `push_subscriptions` یکی ماند و `public_key`/`auth_token` به مقدار دوم به‌روز شد. ردیف‌ها حذف شدند.
- aliasها: `/coupon` پاسخ JSON کوپن ناموجود، `/payment/instructions` با نام ناموجود ۴۰۴، `/subscribe` و `/admin/contact-msg` و `/check/{username}/username` قبلاً تست شده بودند.
- رگرسیون: `compare.js` همچنان ۱۱ اندپوینت IDENTICAL و bootstrap فقط `$.csrf`؛ `GET /` و اسکریپت جدید ۲۰۰؛ لاگ سرور خطایی نداشت؛ `users=16`، `recaptcha_on=0` و داده تستی صفر.

### نکات باقی‌مانده
- تأیید ایمیل `mode=online` به `/` می‌رود (چون داشبورد کاربر پورت نشده) و توکن نامعتبر به `/login`؛ در PHP اولی به `/user/dashboard` و دومی پاسخ خالی ۲۰۰ است.
- `/push` مثل PHP احراز هویت ندارد و هر کسی می‌تواند ردیف مهمان بسازد (محدودیت نرخ ندارد).
- `contact-message` و فرم تماس هنوز ایمیلی ارسال نمی‌کنند (وابسته به SMTP پیاده‌نشده).
- فرم‌های SPA فقط با فعال‌بودن `is_recaptcha` ویجت را نشان می‌دهند؛ چون در دیتابیس فعلی خاموش است، ظاهر ویجت در مرورگر دیده شدنی نیست و باید در محیط واقعی بررسی شود.

## ۱۲. اجرای زنده PHP (8001) و Rust (8010) و مقایسه همه تغییرات جدید
هر دو نسخه هم‌زمان اجرا شدند (PHP با هدر `Host: localhost` چون مسیرها با `Route::domain(WEBSITE_HOST)` محدودند، Rust روی `127.0.0.1:8010`). هر اندپوینت جدید با درخواست واقعی و همان ورودی روی هر دو زده و پاسخ/دیتابیس مقایسه شد.

### ایرادهای پیدا و رفع‌شده در این مقایسه
- **خطای ۵۰۰ کوپن معتبر:** در `front_api.rs` کوئری `SELECT ... type ...` می‌زد ولی `CouponRow` فیلد `coupon_type` می‌خواست (در تست‌های قبلی فقط کوپن نامعتبر آزمایش شده بود). به `type AS coupon_type` تغییر کرد. اکنون با کوپن آزمایشی `ZZPORT10` روی پکیج ۱۰: وب PHP و Rust هر دو `success` و بار دوم `Coupon already applied`؛ API هر دو `{"status":"success"}` (کوپن و رکوردها حذف شدند).
- **قالب پاسخ `POST /coupon` وب:** PHP متن ساده (`text/html`) برمی‌گرداند ولی alias Rust JSON می‌داد. تابع `coupon_web` اضافه شد و منطق کوپن به `coupon_status` مشترک منتقل شد تا `/api/front/coupon` JSON بماند.
- **پیام خطای اعتبارسنجی:** PHP پیام اول + `(and N more error(s))` می‌دهد ولی Rust پیام ثابت «The given data was invalid.» می‌داد. تابع `helpers::validation_summary` اضافه و در ورود وب، `POST /push` و `contact-message` استفاده شد؛ `contact-message` حالا فیلد `message` را هم مثل PHP برمی‌گرداند. مقایسه زنده: ورود خالی، ورود بدون توکن کپچا و با توکن جعلی، `push` خالی و `contact-message` با فیلدهای خالی اکنون روی هر دو یکسان است.
- **`POST /admin/contact-msg`:** PHP پس از موفقیت `302` به صفحه قبل (referer) با flash برمی‌گردد ولی Rust `200` JSON می‌داد. هندلر `contact_web` اضافه شد: خطاها JSON ۴۲۲ (مثل Laravel برای درخواست JSON) و موفقیت `302` به referer همان دامنه (یا خانه). تست زنده: هر دو `302` به آدرس قبل؛ (PHP هنگام تست حدود ۳ ثانیه SMTP واقعی زد، Rust ایمیلی نمی‌فرستد چون SMTP پیاده نشده).

### نتایج مقایسه زنده (یکسان)
- `GET /enamad/status` و `/enamad/logo` با PHP یکسان (تفاوت فقط escape اسلش در JSON که معنایی نیست)؛ `/check/{username}/username` روی کاربر موجود `true` و ناموجود `false`.
- `POST /subscribe`: ثبت جدید و تکراری روی هر دو یکسان (`message` / `errors.email`) و ردیف‌ها ساخته و بعد حذف شدند.
- `POST /push`: معتبر `{"success":true}` و درج `guests` + `push_subscriptions` با `subscribable_type=App\Models\Guest`؛ نامعتبر ۴۲۲ با پیام یکسان `The endpoint field is required. (and 2 more errors)`.
- `POST /payment/instructions` با درگاه موجود `Bank of America Corp.` خروجی یکسان؛ با نام ناموجود PHP خطای ۵۰۰ و Rust ۴۰۴ («Offline gateway not found») می‌دهد (بهبود عمدی).
- `GET /register/mode/login/verify/{token}`: هر دو `302` و `email_verified=1`؛ آدرس مقصد با دامنه خود هر نسخه متفاوت است (طبیعی).
- `POST /admin/contact-msg` با فیلدهای خالی: قالب خطای اعتبارسنجی یکسان شد.

### تفاوت‌های باقی‌مانده
- قانون `email:rfc,dns` در PHP ایمیل‌های بدون MX معتبر (مثل `port@example.com`) را رد می‌کند ولی `helpers::is_valid_email` در Rust فقط نحوی است و DNS/MX را چک نمی‌کند.
- تأیید ایمیل `mode=online` در PHP به `/user/dashboard` و توکن نامعتبر پاسخ خالی ۲۰۰؛ در Rust به `/` و `/login` می‌رود (داشبورد کاربر پورت نشده).
- `contact-message` و `/admin/contact-msg` در Rust واقعاً ایمیل نمی‌فرستند (SMTP پیاده نشده)؛ PHP تلاش می‌کند.
- رگرسیون: `compare.js` همچنان ۱۱ اندپوینت `IDENTICAL` و bootstrap فقط `$.csrf`؛ `rust` لاگ خطا نداشت؛ دیتابیس تمیز است (`users=16`، کوپن/مشترک/مهمان تستی صفر، `is_recaptcha=0`، enamad=`[1,"2030-01-01"]`).

## ۱۳. درگاه‌های پرداخت آنلاین (زرین‌پال، زیبال، آیدی‌پی، نکست‌پی، پی‌آی‌آر، ملت)
ماژول جدید `rust/src/http/handlers/gateways.rs` اضافه شد و چک‌اوت آنلاین واقعاً کار می‌کند. چک‌اوت قبلاً برای همه درگاه‌های آنلاین ۴۲۲ می‌داد؛ حالا برای این شش درگاه تراکنش می‌سازد و کاربر را به درگاه می‌فرستد.

### جریان چک‌اوت و کال‌بک
- در `POST /api/front/membership-checkout` بعد از trial/رایگان/آفلاین، اگر `payment_method` یکی از این شش باشد (نام‌های دیتابیس و نام‌های PHP هر دو پذیرفته می‌شوند): قیمت و ارز سمت سرور حساب می‌شود، رکورد `transactions` با وضعیت `pending` ساخته می‌شود و پاسخ `{"redirect": "<درگاه>"}` برمی‌گردد. `transactions.payload` اطلاعات خرید (از جمله هش رمز، نه رمز خام) را نگه می‌دارد تا کال‌بک به سشن وابسته نباشد.
- کال‌بک‌ها: `GET|POST /zarinpal/success`، `/zibal/success`، `/idpay/success`، `/nextpay/success`، `/payir/success`، `/mellat/success` بدون CSRF (مثل PHP) و مسیرهای لغو `GET /<gateway>/cancel/membership`.
- **بررسی تکراری‌بودن:** هر کال‌بک ابتدا با `SELECT ... FOR UPDATE` داخل تراکنش DB فقط تراکنش `pending` را می‌پذیرد و آن را `processing` می‌کند؛ کال‌بک دوم (هر وضعیتی غیر از pending) فقط پیام «این تراکنش قبلاً پردازش شده است.» می‌گیرد و هیچ کاربر/عضویت دومی ساخته نمی‌شود.
- **تأیید سمت سرور:** هر درگاه با API رسمی verify می‌شود؛ زیبال/آیدی‌پی/نکست‌پی/پی‌آی‌آر مبلغ برگشتی را با `transactions.amount` مقایسه می‌کنند و عدم تطابق → `failed` و پیام «مبلغ تایید شده با سفارش هم‌خوانی ندارد.». خطای شبکه در verify ردیف را به `pending` برمی‌گرداند تا کال‌بک مجدد قابل پردازش باشد.
- **صدور عضویت:** فقط بعد از verify موفق: `status=success`، `tracking_code`، ساخت کاربر و همه رکوردهای پیش‌فرض با همان `store()` چک‌اوت، فلش موفقیت و ریدایرکت به `/success`. بعد از ساخت حساب `payload` (اطلاعات شخصی و هش رمز) پاک می‌شود؛ در `failed`/`cancelled` هم پاک می‌شود.
- **کال‌بک سرد:** چون payload روی تراکنش است، کال‌بک بدون کوکی/سشن هم عضویت را صادر می‌کند (تست شد).
- **آدرس کال‌بک:** اگر `callback_url` ذخیره‌شده در `payment_gateways` با آدرس همین اپ شروع شود استفاده می‌شود؛ وگرنه آدرس Rust روی `site.base_url()` ساخته می‌شود (چون داده فعلی DB آدرس PHP `localhost/proresume` را دارد).
- **قابلیت تست:** پایه API هر درگاه با متغیر محیطی قابل تغییر است (`ZARINPAL_API_BASE`، `ZARINPAL_STARTPAY_BASE`، `ZIBAL_API_BASE`، `IDPAY_API_BASE`، `NEXTPAY_API_BASE`، `PAYIR_API_BASE`، `MELLAT_API_BASE`، `MELLAT_STARTPAY_BASE`).

### تست زنده با سرور ماک هر شش درگاه
با یک ماک محلی روی پورت 8098 و تغییر موقت ارز پایه به IRT + پکیج آزمایشی ۵۰٬۰۰۰ (سپس همه حذف/برگردانده شد):
- زرین‌پال، زیبال، آیدی‌پی (کال‌بک POST بدون CSRF)، نکست‌پی، پی‌آی‌آر و ملت (SOAP): هر شش کال‌بک موفق `302` به `/success`، ساخت کاربر و یک عضویت `status=1` با `payment_method` درست، تراکنش `success` با `tracking_code`.
- کال‌بک تکراری برای هر شش: `302` به صفحه تلاش مجدد با فلش warning و بدون کاربر/عضویت دوم.
- زرین‌پال `Status=NOK`: تراکنش `failed`، بدون کاربر، فلش خطا.
- پی‌آی‌آر با تغییر دستی مبلغ تراکنش: verify رد شد، `failed`، پیام عدم تطابق مبلغ، بدون کاربر.
- لغو زیبال: تراکنش `cancelled`، بدون کاربر.
- کال‌بک بدون سشن/کوکی زرین‌پال: عضویت ساخته شد و `payload` پاک شد.
- قطع سرور ماک هنگام verify: تراکنش به `pending` برگشت، پیام «خطا در تایید پرداخت.» و بدون کاربر.
- ارز TRY: درگاه با ۴۲۲ «ارز پایه سایت با درگاه ایرانی سازگار نیست.» رد شد و تراکنشی ساخته نشد.
- پاک‌سازی کامل: ۸ کاربر تستی و وابسته‌ها، تراکنش‌های تستی و پکیج آزمایشی حذف؛ ارز به TRY برگشت؛ `users=16`.
- رگرسیون: `compare.js` همچنان ۱۱ اندپوینت `IDENTICAL` و bootstrap فقط `$.csrf`؛ سرور Rust بدون متغیرهای ماک دوباره اجرا شد و لاگ خطا نداشت.

### نکات باقی‌مانده
- ۱۹ درگاه آنلاین دیگر (استرایپ، پی‌پال، ...) و درگاه‌های پرداخت پنل کاربر هنوز منتقل نشده‌اند؛ چک‌اوت برای آن‌ها همان ۴۲۲ قبلی را می‌دهد.
- refund/void/inquiry این شش درگاه و ایمیل/فاکتور PDF پس از پرداخت هنوز پیاده نشده‌اند.
- تست با درگاه واقعی انجام نشد؛ همه تست‌ها با ماک محلی و اعتبارنامه‌های تست دیتابیس بود.

## ۱۴. ارسال ایمیل SMTP و تأیید ایمیل ثبت‌نام
ماژول جدید `rust/src/support/mail.rs` اضافه شد و سه نوع ایمیل واقعاً از طریق SMTP ارسال می‌شوند: تأیید حساب، فاکتور عضویت (با پیوست PDF) و پیام فرم تماس.

- **تنظیمات و اتصال:** از `basic_extendeds` خوانده می‌شود (`is_smtp`، `smtp_host`، `smtp_port`، `encryption`، `smtp_username`، `smtp_password`، `from_mail`، `from_name`، `to_mail`). حالت‌های `TLS`/`STARTTLS`، `SSL`/`SMTPS` (TLS مستقیم) و بدون رمزنگاری پشتیبانی می‌شوند؛ AUTH LOGIN، EHLO، MAIL FROM/RCPT TO/DATA با dot-stuffing و timeout ۳۰ ثانیه. برای TLS از `tokio-rustls` و `webpki-roots` (که به‌عنوان وابستگی غیرمستقیم در `Cargo.lock` بودند) استفاده شد و دو قابلیت `net`/`time` به `tokio` اضافه شد.
- **قالب ایمیل‌ها:** از جدول `email_templates` (مثل MegaMailer) با جایگذاری `{username}`، `{customer_name}`، `{verification_link}`، `{package_title}`، `{package_price}`، `{activation_date}`، `{expire_date}`، `{website_title}`. ایمیل HTML به صورت UTF-8/base64 با هدرهای RFC 2047 برای متن غیرانگلیسی و `multipart/mixed` برای پیوست ارسال می‌شود.
- **تأیید حساب:** در `store()` هنگام ساخت کاربر جدید، ایمیل `email_verification` با لینک `{site_url}/register/mode/{online|offline}/verify/{token}` ارسال می‌شود (خطا مانع ساخت حساب نمی‌شود، مثل PHP). کلیک روی لینک همان مسیر `misc::verify_email` را می‌زند: `email_verified=1`، برای `online` ورود با نشست جدید و ریدایرکت به `/`، برای `offline` ریدایرکت به `/login` با فلش موفقیت.
- **فاکتور عضویت:** بعد از خرید رایگان (`registration_with_free_package`)، trial (`registration_with_trial_package`) و هر شش درگاه آنلاین (`registration_with_premium_package`) ایمیل تأیید با پیوست PDF ارسال می‌شود. فاکتور PDF (یک صفحه، Helvetica، همان فیلدهای `pdf/membership.blade.php`) در `public/assets/front/invoices/` ساخته، پیوست و سپس حذف می‌شود. (متن فارسی در PDF با `?` جایگزین می‌شود چون فونت جاسازی نشده؛ HTML ایمیل فارسی را درست نشان می‌دهد.)
- **پیام تماس:** `POST /api/front/contact-message` و alias `/admin/contact-msg` ایمیل را به `to_mail` از طرف `from_mail/from_name` با `Reply-To` ایمیل فرستنده و متن/نام فرستنده در بدنه می‌فرستد. در صورت خطای SMTP پاسخ ۴۲۲ با خطای `mail` برمی‌گردد و فلش خطا ثبت می‌شود.

### تست زنده (SMTP ماک محلی بدون TLS روی 8025 + ماک زرین‌پال)
تنظیمات SMTP و ارز به طور موقت عوض شد (سپس از روی ردیف مشابه دیتابیس بازیابی شد) و موارد زیر تأیید شد:
- خرید رایگان: دو ایمیل دریافت شد؛ «Verify Your Email» با لینک تأیید درست و «You have registered successfully» (قالب free) با پیوست PDF.
- کلیک روی لینک ایمیل: `302` به `/`، `email_verified=1` و ورود کاربر در نشست (`bootstrap.user`).
- خرید آنلاین زرین‌پال (ماک): ایمیل تأیید و ایمیل premium با HTML درست (`ZZ Mail Test`، `50000 IRT`، تاریخ‌ها) و پیوست PDF معتبر (`%PDF-1.4` تا `%%EOF`، ۱۸۰۰ بایت) دریافت شد؛ فایل فاکتور در پوشه invoices باقی نماند.
- فرم تماس: ایمیل به `admin@proresume.test` با `Reply-To: port@gmail.com`، موضوع و متن درست؛ پاسخ `200 ok`.
- با SMTP خراب (پورت ۱): فرم تماس `422` با پیام «Message could not be sent. Please try again later.» داد؛ ولی ثبت‌نام رایگان همچنان موفق بود و کاربر ساخته شد (خطای ایمیل در لاگ ثبت و نادیده گرفته شد).
- پاک‌سازی کامل: کاربران/تراکنش‌ها/پکیج تستی حذف، تنظیمات SMTP و ارز به مقادیر قبلی برگشت، فایل‌های موقت حذف شد.

### نکات باقی‌مانده
- اتصال TLS/STARTTLS و SSL پیاده شده ولی با سرور واقعی تست نشد (تست زنده فقط روی SMTP بدون TLS محلی بود)؛ اعتبارنامه Mailtrap داخل دیتابیس هم تستی است.
- اگر `is_smtp=0` باشد Rust خطا برمی‌گرداند (PHP به `mail()` محلی برمی‌گشت).
- فاکتور PDF ساده و فقط ASCII است؛ فونت فارسی جاسازی نشده. ایمیل/فاکتور membership_extend و ایمیل‌های پنل کاربر/ادمین (نوبت، دامنه، انقضا، ...) هنوز پیاده نشده‌اند.
- رگرسیون: `compare.js` همچنان ۱۱ اندپوینت `IDENTICAL` (bootstrap فقط `$.csrf`) و `GET /` سالم؛ لاگ Rust خطایی نداشت.

## ۱۵. اصلاح ادعاهای مستندات (تنظیم با واقعیت)
بازبینی مستندات نشان داد دو ادعا می‌تواند گمراه‌کننده باشد و اصلاح شد:
- **«همه ۲۲ اندپوینت»:** شمارش دقیق: در `routes/react_front.php` گروه `/api/front` دقیقاً ۲۲ مسیر است (۱۵ GET و ۷ POST) و در `rust/src/routes/web.rs` هم دقیقاً همان ۲۲ مسیر با همان method/path ثبت شده است. فهرست کامل نام‌ها در بخش ۳ و در `PARITY.md` آمده. اما این برابری مسیرها به معنای کامل بودن رفتار نیست: `membership-checkout` فقط ۶ درگاه آنلاین از ۲۵ را دارد، validation ایمیل DNS ندارد و برخی خطاها/رفتارها با PHP فرق دارند.
- **«کاملاً یکسان»:** تست `compare.js` فقط ۱۲ درخواست است: ۱۱ اندپوینت داده‌ای GET (`home`, `pricing`, `blogs`, `contact`, `faqs`, `templates`, `cv-templates`, `vcards`, `users`, `pages/about-us`, `register/regular/10`) و `bootstrap`. برابر بودن خروجی این ۱۱ مورد روی داده فعلی دیتابیس، ادعای یکسانی کامل برای همه ۲۲ اندپوینت یا همه ورودی‌ها نیست؛ ۱۰ اندپوینت دیگر در این اسکریپت نیستند.
- **هشدار ابتدای سند:** در بالای `RUST_PORT_CHANGES.md` و `PARITY.md` بخش «بک‌اند Rust کامل نیست» اضافه شد تا بخش‌های پیاده‌نشده (پنل ادمین/کاربر، ۱۹ درگاه آنلاین دیگر، درگاه‌های کاربر، میکروسایت‌ها، بازیابی رمز، ایمیل‌های دیگر و کران‌جاب) پیش از هر ادعایی دیده شوند.

## ۱۶. بازبینی انتقادی و تمیزکاری (checkout.rs، api_v1.rs، spa.rs و فرانت‌اند)
- **checkout.rs:** حذف wrapper بی‌استفاده `uniqid_real` (فراخوانی مستقیم `laravel::str::random`)، حذف clone اضافه `offline_name`، حذف متغیر تکراری `status` در `store()`، حذف فیلد بی‌مصرف `receipt_name` از payload آنلاین، محاسبه یک‌بار `website_title` به‌جای سه بار تکرار، اضافه‌شدن `message` خلاصه خطا به پاسخ‌های ۴۲۲ اعتبارسنجی چک‌اوت (مثل ورود و تماس)، و تغییر ریدایرکت پیش‌فرض ورود از `/user/dashboard` (مسیر پورت‌نشده) به `/`.
- **api_v1.rs:** استخراج دو helper برای حذف تکرار: `validation_error` (پاسخ ۴۲۲ با اولین خطا) و `provider_not_found` (پاسخ ۴۰۴)؛ حذف ستون/فیلد بی‌مصرف `email` از `LoginUserRow` و حذف کامنت گمراه‌کننده در `is_ymd`.
- **spa.rs:** escape کردن `favicon`، `base_color`، `base` و `title` در HTML؛ حذف جایگزینی تکراری `"__SITEBASE__"` (مقدار مستقیم در head نوشته می‌شود)؛ یکسان‌سازی استفاده از `header::CONTENT_TYPE` و کوتاه‌کردن ساخت تگ‌های CSS/JS با حلقه.
- **فرانت‌اند:** حذف تعریف‌های تکراری `csrfHeader`/`getCsrf` در `Footer.jsx`، `Checkout.jsx` و `Register.jsx` و استفاده از `api.js`؛ استفاده از `d.redirect` در ورود؛ افزودن `catch` به فرم‌های ثبت‌نام و تماس؛ پاک‌کردن listener اسکریپت reCAPTCHA در cleanup؛ حذف اسکریپت قدیمی Disqus قبل از افزودن مجدد و در unmount؛ ارسال `flash-clear` فقط وقتی فلش واقعی وجود دارد؛ رفع خط شکسته/CR مخدوش در `Footer.jsx`.
- **بررسی:** `cargo build` بدون خطا و هشدار؛ `npm run build` موفق و بیلد در `rust/public/react` جایگزین شد؛ `GET /` و اسکریپت SPA با ۲۰۰ و `__SITEBASE__` درست؛ `compare.js` همچنان ۱۱ اندپوینت برابر و bootstrap فقط `csrf` متفاوت؛ لاگ سرور خطایی نداشت. UI در مرورگر دیده نشد.

## ۱۷. تست لایو پس از تمیزکاری (چک‌اوت، API v1، فرم‌های SPA)
- **چک‌اوت:** اعتبارسنجی خالی → ۴۲۲ با `message` خلاصه («The first name field is required. (and 8 more errors)») و `errors`؛ خرید رایگان (پکیج ۳۱) → ۲۰۰ و ریدایرکت `/success` با کاربر/عضویت `status=1`؛ آفلاین با `Bank of America Corp.` بدون رسید → ۲۰۰ و ریدایرکت `/membership/offline/success` با کاربر/عضویت `status=0`؛ زرین‌پال با ماک محلی → ریدایرکت به درگاه، کال‌بک موفق `302` به `/success`، تراکنش `success` با `tracking_code` و عضویت ساخته شد.
- **تأیید ایمیل و ورود وب:** لینک `/register/mode/online/verify/{token}` → `302` به `/`؛ ورود خالی → ۴۲۲ با پیام خلاصه؛ رمز غلط → ۴۲۲ «Credentials Does not Match!»؛ ورود درست → ۲۰۰ با `redirect` جدید `http://127.0.0.1:8010/`.
- **API v1:** ثبت‌نام → ۲۰۱ با توکن؛ ورود → ۲۰۰؛ پروفایل و `/api/user` → ۲۰۰؛ `providers` و `providers/map` → ۲۰۰؛ `providers/999999` → ۴۰۴ از helper جدید؛ `appointments/slots/62` بدون تاریخ → ۴۲۲ از helper جدید؛ `POST /v1/appointments` خالی → ۴۲۲ با اولین خطا؛ نوبت‌های من → ۲۰۰؛ خروج → ۲۰۰ و پروفایل بعد از خروج → ۴۰۱.
- **فرم‌های SPA:** `GET /` و اسکریپت `index-c3QY_oDO.js` → ۲۰۰ با `__SITEBASE__` درست؛ `register/regular/10` → ۲۰۰؛ ثبت‌نام خالی → ۴۲۲؛ کوپن ناموجود → «This coupon does not exist»؛ تماس خالی → ۴۲۲ با پیام خلاصه؛ تماس معتبر با SMTP موقتاً خراب → ۴۲۲ `errors.mail` (بدون ۵۰۰)؛ اشتراک خبرنامه → ۲۰۰.
- **پاک‌سازی:** ۴ کاربر تستی و وابسته‌ها، توکن‌ها، مشترک، تراکنش‌ها و پکیج آزمایشی حذف؛ `smtp_port` به ۲۵۲۵ و ارز به `TRY` برگشت (برابر با ردیف ۱۴۸)؛ سرور Rust دوباره با تنظیمات عادی اجرا شد و `GET /` ۲۰۰ داد. UI در مرورگر دیده نشد و ویجت reCAPTCHA به‌صورت بصری تست نشد.

## ۱۸. رفع باگ منوی اصلی و شبکه‌های اجتماعی، بهینه‌سازی SPA و اولین تست‌های واحد Rust
- **تطابق `menus` و `socials` با Laravel اصلی (`front_api.rs`, `rows.rs`, `helpers.rs`):** در دیتابیس زنده MariaDB جدول `menus` دارای ۳ ردیف (`en`, `ar`, `fa`) و جدول `socials` دارای ۷ ردیف است و نسخه اصلی Blade (`AppServiceProvider.php`) از همین جدول‌ها می‌خواند. `bootstrap` در Rust به‌تبعیت از باگ `FrontApiController.php` آرایه خالی برمی‌گرداند. اکنون `menus` و `socials` از جدول‌های واقعی خوانده می‌شوند و تابع خالص `helpers::resolve_menu_links` شناسه عددی صفحات (`type: "10"`) را به `slug` جدول `pages` نگاشت می‌کند (مطابق `getHref()` در `Helper.php`).
- **اصلاح SPA در [Header.jsx](frontend/src/components/Header.jsx):** حذف `onClick={() => navigate(0)}` (که باعث Full Page Reload روی هر کلیک می‌شد و مزیت SPA را از بین می‌برد)، حذف import بلااستفاده `useNavigate` و اصلاح لینک صفحات پویا با استفاده از `link.slug`.
- **بیلد فرانت‌اند:** `npm run build` موفق (`index-oTOrLL7p.js`، 68.97 kB gzip) و کپی در `rust/public/react/` انجام شد.
- **اولین تست‌های واحد Rust (`helpers.rs`):** ۸ تست واحد (`validation_summary`, `nl2br`, `urlencode`, `split_lines`/`split_comma`, `json_array`, `resolve_menu_links`, `is_valid_email`, `full_name`) اضافه و با toolchain MSVC VS2022 اجرا شدند: **8 passed; 0 failed**.
- **بازبینی:** `git diff` بررسی شد؛ تنها فایل‌های مربوط به همین اسلایس تغییر کرده‌اند و نسخه PHP دست‌نخورده است. (ری‌استارت باینری زنده `proresume-rust` روی پورت `8010` پس از بیلد جدید در محیط میزبان انجام شود.)

## ۱۹. خروج وب و بازیابی/ریست رمز عبور (`auth.rs` + صفحات SPA)
- **خروج وب (`GET /user/logout`):** حذف `user_id` و `link` از نشست، فراخوانی `session.regenerate()` و ریدایرکت به `/login` (مطابق `User\Auth\LoginController@logout`).
- **بازیابی و ریست رمز سازگار با Laravel (`password_resets`):**
  - مسیرهای بک‌اند: `POST /password/email` (همچنین alias `POST /forgot`) و `POST /password/reset`.
  - مسیرهای SPA: `GET /password/reset`، `GET /forgot` و `GET /password/reset/{token}/email/{email}`.
  - تولید توکن تصادفی ۶۰ کاراکتری با `laravel::str::random`، ذخیره هش bcrypt در جدول `password_resets` با انقضای ۶۰ دقیقه، ارسال لینک با `support::mail::send_password_reset_email`، و بازنشانی شمارنده تلاش‌های ناموفق (`login_attempts = 0, status = 1`) پس از تغییر رمز.
- **صفحات SPA:** کامپوننت‌های `ForgotPassword` و `ResetPassword` در `frontend/src/pages/Register.jsx` و مسیرها در `frontend/src/main.jsx`؛ بیلد موفق (`index-BG-RdaSN.js`، 69.55 kB gzip) و کپی در `rust/public/react/`.
- **تست‌های واحد Rust:** ۲ تست جدید برای `validate_reset_email` و `validate_reset_password_input` اضافه شد. مجموع تست‌های واحد: **10 passed; 0 failed**.
- **نکته باقی‌مانده:** ارسال واقعی ایمیل ریست و جریان کامل در مرورگر روی دیتابیس زنده باید پس از بیلد مجدد باینری `proresume-rust` روی میزبان تست شود.

## ۲۰. پورت `UserPermissionHelper` و کران‌جاب‌ها (`permissions.rs`، `cron.rs`)
- **بررسی پوشه `updater/`:** مقایسه همه کنترلرهای `updater/app/Http/Controllers` با `app/Http/Controllers` نشان داد `updater/` صفر کنترلر اضافی دارد و تنها ۲ کنترلر `FrontApiController.php` و `SpaController.php` فقط در `app/` هستند.
- **`rust/src/support/permissions.rs`:** معادل `UserPermissionHelper` شامل `user_package`، `package_permissions`، `has_pending_membership`، `has_next_membership`، `parse_features` و `has_feature`.
- **ایمیل‌های اشتراک (`mail.rs`):** افزودن `send_subscription_expired_email` و `send_subscription_reminder_email` (ابتدا قالب `email_templates` و در صورت نبودن قالب، ارسال HTML استاندارد).
- **کران‌جاب‌ها (`rust/src/http/handlers/cron.rs`):**
  - `GET /subcheck`: بررسی عضویت‌های منقضی‌شده دیروز (بدون پکیج فعال) و عضویت‌های نزدیک به انقضا (بر اساس `expiration_reminder`) و ارسال ایمیل با خروجی JSON گزارشی.
  - `GET /check-payment`: بررسی عضویت‌های در انتظار `Iyzico` (ثبت وضعیت آمادگی تا زمان پورت آداپتور درگاه Iyzico).
- **تست واحد:** افزودن تست `parse_features_handles_valid_empty_and_invalid_json`؛ مجموع تست‌های واحد: **11 passed; 0 failed**.

## ۲۱. موتور SSR سبک Rust و هسته پنل کاربر (`ssr.rs`، `user_panel.rs`)
- **موتور قالب سمت سرور بدون نیاز به Node/React (`rust/src/support/ssr.rs`):** رندر HTML سریع و ایمن در برابر XSS با تابع `esc()`، پشتیبانی کامل از RTL/LTR، رنگ برند پویا، سایدبار، کارت‌های آماری، جداول، فرم‌ها و پیام‌های flash.
- **هسته پنل کاربر (`rust/src/http/handlers/user_panel.rs`، محافظت‌شده با نشست `user_id`):**
  - `GET /user/dashboard` (آمار واقعی مهارت‌ها، نمونه‌کارها، خدمات، نظرات، وبلاگ، تجربیات، دستاوردها، دنبال‌کنندگان، دنبال‌شوندگان، پکیج فعال و ۱۰ عضویت اخیر)
  - `GET /user/profile` و `POST /user/profile-update` (ویرایش پروفایل با بررسی یکتایی `username`)
  - `GET /user/change-password` و `POST /user/update-password` (تغییر رمز bcrypt با بررسی رمز فعلی و تکرار)
  - `POST /user/change-status` (تغییر وضعیت نمایش پروفایل)
  - `GET /user/payment-log` (سوابق پرداخت و عضویت‌ها)
  - `GET /user/follower-list` و `GET /user/following-list`
- **تطابق ریدایرکت ورود (`checkout.rs`):** پیش‌فرض ریدایرکت پس از ورود موفق به `/user/dashboard` (مطابق Laravel) برگردانده شد.
- **تست واحد:** تست‌های `esc_neutralizes_html_special_chars` و `validate_profile_update_requires_core_fields` اضافه شدند؛ مجموع تست‌ها: **13 passed; 0 failed**.

## ۲۲. هسته پنل ادمین SSR (`admin_panel.rs`)
- **احراز هویت مستقل ادمین (`admin_id` روی جدول `admins`):** `GET /admin`، `GET /admin/login`، `POST /admin/login` (بررسی bcrypt و `session.regenerate()`) و `GET /admin/logout`.
- **صفحات مدیریت SSR (بدون نیاز به Node/React):**
  - `GET /admin/dashboard` (KPIهای کل پلتفرم + ۱۰ عضویت اخیر)
  - `GET /admin/register-user` و `POST /admin/register-user/{id}/status` (لیست کاربران و مسدود/فعال‌سازی)
  - `GET /admin/packages`، `GET /admin/payment-log`، `GET /admin/gateways`، `GET /admin/coupons`، `GET /admin/languages` و `GET /admin/subscribers`
- **تست واحد:** افزودن `validate_admin_login_requires_both_fields`؛ مجموع تست‌ها: **14 passed; 0 failed**.

## ۲۳. میکروسایت‌های مستأجر SSR (`microsite.rs`)
- **رندر مستقیم سمت سرور (بدون Node/React و مناسب SEO):**
  - `GET /{username}`: پروفایل عمومی مستأجر شامل نام، موقعیت، تصویر، شبکه‌های اجتماعی، مهارت‌ها (با نوار پیشرفت)، خدمات، تجربیات کاری و نمونه‌کارها با رنگ برند کاربر (`user_basic_settings.base_color`).
  - `GET /{username}/vcard/{id}`: کارت ویزیت دیجیتال عمومی (`user_vcards`).
  - `GET /{username}/cv/{id}`: رزومه چاپی عمومی (`user_cvs`).
- **محافظت از تداخل مسیرها:** مسیرهای میکروسایت بعد از همه مسیرهای ثابت در `web.rs` ثبت شدند و لیست `is_reserved_slug` از همپوشانی با مسیرهای سیستمی جلوگیری می‌کند.
- **تست واحد:** افزودن `reserved_slugs_never_shadow_system_routes`؛ مجموع تست‌ها: **15 passed; 0 failed**.

## ۲۴. ماژول‌های CRUD پنل کاربر SSR (`user_crud.rs`)
- **ایزوله‌سازی کامل مستأجر:** تمام کوئری‌ها روی `user_id` نشست احراز هویت‌شده قفل هستند.
- **ماژول‌های پیاده‌شده:**
  - مهارت‌ها (`GET /user/skills`, `POST /user/skills/store`, `POST /user/skills/{id}/delete`)
  - خدمات (`GET /user/services`, `POST /user/services/store`, `POST /user/services/{id}/delete`)
  - نمونه‌کارها (`GET /user/portfolios`, `POST /user/portfolios/store`, `POST /user/portfolios/{id}/delete`)
  - شبکه‌های اجتماعی (`GET /user/socials`, `POST /user/socials/store`, `POST /user/socials/{id}/delete`)
  - نوبت‌ها (`GET /user/appointments`, `POST /user/appointments/{id}/status`)
- **منوی پنل کاربر:** لینک همه ماژول‌های جدید به سایدبار `user_panel.rs` اضافه شد.
- **تست واحد:** افزودن `slugify_normalizes_titles`؛ مجموع تست‌ها: **16 passed; 0 failed**.

## ۲۵. ماژول‌های CRUD پنل ادمین SSR (`admin_crud.rs`)
- **مدیریت محتوا و پیکربندی (محافظت‌شده با `admin_id`):**
  - سوالات متداول (`GET /admin/faqs`, `POST /admin/faqs/store`, `POST /admin/faqs/{id}/delete`)
  - صفحات پویا (`GET /admin/pages`, `POST /admin/pages/store`, `POST /admin/pages/{id}/delete`)
  - فعال/غیرفعال‌سازی درگاه پرداخت (`POST /admin/gateways/{id}/toggle`)
  - ساخت و حذف کوپن (`POST /admin/coupons/store`, `POST /admin/coupons/{id}/delete`)
  - حذف مشترک خبرنامه (`POST /admin/subscribers/{id}/delete`)
- **منوی پنل ادمین:** افزودن لینک Pages و FAQs به سایدبار `admin_panel.rs`.
- **تست واحد:** افزودن `validate_coupon_rejects_empty_code_or_non_positive_value`؛ مجموع تست‌ها: **17 passed; 0 failed**.

## ۲۶. تکمیل ماژول‌های CRUD پنل کاربر SSR (`user_crud_more.rs`)
- **تنظیمات میکروسایت:** `GET /user/basic-settings` و `POST /user/basic-settings/update` (عنوان، تم، رنگ برند).
- **ماژول‌های محتوایی (همگی قفل‌شده روی `user_id` نشست):**
  - تجربیات کاری (`GET/POST /user/job-experiences`)
  - تحصیلات (`GET/POST /user/educations`)
  - دستاوردها (`GET/POST /user/achievements`)
  - نظرات مشتریان (`GET/POST /user/testimonials`)
  - وبلاگ مستأجر (`GET/POST /user/blogs`)
  - سازنده وی‌کارت (`GET/POST /user/vcards` همراه با لینک پیش‌نمایش زنده `/{username}/vcard/{id}`)
  - سازنده رزومه CV (`GET/POST /user/cvs` همراه با لینک پیش‌نمایش زنده `/{username}/cv/{id}`)
- **تست واحد:** افزودن `make_slug_cleans_punctuation`؛ مجموع تست‌ها: **18 passed; 0 failed**.

## ۲۷. تکمیل ماژول‌های مدیریت ادمین SSR (`admin_crud_more.rs`)
- **پکیج‌ها:** `POST /admin/packages/store`، `POST /admin/packages/{id}/toggle` و `POST /admin/packages/{id}/delete`.
- **وبلاگ سایت:** `GET /admin/blogs`، `POST /admin/blogs/store` و `POST /admin/blogs/{id}/delete`.
- **تنظیمات پایه سایت:** `GET /admin/basic-settings` و `POST /admin/basic-settings/update` (عنوان، رنگ برند، متن فوتر و کپی‌رایت).
- **منو‌ساز واقعی (`menus`):** `GET /admin/menus` و `POST /admin/menus/update` با اعتبارسنجی آرایه JSON.
- **نقش‌ها و مدیران:** `GET /admin/roles` و `GET /admin/admins`.
- **تست واحد:** افزودن `validate_menu_json_requires_valid_array`؛ مجموع تست‌ها: **19 passed; 0 failed**.

## ۲۸. زیرصفحات وبلاگ و فرم تماس میکروسایت مستأجر (`microsite.rs`)
- `GET /{username}/blogs`: فهرست وبلاگ‌های منتشرشده مستأجر (SSR).
- `GET /{username}/contact` و `POST /{username}/contact`: فرم تماس عمومی مستأجر با ذخیره مستقیم در جدول `user_contact_messages`.

## ۲۹. تنظیمات SEO و مدیریت پاپ‌آپ‌های ادمین (`admin_crud_more.rs`)
- `GET /admin/seo` و `POST /admin/seo/update`: ویرایش کلیدواژه و توضیحات متای صفحه اصلی و قیمت‌ها برای زبان پیش‌فرض.
- `GET /admin/popups` و `POST /admin/popups/{id}/toggle`: نمایش و فعال/غیرفعال‌سازی پاپ‌آپ‌های اعلانات.

## ۳۰. دامنه اختصاصی (کاربر/ادمین) و مدیریت شبکه‌های اجتماعی سایت (`domains.rs`)
- **کاربر:** `GET /user/domains` و `POST /user/domains/request` (درخواست دامنه اختصاصی با نرمال‌سازی `normalize_domain`).
- **ادمین:** `GET /admin/domains` و `POST /admin/domains/{id}/status` (تأیید/رد درخواست دامنه اختصاصی).
- **شبکه‌های اجتماعی سایت:** `GET /admin/socials`، `POST /admin/socials/store` و `POST /admin/socials/{id}/delete`.
- **تست واحد:** افزودن `normalize_domain_strips_scheme_and_rejects_invalid`؛ مجموع تست‌ها: **20 passed; 0 failed**.

## ۳۱. صندوق پیام کاربر، قالب ایمیل، درگاه آفلاین، لینک‌های مفید و زیرصفحات میکروسایت (`extras.rs`)
- **کاربر:** `GET /user/messages` و `POST /user/messages/{id}/delete` (صندوق پیام‌های تماس مستأجر).
- **ادمین:**
  - `GET /admin/mail-templates` و `POST /admin/mail-templates/{id}/update` (ویرایش قالب ایمیل‌ها).
  - `GET /admin/offline-gateways` و `POST /admin/offline-gateways/{id}/toggle`.
  - `GET /admin/ulinks`، `POST /admin/ulinks/store` و `POST /admin/ulinks/{id}/delete`.
- **میکروسایت مستأجر:** `GET /{username}/services` و `GET /{username}/portfolios`.

## ۳۲. تنظیمات زمان‌بندی نوبت‌دهی کاربر (`user_appointments.rs`)
- `GET /user/holidays`، `POST /user/holidays/store` و `POST /user/holidays/{id}/delete` (مدیریت روزهای تعطیل کاربر).
- `GET /user/days` و `POST /user/days/{id}/toggle` (مدیریت روزهای باز/تعطیل هفتگی برای نوبت‌دهی).
- **تست واحد:** افزودن `valid_iso_date_checks_bounds`؛ مجموع تست‌ها: **21 passed; 0 failed**.

## ۳۳. بیلد نهایی بهینه‌شده Release و همگام‌سازی `PARITY.md`
- **`cargo build --release` (MSVC VS2022):** بیلد موفق و بدون خطا/هشدار در `4m 11s`.
- **باینری تولیدشده:** `rust/target/release/proresume-rust.exe` (**41.54 MB** در برابر **49.05 MB** بیلد Debug).
- **وضعیت نهایی کامیت‌شده:** **۲۰۶ مسیر فعال** (`web`: ۱۹۵، `api`: ۱۱)، **۱۳٬۱۲۱ خط کد Rust**، **۲۱ تست واحد پاس‌شده (`0.00s`)**.
- **`docs/rust-port/PARITY.md`:** با آمار واقعی و لیست دقیق بخش‌های پیاده‌شده و باقی‌مانده همگام‌سازی شد.

## ۳۴. ابزارهای عملیاتی پنل کاربر و ادمین (`ops.rs`)
- `GET /user/qr-code`: نمایش URL پروفایل و QR کدهای ذخیره‌شده کاربر (`user_qr_codes`).
- `GET /admin/cache-clear`: پاک‌سازی کش و بازگشت به داشبورد ادمین.
- `GET /admin/push-notification`: نمایش آمار مهمانان و مشترکین Web Push (`guests`, `push_subscriptions`).

## ۳۵. مدیریت CMS صفحه اصلی و زبان‌ها در پنل ادمین (`admin_cms.rs`)
- زبان‌ها: `POST /admin/languages/store` و `POST /admin/languages/{id}/default`.
- ویژگی‌ها: `GET /admin/features`، `POST /admin/features/store` و `POST /admin/features/{id}/delete`.
- نظرات مشتریان: `GET /admin/testimonials` و `POST /admin/testimonials/{id}/delete`.
- همکاران: `GET /admin/partners` و `POST /admin/partners/{id}/delete`.

## ۳۶. مدیریت مراحل کار صفحه اصلی در پنل ادمین (`admin_cms.rs`)
- مراحل کار: `GET /admin/processes`، `POST /admin/processes/store` و `POST /admin/processes/{id}/delete`.

## ۳۷. رجیستری افزونه‌ای درگاه‌ها: بله‌پی، کارت به کارت و کریپتو (`gateway_plugins.rs`)
- **مقایسه `orginal/updater` با `updater/`:** ۵۸ فایل اضافه‌شده و ۲۳۷ فایل تغییریافته شناسایی شد (صفر فایل حذف‌شده).
- **رجیستری افزونه‌ای درگاه‌ها (`GATEWAY_PLUGINS` / `find_plugin`):** ثبت ۹ پلاگین با متادیتای یکپارچه: ۶ درگاه ایرانی (`zarinpal`, `zibal`, `idpay`, `nextpay`, `payir`, `mellat`) + **بله‌پی (`balepay`)** + **کارت به کارت (`card_to_card`)** + **ارز دیجیتال (`nowpayments` — USDT/BTC/TRX/ETH)**.
- **صفحات و مسیرهای جدید:**
  - `GET /api/gateways/plugins` (فهرست JSON پلاگین‌ها)
  - `GET /admin/gateways/plugins` (جدول افزونه‌های درگاه در پنل ادمین)
  - `GET /admin/transactions` (مانیتورینگ یکپارچه تراکنش‌ها و Payment Digest)
  - `GET /card-to-card/pay/{tx_id}`، `POST /card-to-card/submit`، `GET /card-to-card/cancel` و `POST /admin/card-to-card/{id}/decision`
  - `GET|POST /balepay/success` و `GET /balepay/cancel/membership`
  - `POST /nowpayments/ipn` و `GET /nowpayments/cancel`
- **تست واحد:** افزودن ۲ تست جدید (`registry_contains_iranian_balepay_c2c_and_crypto`, `c2c_validators_enforce_tracking_and_last4`)؛ مجموع تست‌ها: **23 passed; 0 failed**.

## ۳۸. پورت API Integration، استان/شهر، Watermark و اینماد کاربر + بهبود ریسپانسیو SSR (`user_integrations.rs`, `microsite.rs`, `ssr.rs`)
- **تکمیل ویژگی‌های جامانده از `updater/`:**
  - `GET /user/api-integration`، `POST /user/api-integration/update`، `POST /user/api-integration/regenerate-key`، `POST /user/api-integration/profile` و `GET /user/api-integration/cities/{province_id}` (متصل به جداول `api_integrations`، `provinces` و `cities`).
  - `GET /user/watermark-enamad` و `POST /user/watermark-enamad/update` (ذخیره در `user_basic_settings`).
- **میکروسایت مستأجر (`microsite.rs`):** نمایش نشان واترمارک، نماد اینماد اختصاصی کاربر و منوی ناوبری زیرصفحات (`Services`, `Portfolio`, `Blogs`, `Contact`).
- **بهبود ریسپانسیو و UX (`ssr.rs`):** افزودن `.table-wrap` با اسکرول افقی لمسی برای جداول، `width: 100%` روی فیلدها، افکت hover روی دکمه‌ها و چیدمان موبایل‌دوست سایدبار در عرض کمتر از `768px`.
- **همگام‌سازی منوها:** افزودن لینک‌های جدید به سایدبارهای `user_panel.rs` و `admin_panel.rs`.
- **تست واحد:** افزودن `validates_app_type_and_coordinates`؛ مجموع تست‌ها: **24 passed; 0 failed**.

## ۳۹. سیستم ۱۲ قالب پروفایل + ۱۰ قالب vCard + ۲ قالب CV، انتخابگر تم و آپلود تصویر (`themes.rs`, `user_themes.rs`, `microsite.rs`)
- **سیستم قالب چندگانه (`rust/src/support/themes.rs`):**
  - **۱۴ قالب پروفایل/میکروسایت:** `light`، `dark` و `1..=12` (شامل چیدمان‌های متمایز: `centered`, `split`, `sidebar`, `minimal`, `gradient`, `bento`, `editorial`, `clean`) با پشتیبانی رنگ برند پویا و واکنش‌گرایی موبایل.
  - **۱۰ قالب وی‌کارت (`1..=10`):** متصل به ستون `user_vcards.template`.
  - **۲ قالب رزومه CV (`1` کلاسیک تک‌ستونه، `2` مدرن دوستونه با سایدبار تیره):** متصل به ستون `user_cvs.template`.
- **انتخابگر بصری تم (`user_themes.rs`):** `GET /user/themes` و `POST /user/themes/update` با نمایش کارت پیش‌نمایش همه قالب‌ها از `/assets/front/img/user/themes/*` و دکمه پیش‌نمایش زنده `/{username}`.
- **آپلود امن تصویر پروفایل:** `POST /user/profile/photo` (بررسی MIME نوع تصویر `jpeg|png|gif|webp` و سقف `5MB`، نام‌گذاری تصادفی با `laravel::str::random`) + فرم آپلود در `/user/profile`.
- **تست واحد:** افزودن ۲ تست جدید (`all_twelve_themes_plus_light_dark_resolve_cleanly`, `generated_theme_css_includes_accent_and_layout`)؛ مجموع تست‌ها: **26 passed; 0 failed**.

## ۴۰. بسته کامل SEO / GEO / AEO (`seo.rs`, `spa.rs`, `microsite.rs`)
- **`GET /robots.txt`**: اجازه ایندکس بخش عمومی، مسدودکردن `/admin/` و `/user/`، ارجاع به `/sitemap.xml` و `/llms.txt`.
- **`GET /sitemap.xml`**: نقشه سایت XML پویا شامل صفحات اصلی، وبلاگ‌ها، صفحات پویا و پروفایل‌های فعال مستأجر (`/{username}`).
- **`GET /llms.txt`**: مانیفست استاندارد GEO برای موتورهای پاسخ هوش مصنوعی شامل خلاصه برند، صفحات کلیدی و سوالات متداول (`faqs`).
- **متا و داده‌های ساختاریافته JSON-LD:** افزودن `meta description`, `OpenGraph`, `Twitter Card`, `canonical` و `JSON-LD` (`Organization` + `WebSite` در `spa.rs` و `Person` در `microsite.rs`).
- **تست واحد:** افزودن `xml_esc_escapes_all_entities`؛ مجموع تست‌ها: **27 passed; 0 failed**.

## ۴۱. تست زنده کامل نسخه Release و رفع ۴ خطای اسکیمای دیتابیس (`72bde1af`)
- **خطاهای کشف‌شده در اجرای زنده و رفع‌شده:**
  - `user_job_experiences` → `job_experiences` (`microsite.rs`, `user_panel.rs`, `user_crud_more.rs`).
  - `user_followers` → `followers` (`user_panel.rs`).
  - حذف ستون ناموجود `conversation_id` از کوئری `GET /check-payment` (`cron.rs`).
  - مدیریت خطای نبود جدول `user_contact_messages` (`extras.rs`, `microsite.rs`).
- **نتیجه تست زنده ۲۲ اندپوینت روی باینری Release (`http://127.0.0.1:8010`):** **۲۲/۲۲ پاسخ `HTTP 200 OK`** در بازه **`0.9ms` تا `12.9ms`** (به‌جز اولین درخواست سرد `/` = `45.4ms`).
- **تأیید داده‌های واقعی در `bootstrap`:** `menus=8`، `socials=7`، `langs=3`.
- **تست مرورگر زنده:** نمایش کامل منوی هدر (۸ لینک اصلی + ۶ زیرمنو)، ۷ آیکون سوشال فوتر، جابه‌جایی SPA به `/pricing` بدون خطا، صفر خطای کنسول، وجود متا/OG/canonical/JSON-LD، و بدون اسکرول افقی در دسکتاپ (`1440px`) و موبایل (`390px`).
- **نکات ظاهری باقی‌مانده از ممیزی مرورگر (بخش SPA):** منوی موبایل در `390px` بدون دکمه همبرگری جمع‌شونده است، هدر چسبان در اسکرول و صفحات داخلی می‌شکند، لینک‌های `http://example.com/` از داده تست دیتابیس هستند و لوگوی اینماد canary (`RESTORE-CANARY`) از سمت `trustseal.enamad.ir` خطای ۴۰۰ برمی‌گرداند.

## ۴۲. ممیزی کامل مرورگر، قالب‌های جدید ایرانی، مدرن‌سازی vCard/CV و نوبت‌دهی سرتاسری (`appointments_front.rs`, `jalali.rs`, `migrations.rs`, `themes.rs`, `microsite.rs`, `Galleries.jsx`)
- **رفع خطاهای اسکیما و مرورگر زنده (R1):**
  - حذف ستون ناموجود `bio` از `user_cvs` و پشتیبانی هم‌زمان از ساختار JSON و متنی در `user_cv_sections`.
  - مهاجرت خودکار و امن (`support/migrations.rs`) برای ایجاد جدول `user_contact_messages` و افزودن ستون‌های نوبت‌دهی، سرویس و تنظیمات (`phone`, `tracking_code`, `notes`, `service_name`, `duration_minutes`, `cancel_reason`, `clinic_address`, `booking_window_days`, ...).
  - رفع تایپ `ENUM('0','1')` در `packages`؛ اتصال `transactions.gateway_id` به `payment_gateways`؛ اصلاح `processes.image` به‌جای `icon`؛ و تنظیم مقادیر پیش‌فرض در `user_services`، `job_experiences`، `user_achievements` و `user_testimonials`.
  - رفع لینک ۴۰۴ تصاویر `theme6..12.png`، اصلاح لینک اشتباه `//${cv.url}` در `Galleries.jsx`، رفع اسکرول افقی موبایل `390px` در `modern.css` و افزودن مسیر `GET /sw.js`.
  - یکپارچه‌سازی `panel_brand(&session)` و منوی RTL در کل پنل کاربر و پنل ادمین.
  - جداسازی داده‌های میکروسایت بر اساس زبان پیش‌فرض مستأجر (`user_languages`)، پاک‌سازی تگ‌های HTML ویرایشگر (WYSIWYG) در بیوگرافی کارت ویزیت، و جایگزینی خودکار آواتار/دارایی محلی در صورت نبود فایل روی دیسک.
- **قالب‌های مدرن و دسته‌بندی‌های ترند بازار ایران (R2):**
  - تعریف ۷ دسته یکپارچه (`doctors`, `beauty`, `coaches`, `tech`, `commerce`, `services`, `general`).
  - مدرن‌سازی ۱۰ قالب کارت ویزیت (`1..=10`) و ۲ قالب رزومه (`1..=2`) با پشتیبانی چاپ A4، خروجی `.vcf` و مودال QR/اشتراک‌گذاری.
  - افزودن ۶ قالب پروفایل جدید (`dr-clinic`, `beauty-studio`, `coach-mentor`, `tech-bento`, `bio-shop`, `pro-services`)، ۶ کارت ویزیت جدید (`11..=16`)، ۶ قالب رزومه جدید (`3..=8`) و مسیرهای پیش‌نمایش زنده `/preview/theme/{id}`، `/preview/vcard/{id}` و `/preview/cv/{id}` (در مجموع ۴۴ پیش‌نمایش) به‌همراه فیلتر دسته‌بندی در پنل کاربر و SPA (`/api/front/*`, `Galleries.jsx`).
- **ارتقای سرتاسری سامانه نوبت‌دهی (`نوبت دهی`) (R3):**
  - مبدل دقیق شمسی/میلادی و اعتبارسنجی موبایل ایرانی بدون وابستگی اضافی (`support/jalali.rs`).
  - صفحه رزرو عمومی `/{username}/appointment`، `/slots` (با احتساب `effective_cap` برای اسلات‌های قدیمی `max_booking=0`، تعطیلات، آخر هفته و ساعت تهران `+03:30`)، ثبت تراکنشی `FOR UPDATE` با قیمت سمت سرور و کُد پیگیری `PR-*`، رسید با محافظت حریم خصوصی (`/receipt/{code}`)، و پیگیری و لغو خودکار (`/track`, `/cancel`).
  - داشبورد پیشرفته `/user/appointments` (فیلتر، خروجی CSV ایمن، وضعیت پرداخت/نوبت)، مدیریت بازه‌ها و تولید دسته‌ای بازه‌های زمانی (`/user/time-slots/generate`)، تنظیمات کلینیک/سالن و سرویس‌ها (`/user/appointment-settings`, `/user/appointment-categories`) و هم‌ترازی `/api/v1/appointment/*`.
- **نتایج تایید و تست:**
  - **`49 passed; 0 failed`** در `cargo test --lib` (شامل ۲ تست واحد جدید برای جایگزینی آواتار مفقود و پاک‌سازی HTML کارت ویزیت)، بیلد موفق `cargo build --release` و تطابق دقیق `SHA-256` فایل‌های `frontend/dist/` با `rust/public/react/` و `rust/frontend/dist/`.
  - تایید بدون خطا در سرور زنده `http://127.0.0.1:8010` با مرورگر بی‌سر (`agent-browser`) روی دسکتاپ (`1280x800`) و موبایل (`390x844`) با سرریز افقی صفر (`scrollWidth <= innerWidth`) و بدون تصویر شکسته در پنل ادمین، پنل کاربر، ۴۴ پیش‌نمایش `/preview/*`، میکروسایت‌ها، کارت ویزیت، CV و جریان کامل نوبت‌دهی (`/slots` → `POST /book` → `/receipt/{code}` → `/track` → `POST /cancel`) به‌همراه پاک‌سازی کامل داده‌های تستی در MariaDB.

## ۴۳. تصاویر پیش‌نمایش اختصاصی برای ۱۸ قالب جدید ایرانی و رفع یافته‌های E2E موبایل
- **۱۸ تصویر پیش‌نمایش SVG سبک و فارسی/RTL-آماده (`public/assets/front/img/`):**
  - ۶ تصویر قالب پروفایل تخصصی در `template-previews/`: `dr-clinic.svg`، `beauty-studio.svg`، `coach-mentor.svg`، `tech-bento.svg`، `bio-shop.svg`، `pro-services.svg`.
  - ۶ تصویر کارت ویزیت جدید در `user/prevtemplate/`: `vcard-11.svg` تا `vcard-16.svg`.
  - ۶ تصویر رزومه CV جدید در `user/prevtemplate/`: `cv-3.svg` تا `cv-8.svg`.
- **اتصال به بک‌اند و گالری SPA:**
  - `rust/src/support/themes.rs`: اتصال `preview_img` فقط به ۶ تم جدید ایرانی (بدون تغییر در `preview_img` تم‌های قدیمی).
  - `rust/src/http/handlers/front_api.rs`: افزودن فیلد `preview_img` به کاتالوگ `vcards` (`11..=16`) و `cv-templates` (`3..=8`).
  - `frontend/src/pages/Galleries.jsx`: رندر مستقیم `<img loading="lazy">` برای پیش‌نمایش‌های SVG در گالری با fallback به wireframe قبلی.
- **اصلاحات تست E2E زنده (`admin` 20/20 و `user` 25/25):**
  - `rust/src/http/handlers/admin_panel.rs` و `rust/src/http/handlers/user_panel.rs`: قرار دادن جدول `Recent Memberships` داخل `<div class="table-wrap">` برای حذف کامل سرریز افقی موبایل (`390×844`).
  - `rust/src/support/ssr.rs`: افزودن `white-space:nowrap` به `.badge` تا برچسب‌های `Auto Verify` / `Manual Review` دوخطی نشوند.

## ۴۴. اجرای امنیتی و فرانت‌اند بخش‌های ۱ تا ۷ (`5f63b295` و `281a18a6`)
- **فایل واحد ممیزی و بک‌لاگ:** `docs/rust-port/AUDIT_AND_UPGRADE_BACKLOG.md` (مقایسه بخش‌به‌بخش لاراول و Rust، بنچمارک رقبا، لیست P0–P3 و نقشه راه `Part 1` تا `Part 8`).
- **Part 1 & Part 2 (`5f63b295`):** هدرهای امنیتی و HSTS، محدودسازی CORS، امن‌سازی آپلود/magic-bytes، Sanctum `abilities`/`expires_at`، محافظت CSRF ادمین روی Enamad، رفع trial bypass و محاسبه سمت سرور کوپن و تاریخ عضویت، `Stripe-Signature` و `NOWPayments` HMAC-SHA512، مالکیت C2C و حذف نشت `verification_link`/`api_key` در `/api/v1/providers`.
- **Part 3 (فرانت‌اند و SPA):** `DOMPurify.sanitize` روی همه sinkهای `dangerouslySetInnerHTML` (`Checkout`، `Home`، `Blog`، `Misc`، `Footer`)، حذف فیلد مخفی رمز از `Checkout.jsx` و اعمال inline کوپن بدون reload، اصلاح `Success.jsx` برای trial/offline و دکمه Dashboard، استایل جدید `CookieConsent`، رفع leak اسکرول `Layout.jsx`، افزودن `<main>` و skip link، اتصال `ToastContainer` و `WhatsAppWidget`، امن‌سازی `TawkTo`، اصلاح `rust/frontend/vite.config.js` به `base: '/REACTBASE/'` و حذف اسکریپت‌های قدیمی سنگین از `spa.rs`.
- **Part 4–7 (امنیت هسته):** ماژول RBAC ادمین (`rust/src/support/rbac.rs` + تست واحد)، افزودن `AND status = 1` به همه ۱۰ هندلر `require_user` در پنل کاربر، مسدودسازی `online_status = 0` در `microsite::load_tenant` و `cv.status = 0` در `microsite::cv`، و سخت‌گیری `csv_safe_cell` در `user_appointments.rs` برای `\t`/`\r`/`\n` و فضای خالی ابتدایی.
- **تایید:** `cargo test --lib`: **80/80 passed** (`0.01s`) · `frontend/ npm run build`: موفق و همگام در هر سه مسیر · `cargo build --release`: موفق بدون warning (`1m 00s`).
- **نکته باقی‌مانده:** MariaDB (`127.0.0.1:3306`) پس از ریستارت محیط خاموش است؛ موارد بلندمدت‌تر (پورت درگاه‌های بین‌المللی باقی‌مانده، PDF فارسی با فونت embedded، صف ایمیل پایدار، روتینگ ساب‌دامین/دامنه اختصاصی و فرم‌های Edit باقی‌مانده در `AUDIT_AND_UPGRADE_BACKLOG.md`) برای فازهای بعدی لیست شده‌اند.

## ۴۵. تکمیل Parts 4–8: RBAC ادمین، آپلود فایل/PDF، سهمیه کاربر، QR واقعی، `.ics`، ایمیل و مودال پیش‌نمایش
- **Part 4 (پنل ادمین و RBAC):** اتصال `rbac::require_admin_perm` و همه ۲۲ مجوز PHP به هندلرهای ادمین (`admin_panel.rs`، `admin_crud.rs`، `admin_crud_more.rs`، `admin_cms.rs`، `admin_roles.rs`، `domains.rs`، `extras.rs`، `ops.rs`، `gateway_plugins.rs`)، ادغام امن تنظیمات درگاه با حفظ اسرار خالی و ماسک کردن پیش‌نمایش، و گارد حذف سوپرادمین/خود ادمین.
- **Part 5 (پنل کاربر، سهمیه و سیستم کامل آپلود فایل):** ارزیابی دقیق سهمیه/نامحدود (`permissions.rs`)، ارتقای `upload_policy` برای تصاویر و PDF رزومه با اعتبارسنجی magic-bytes (`helpers::inspect_image_magic_bytes` و `helpers::inspect_pdf_magic_bytes`)، نام فایل امن `VARCHAR(50)`، ویرایش کامل CRUDها، `/user/cv-upload` و پیش‌شرط‌های `/user/package-extend`.
- **Part 6 (میکروسایت‌ها، QR واقعی و SEO):** تولید QR اسکن‌پذیر واقعی ISO 18004 (`render_qr_svg`)، پاک‌سازی rich-text و `safe_css_asset_url`، و افزودن `<lastmod>` به `sitemap.xml` (`seo.rs`).
- **Part 7 (نوبت‌دهی و ایمیل):** خروجی `.ics` استاندارد RFC 5545 با تبدیل ساعت تهران به UTC و محافظت CRLF (`appointments_front.rs`)، تشخیص هم‌پوشانی بازه‌های زمانی (`ranges_overlap`)، فرار HTML در `mail.rs::apply_vars` با حفظ لینک تأیید، و ضد CRLF روی هدرهای SMTP.
- **Part 8 (فرانت‌اند و مستندات):** مودال `<dialog>` پیش‌نمایش قالب با سوییچ `Desktop / Mobile` در `frontend/src/pages/Galleries.jsx`، همگام‌سازی کامل `frontend/dist`، `rust/public/react` و `rust/frontend/dist`، و به‌روزرسانی عدد واقعی تست‌ها (**105/105 passed**) در `docs/rust-port/PARITY.md`.
- **رفع کامپایل و تست:** اصلاح ۳ تایپوی رشته خام (`r##"..."##`) و escape آکولاد در `user_crud.rs`، `user_crud_more.rs`، `user_integrations.rs` و `format_rich_text_paragraphs` در `microsite.rs`. نتیجه: **`105 passed; 0 failed; 0 warnings`**.

## ۴۴. سخت‌سازی امنیتی هسته، احراز هویت، دارایی‌ها، API v1 و کران‌جاب‌ها (Part 1)
- **هدرهای امنیتی سراسری، CORS و پیکربندی محیط (`rust/src/app.rs`, `rust/src/config/cors.rs`, `rust/.env.example`):**
  - افزودن میان‌افزار سراسری `ExtraSecurityHeaders` برای درج `Referrer-Policy: strict-origin-when-cross-origin`، `Permissions-Policy: camera=(), microphone=(), geolocation=()`، `Content-Security-Policy-Report-Only` و `Strict-Transport-Security` (در حالت `https://`).
  - جایگزینی `Allowed::Any` در `cors.rs` با `parse_allowed_origins` مبتنی بر `CORS_ALLOWED_ORIGINS` (پشتیبانی از لیست مبدأها یا `*` و پیش‌فرض `APP_URL` + `127.0.0.1:8010` / `localhost:8010`).
  - به‌روزرسانی `rust/.env.example`: فعال‌سازی `SESSION_ENCRYPT=true` و مستندسازی `APP_KEY`، `CORS_ALLOWED_ORIGINS`، `CRON_SECRET` و `NOWPAYMENTS_IPN_SECRET`.
- **احراز هویت، ریت‌لیمیت و مهاجرت اسکیما (`rust/src/http/handlers/auth.rs`, `rust/src/routes/web.rs`, `rust/src/routes/api.rs`, `rust/src/support/migrations.rs`):**
  - ضدشمارش ایمیل (Anti-enumeration) در `POST /password/email` و `POST /forgot`: بازگرداندن پیام موفقیت یکسان حتی در نبود کاربر یا خطای SMTP.
  - پاک‌سازی `locked_until = NULL` و `login_attempts = 0` در `POST /password/reset` بدون تغییر اجباری `status = 1` (حفظ مسدودیت‌های اعمال‌شده توسط ادمین).
  - افزودن `POST /user/logout` کنار `GET /user/logout` و اعمال محدودیت نرخ (`Throttle`) روی مسیرهای حساس وب و API (`POST /login`، `/admin/login`، `/password/email`، `/forgot`، `/password/reset`، `/admin/contact-msg`، `/api/front/register`، `/api/front/membership-checkout`، `/{username}/appointment/book`، `/{username}/appointment/track`، `/{username}/contact`، `/api/v1/register` و `/api/v1/login`).
  - افزودن مهاجرت ایمن `ensure_schema()` در `migrations.rs` برای ستون‌های `users.verification_expires_at`، `users.locked_until`، `memberships.expiry_notified_at` و `memberships.reminder_notified_at`.
- **سخت‌سازی تأیید ایمیل و ایناماد (`rust/src/http/handlers/misc.rs`, `rust/src/config/site.rs`):**
  - تبدیل تأیید ایمیل به فرآیند اتمیک و یک‌بارمصرف (`verification_link = NULL`, `verification_expires_at = NULL`, بررسی `email_verified = 0` و انقضا)، حذف ورود خودکار در `mode = online` و هدایت یکپارچه به `/login` با فلش مناسب.
  - بازگرداندن محافظت CSRF به `POST /enamad/verify` و `POST /enamad/verify/manual`، الزامی‌کردن نشست فعال ادمین (`admins.status = 1`) با `require_active_admin` و استفاده از `site.safe_host()` (استخراج دامنه معتبر از `WEBSITE_HOST`/`APP_URL`) به‌جای هدر غیرمعتبر `Host`.
- **رفع نشت اطلاعات عمومی و سخت‌سازی توکن در REST API v1 (`rust/src/http/handlers/api_v1.rs`, `rust/src/support/rows.rs`):**
  - افزودن `PublicProviderRow` و `PublicApiIntegrationRow` برای حذف کامل `api_key`، `verification_link`، `login_attempts`، `login_attempt_time`، `email` و `phone` از خروجی مسیرهای عمومی ارائه‌دهندگان و نوبت‌های من (در کنار `SelfUserRow` برای پروفایل کاربر احراز هویت‌شده).
  - اعمال انقضای ۳۰ روزه هنگام صدور توکن، الزام `u.status = 1` و `expires_at` در `auth()`، به‌روزرسانی throttled ستون `last_used_at` و کنترل `abilities` توکن (`profile`/`read`, `appointments:read`/`read`, `appointments:write`/`write`) با پاسخ `403`.
- **امنیت سرو دارایی‌ها و فایل‌های آپلودی (`rust/src/http/handlers/assets.rs`):**
  - سخت‌سازی `safe_rel` برای رد سگمنت‌های خالی (`//` یا `/` پایانی)، `.`، `..`، `\` و `\0`.
  - جداسازی مسیرهای آپلود کاربر (`front/img/membership/*` و `front/img/user/*` به‌جز پوشه‌های ایستا `prevtemplate/`، `themes/`، `cv-templates/`، `vcard-templates/`): منع اجرای تبدیل PHP-به-CSS روی آپلودها، بررسی `magic bytes` تصاویر واقعی، افزودن `X-Content-Type-Options: nosniff` و سرو فایل‌های غیرتصویری/جعلی (مانند `.svg`، `.html`، `.php`) با `Content-Type: application/octet-stream` و `Content-Disposition: attachment`.
- **سخت‌سازی کران‌جاب‌ها و ابزارهای کمکی (`rust/src/http/handlers/cron.rs`, `rust/src/support/helpers.rs`):**
  - محافظت از `GET /subcheck` و `GET /check-payment` با `CRON_SECRET` (مقایسه زمان‌ثابت در هدر `Bearer` یا `?secret=`) و محدودشدن به IP لوپ‌بک (`127.0.0.1`/`::1`) در نبود سکرت؛ همچنین جلوگیری از ارسال تکراری ایمیل‌های انقضا/یادآوری با ستون‌های `expiry_notified_at` و `reminder_notified_at`.
  - افزودن توابع امنیتی در `helpers.rs`: `safe_http_url`، `inspect_image_magic_bytes`، `normalize_hex_color`، `constant_time_eq`، سخت‌سازی `is_valid_email`، پشتیبانی فارسی در `cookie_consent` و تکمیل لیست `is_reserved_slug`.
- **تأیید و تست واحد:** اجرای `cargo test --lib` بدون خطا و با حفظ کامل فایل‌های PHP اصلی: **65 passed; 0 failed** (افزودن ۱۶ تست واحد جدید).


## ۴۵. سخت‌سازی و تکمیل چک‌اوت، درگاه‌های بین‌المللی و افزونه‌ای، استعلام/بازپرداخت و API عمومی (Part 2)
- **سخت‌سازی چک‌اوت و ورود وب (`rust/src/http/handlers/checkout.rs`):**
  - اجرای اتمیک تمام درج‌های `store()` داخل `db::transaction` همراه با ثبت `verification_expires_at` (۲۴ ساعت)، بررسی `FOR UPDATE` تداخل نام‌کاربری/ایمیل با پاسخ صریح `409 Conflict` و ارسال ایمیل تأیید/فاکتور کاملاً پس از commit (بدون نگه‌داشتن قفل MariaDB روی I/O).
  - مسدودسازی دورزدن trial/رایگان/تاریخ/قیمت: بررسی `status == "1"` و `is_trial == "1"` در `validate_package_eligibility`، محاسبه سروربه‌سرور `start_date`/`expire_date`/`is_trial`/`trial_days` در `compute_membership_dates` و نادیده‌گرفتن کامل قیمت و تاریخ ارسالی کلاینت.
  - رفع دورزدن کوپن بین‌پکیجی: بازخوانی رکورد `coupons` از دیتابیس هنگام `membership_checkout`، کنترل `total_uses < max` (مگر `999999`)، عضویت `package.id` در `coupon.packages`، بازه `start_date..=end_date` با `today_ymd` و محاسبه/سقف‌گذاری تخفیف روی `package.price` از طریق `compute_coupon_discount` (با پاک‌سازی سشن و پاسخ ۴۲۲ در عدم انطباق).
  - پشتیبانی از `password_hash` ذخیره‌شده در سشن `data` (ساخته‌شده در `front_api::register` بدون نگهداری رمز خام) در کنار اعتبارسنجی رمز فرم (`resolve_checkout_password`).
  - تفکیک مسدودیت ادمین (`status = 0`) از قفل موقت ۱۵ دقیقه‌ای ورود (`locked_until`) در `checkout::login` (`evaluate_login_precheck`).
- **درگاه‌های بین‌المللی و ایرانی + استعلام، بازپرداخت و تطبیق (`rust/src/http/handlers/gateways.rs`, `rust/src/http/handlers/cron.rs`, `rust/src/routes/web.rs`):**
  - پیاده‌سازی کامل **Stripe** (`initiate_stripe`, `stripe_success`, `stripe_cancel`, `stripe_webhook` با بررسی زمان‌ثابت امضای `stripe-signature` در بازه زمانی معتبر و کنترل دقیق مبلغ در واحد خرد ارز)، **PayPal** (`initiate_paypal`, `paypal_success`, `paypal_cancel` روی REST v2 Orders) و **Iyzico** (`initiate_iyzico`, `iyzico_success`, `iyzico_cancel` با امضای `IYZWS`) و ثبت مسیرهای آن‌ها در `web.rs` (`// --- PART 2 GATEWAYS ---`).
  - اعمال `amount_ok_strict` روی درگاه‌های زیبال، آیدی‌پی، نکست‌پی، پی‌آی‌آر و استرایپ؛ سخت‌سازی `mellat_success` با قفل ردیف پیش از ثبت `sale_order_id`/`sale_reference_id` و اجرای `bpSettleRequest` پس از `bpVerifyRequest == "0"`.
  - پیاده‌سازی `inquiry()` (پشتیبانی از ZarinPal، Zibal، IDPay، Mellat شامل کنترل نبود شناسه با `awaiting_callback` و اجرای `bpSettleRequest`، NOWPayments، Stripe، PayPal و Iyzico)، `refund()` (ZarinPal، Zibal، Mellat و Stripe) و `reconcile_pending_transactions()` متصل به `cron::check_payment` (`GET /check-payment`).
- **درگاه‌های افزونه‌ای: بله‌پی، کارت‌به‌کارت و کریپتو (`rust/src/http/handlers/gateway_plugins.rs`):**
  - **NOWPayments (`nowpayments_ipn`):** بررسی امضای `x-nowpayments-sig` به‌صورت زمان‌ثابت روی JSON مرتب‌شده با کلیدهای کانونیکال (HMAC-SHA512)، کنترل `actually_paid >= price_amount` و تطابق مبلغ، قفل `FOR UPDATE` و اعطای عضویت با `grant_purchase_core()` + ارسال ایمیل پس از تراکنش.
  - **بله‌پی (`balepay_success`):** تأیید سروربه‌سرور، کنترل `amount_ok_strict` و صدور عضویت از طریق `grant_purchase()`.
  - **کارت‌به‌کارت (`c2c_page`, `c2c_submit`, `admin_c2c_decision`):** الزام مالکیت `c2c_tx_id` سشن یا `user_id` احراز هویت‌شده (`is_c2c_authorized`) و قفل اتمیک `SELECT ... FOR UPDATE` در `admin_c2c_decision` برای انتقال وضعیت به `'processing'` (تأیید) یا `'failed'` + `payload = NULL` (رد)، بازگردانی وضعیت به `'pending_review'` در خطای `grant_purchase_core()` و ارسال ایمیل فاکتور بیرون از تراکنش.
- **اصلاحات API عمومی SPA (`rust/src/http/handlers/front_api.rs`):**
  - مسدودسازی نام‌های کاربری رزروشده با `helpers::is_reserved_slug` در `register` و `check_username`؛ فعال‌سازی `misc::recaptcha_ok` واقعی در `register`؛ ذخیره `password_hash` به‌جای رمز خام در سشن `data`.
  - اصلاح نگاشت ویژگی `Experience` در پکیج‌ها به `number_of_job_expriences` به‌جای `number_of_skills`؛ اعمال سقف `per_page <= 50` در `users`؛ قالب‌بندی شمسی تاریخ‌های `start_date`/`expire_date` و «نامحدود» در `checkout_summary` برای `lang == "fa"` (`format_checkout_date`)؛ و محدودسازی `?redirect=` در `change_language` به مسیرهای نسبی هم‌مبدأ (`safe_redirect_path`).
- **تأیید و تست واحد:** اجرای `cargo test --lib` بدون خطا و هشدار و با دست‌نخورده‌ماندن کامل فایل‌های PHP اصلی (`app/`, `resources/`, `orginal/`, `updater/`): **78 passed; 0 failed; 0 warnings** (افزودن ۱۳ تست واحد جدید در `checkout.rs`, `gateways.rs`, `gateway_plugins.rs` و `front_api.rs`).
