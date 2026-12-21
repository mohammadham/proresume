# وضعیت هم‌ارزی پورت Rust با نسخه اصلی (app/ و resources/)

مرجع اصلی: `app/` (کنترلرها) و `resources/` (ویوها). نسخه PHP دست‌نخورده است. نسخه Rust در `rust/` روی `127.0.0.1:8010` اجرا می‌شود.

## یکسان / پیاده‌شده

| بخش | مرجع PHP | وضعیت در Rust |
| --- | --- | --- |
| API عمومی SPA | `Front\FrontApiController` (`routes/react_front.php`) | ۲۲ اندپوینت + `changelanguage`؛ خروجی ۱۱ اندپوینت داده‌ای با PHP یکسان است (bootstrap فقط csrf متفاوت) |
| سرو SPA | `Front\SpaController` | `spa.rs`؛ جای‌نگهداری‌های `__SITEBASE__`، `__SITE_TITLE__`، `/REACTBASE/` و متاتگ CSRF |
| دارایی‌ها | `public/assets` | سرو فقط‌خواندنی + تبدیل فایل‌های PHP رنگ CSS به CSS |
| چک‌اوت عضویت | `Front\CheckoutController@checkout/store` | اعتبارسنجی کامل، کوپن، trial، رایگان، آفلاین با رسید (اعتبارسنجی MIME واقعی + آپلود سالم)؛ قیمت سمت سرور (مقاوم به دستکاری `price`)؛ ساخت کاربر و همه رکوردهای پیش‌فرض. تفاوت: تراکنش SQL ندارد |
| درگاه‌های آنلاین ایرانی | `Payment\{ZarinPal,Zibal,IdPay,NextPay,PayIr,Mellat}Controller` | شش درگاه با کال‌بک امن (بدون CSRF)، قفل تراکنش `FOR UPDATE` و رد کال‌بک تکراری، verify سمت سرور با کنترل مبلغ، صدور عضویت از payload تراکنش (بدون وابستگی به سشن). تست زنده با ماک محلی. refund/void/ایمیل/فاکتور ندارد |
| کوپن / راهنمای پرداخت | `Front\CheckoutController@coupon`، `FrontendController@paymentInstruction` | پیاده و تست‌شده |
| ورود وب | `User\Auth\LoginController@login` | پیاده؛ قفل ۱۵ دقیقه‌ای، تأیید ایمیل، بن، شمارش تلاش، reCAPTCHA (بررسی وجود توکن)، `session.regenerate()` در ورود موفق |
| REST API v1 | `API\AuthController`, `API\ProviderController`, `API\AppointmentController` | همه مسیرها، توکن سازگار Sanctum، اعتبارسنجی و پیام‌های فارسی؛ رزرو داخل تراکنش با `FOR UPDATE` (ضد رزرو دوگانه)، بررسی مالکیت دسته‌بندی، `contact_number` مشتری؛ تست جریان کامل |
| `/api/user` | `routes/api.php` | پیاده |
| خبرنامه / تماس / ثبت‌نام مرحله ۱ | `FrontendController`, `FrontApiController` | پیاده (تماس بدون ارسال SMTP) |
| ویوهای React عمومی | `resources/views/front/*` | صفحه‌های اصلی: خانه، قیمت‌ها، بلاگ و جزئیات، تماس، سوالات، صفحات پویا، پروفایل‌ها، قالب‌ها، کارت ویزیت، CV، ثبت‌نام، چک‌اوت، موفقیت، ورود |

## پیاده‌نشده (باقی‌مانده)

| بخش | مرجع PHP | توضیح |
| --- | --- | --- |
| بازیابی رمز و ایمیل‌های دیگر | `ForgotPasswordController`, `ResetPasswordController`, `CronJobController`, پنل کاربر/ادمین | ایمیل‌های تمدید/انقضا/نوبت/دامنه و ریست رمز پیاده نشده‌اند (زیرساخت SMTP آماده است) |
| درگاه‌های پرداخت آنلاین و کال‌بک‌ها | `app/Http/Controllers/Payment/*`، `routes/payment_gateways.php` | ۶ درگاه ایرانی (زرین‌پال، زیبال، آیدی‌پی، نکست‌پی، پی‌آی‌آر، ملت) پیاده شد. ۱۹ درگاه دیگر (استرایپ، پی‌پال، ...) فعلاً پاسخ ۴۲۲ صریح می‌دهند. |
| ایمیل و فاکتور | `MegaMailer`, `makeInvoice` | ارسال SMTP (TLS/STARTTLS/SSL/plain + AUTH LOGIN) برای تأیید حساب، فاکتور عضویت (PDF پیوست) و پیام تماس؛ قالب‌ها از `email_templates`؛ فاکتور PDF ساده ASCII. تست با SMTP محلی. سایر ایمیل‌ها (تمدید، پنل کاربر/ادمین) و تست TLS واقعی باقی است |
| تأیید ایمیل/بازیابی رمز | `RegisterController@token`, `ForgotPasswordController`, `ResetPasswordController` | تأیید ایمیل با لینک ثبت‌نام و ارسال ایمیل تأیید پیاده شد؛ بازیابی رمز و ثبت‌نام وب با فرم هنوز نیست |
| پنل کاربر (Blade) | `routes/web.php` گروه `/user/*` | داشبورد، پروفایل، تنظیمات، نمونه‌کارها، رزرو نوبت، درگاه‌های کاربر و ... |
| پنل ادمین (Blade) | `routes/web.php` گروه `/admin/*` | مدیریت کاربران، پکیج‌ها، درگاه‌ها و ... |
| میکروسایت‌ها | `FrontendController@userDetailView` و ویوهای `user/profile*` | ۱۲ قالب پروفایل، CV، کارت ویزیت، فرم تماس، رزرو نوبت وب |
| درگاه‌های کاربر | `app/Http/Controllers/User/Payment/*` | پرداخت نوبت و تمدید عضویت |
| reCAPTCHA واقعی | `FrontendController@adminContactMessage` و ... | فعلاً فقط وجود توکن بررسی می‌شود، اعتبارسنجی با سرور گوگل انجام نمی‌شود |
| Push و کران‌جاب‌ها | `PushController`, `CronJobController` | نوتیفیکیشن و تمدید/انقضای خودکار |
| یکپارچه‌سازی پیامک/واتساپ/تاوک | `resources/views/front/layout.blade.php` و تنظیمات | اسکریپت‌ها در SPA از bootstrap خوانده می‌شوند ولی همه رفتارها بازسازی نشده |

## مقایسه و افزوده‌های جدید (بخش ۱۰ از `RUST_PORT_CHANGES.md`)

- اضافه شد: تأیید ایمیل (`/register/mode/{mode}/verify/{token}` و `/register/verify/{token}`)، اشتراک Web Push (`POST /push`)، مسیرهای ایناماد (`/enamad/status`, `/enamad/logo`, `/enamad/verify`, `/enamad/verify/manual`)، تأیید واقعی reCAPTCHA با `siteverify` گوگل در ورود و فرم تماس، و aliasهای وب (`POST /coupon`, `/subscribe`, `/payment/instructions`, `/admin/contact-msg`, `GET /check/{username}/username`).
- فهرست کامل شکاف‌های باقی‌مانده (پنل ادمین/کاربر، ۲۵ درگاه آنلاین و کاربر، میکروسایت‌ها، SMTP/فاکتور، بازیابی رمز، کران‌جاب) در `docs/rust-port/GAP_ANALYSIS.md` است.
- بازبینی بخش ۱۰ (بخش ۱۱ تغییرات): رفع خطای `updated_at` در `enamad/verify`، یکسان‌سازی قالب تاریخ `enamad_expire_date`، پشتیبانی `ENAMAD_API_URL`، و افزودن ویجت reCAPTCHA به فرم‌های ورود و تماس SPA.
- اجرای زنده PHP و Rust و مقایسه (بخش ۱۲ تغییرات): رفع ۵۰۰ کوپن معتبر (`type AS coupon_type`)، پاسخ متنی `/coupon`، قالب پیام اعتبارسنجی لاراول در ورود/`push`/`contact-message`، و ریدایرکت `302` برای `/admin/contact-msg`. تفاوت‌های باقی‌مانده: نبود چک DNS/MX ایمیل، نبود ارسال ایمیل SMTP، و مقصد ریدایرکت تأیید ایمیل online.

## ریویو کامل (بخش ۹ از `RUST_PORT_CHANGES.md`)
- رفع شد: آپلود رسید، MIME واقعی، قیمت سمت سرور، session fixation، open redirect، توکن تصادفی امن، XSS عنوان در `spa.rs`، `safe_rel`، خطای ۵۰۰ ثبت نوبت (ستون `user_id`)، `contact_number`، رزرو همزمان، مالکیت دسته، قالب `transaction_details` آفلاین، Disqus در بلاگ SPA، toast تکراری، لینک صفحه موفقیت.
- باقی‌مانده: منوی SPA (`menus`/`socials` خالی است چون ستون‌های `basic_settings.menu` و `website_*` در دیتابیس نیستند و PHP هم همین را برمی‌گرداند)، `membership.settings` زیرمجموعه `basic_extendeds`، نبود تراکنش در چک‌اوت، و بخش‌های پیاده‌نشده جدول بالا.

## نکات تفاوت عمدی

- `submit_url` و `instructions_url` در `checkout-summary` به `/api/front/membership-checkout` و `/api/front/payment-instructions` اشاره می‌کنند تا SPA پاسخ JSON بگیرد.
- خطاهای ورود وب به‌جای ریدایرکت ۳۰۲ با نشست خطا، JSON ۴۲۲ برمی‌گردانند تا فرم SPA پیام را نشان دهد.
- `coupons` و `memberships` بدون تراکنش SQL نوشته می‌شوند (مثل کنترلر PHP).
- چک‌اوت Rust قیمت را سمت سرور حساب می‌کند، رسید را با MIME واقعی می‌سنجد و `referer` را به همان دامنه محدود می‌کند (سخت‌گیری امنیتی بیشتر از PHP).
- ثبت نوبت API مالکیت `category_id` را بررسی می‌کند و داخل تراکنش رزرو را قفل می‌کند.

## تست‌های انجام‌شده (خلاصه)

- مقایسه زنده ۱۲ اندپوینت GET با PHP (اسکریپت `/tmp/proresume-port/compare.js`): همه یکسان به‌جز `csrf`.
- تست CSRF: POST بدون توکن ۴۰۳، با توکن پذیرفته شد.
- تست چک‌اوت: validation ۴۲۲، trial و offline با ساخت کامل رکوردها، سپس حذف داده تستی (`tools/rust-port/verify_cleanup.php`).
- تست ورود وب: رمز درست (کاربر تأییدنشده) ۴۲۲ «Please verify your account»، رمز غلط ۴۲۲ «Credentials Does not Match!».
- تست API v1: ثبت‌نام، پروفایل، نوبت‌ها، خروج و ۴۰۱ پس از خروج، ورود مجدد؛ سپس حذف داده تستی.
- تست SPA: `GET /` با ۲۰۰، لینک اسکریپت `http://127.0.0.1:8010/react/assets/index-*.js` و خود فایل با ۲۰۰.
- تست‌های ریویو (بخش ۹): رسید جعلی ۴۲۲ / رسید PNG واقعی ذخیره شد؛ `price=0` دستکاری‌شده ۴۲۲؛ ورود موفق ۲۰۰ با کوکی نشست رمزنگاری‌شده جدید؛ رزرو ۳ از ۳ اسلات موفق و چهارمی ۴۰۹؛ دسته نامعتبر ۴۲۲؛ `contact_number` ثبت شد؛ همه داده‌های تستی حذف شدند.
