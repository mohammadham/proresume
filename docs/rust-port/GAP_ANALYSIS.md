# مقایسه کامل پروژه PHP (مرجع) و پورت Rust

مرجع: `app/` (۱۵۷ کنترلر، حدود ۳۶٬۵۰۰ خط) و `resources/` (۴۰۶ ویو Blade).
پورت: `rust/src/` (هندلرها حدود ۴٬۰۰۰ خط) روی `127.0.0.1:8010`.
نسخه PHP (`app/` و `resources/`) تغییر نکرده است.

## ۱. آنچه در Rust وجود دارد (کامل یا معادل)

| بخش | مرجع PHP | وضعیت Rust |
| --- | --- | --- |
| API عمومی SPA | `Front\FrontApiController` (۲۲ اندپوینت) | کامل؛ ۱۱ اندپوینت داده‌ای با PHP یکسان |
| سرو SPA و دارایی‌ها | `Front\SpaController`, `public/assets` | کامل (`spa.rs`, `assets.rs`) |
| چک‌اوت عضویت | `Front\CheckoutController` | trial / رایگان / آفلاین با رسید؛ شش درگاه آنلاین ایرانی (زرین‌پال، زیبال، آیدی‌پی، نکست‌پی، پی‌آی‌آر، ملت) |
| ورود وب | `User\Auth\LoginController` | کامل + reCAPTCHA واقعی |
| تأیید ایمیل | `User\Auth\RegisterController@token` | اضافه شد (`/register/mode/{mode}/verify/{token}` و `/register/verify/{token}`) |
| REST API v1 | `API\AuthController`, `ProviderController`, `AppointmentController` | کامل |
| اشتراک Web Push | `Front\PushController@store` | اضافه شد (`POST /push`) |
| نماد اعتماد ایناماد | `EnamadController` | اضافه شد (`/enamad/status`, `/enamad/logo`, `/enamad/verify`, `/enamad/verify/manual`) |
| reCAPTCHA | قانون `captcha` در ورود/تماس/ثبت‌نام | اضافه شد (تماس واقعی با `siteverify` گوگل) |
| aliasهای وب SPA | `POST /coupon`, `/subscribe`, `/payment/instructions`, `/admin/contact-msg`, `GET /check/{username}/username` | اضافه شد |
| ورود/خروج وب و نشست | `User\Auth\LoginController` | ورود بله؛ خروج `/user/logout` نیست (پنل کاربر نیست) |

## ۲. شکاف‌های باقی‌مانده (به ترتیب اندازه)

| بخش | مرجع PHP | حجم مرجع | چه چیزی کم است |
| --- | --- | --- | --- |
| پنل کاربر (Blade) | `app/Http/Controllers/User/*.php` + `resources/views/user/` | ۴۰ فایل، ۹٬۳۲۴ خط + ۲۱۰ ویو | داشبورد، پروفایل، تنظیمات پایه، زبان‌ها، نمونه‌کارها، خدمات، مهارت‌ها، تحصیلات، تجربه کاری، بلاگ، رزرو نوبت، API Integration، قالب‌ها، QR، vCard، CV، دامنه/ساب‌دامین، دنبال‌کننده‌ها، لاگ پرداخت و ... |
| پنل ادمین (Blade) | `app/Http/Controllers/Admin/*.php` + `resources/views/admin/` | ۴۱ فایل، ۸٬۲۳۰ خط + ۱۰۷ ویو | داشبورد، تنظیمات سایت، منو‌ساز، صفحه اصلی، صفحات، بلاگ، پکیج‌ها، درگاه‌ها، کاربران، نقش‌ها/دسترسی‌ها، زبان‌ها، اعلان‌ها، کوپن، مالیات/لاگ پرداخت، دامنه‌ها، Push و ... |
| درگاه‌های پرداخت آنلاین | `app/Http/Controllers/Payment/*.php` + `routes/payment_gateways.php` | ۲۶ فایل، ۶٬۵۰۰ خط | ۶ درگاه ایرانی (زرین‌پال، زیبال، آیدی‌پی، نکست‌پی، پی‌آی‌آر، ملت) با کال‌بک امن پیاده شد (بخش ۱۳). ۱۹ درگاه دیگر و refund/void و کال‌بک‌های نوبت کاربر باقی است |
| درگاه‌های پرداخت کاربر | `app/Http/Controllers/User/Payment/*.php` | ۲۵ فایل، ۵٬۴۴۴ خط | پرداخت نوبت و تمدید عضویت در پنل کاربر |
| میکروسایت کاربران | `Front\CustomerController`, `resources/views/user-front/` | ۱ فایل ۸۶۹ خط + ۲۱ ویو | ۱۲ قالب پروفایل، CV، کارت ویزیت، فرم تماس، رزرو نوبت وب، مسیرهای `/{username}/*` |
| ایمیل و فاکتور | `MegaMailer`, `makeInvoice`, `resources/views/emails`, `pdf` | ۴ ویو + کلاس‌ها | SMTP (TLS/STARTTLS/SSL/plain)، تأیید حساب، فاکتور عضویت PDF و پیام تماس پیاده شد (بخش ۱۴). باقی: ایمیل‌های تمدید/انقضا/نوبت/دامنه، فونت فارسی در PDF، ارسال انبوه |
| ثبت‌نام وب و بازیابی رمز | `User\Auth\RegisterController`, `ForgotPasswordController`, `ResetPasswordController`, `User\ForgotController` | ۸ فایل، ۶۰۰ خط | لینک ایمیل تأیید حساب پیاده شد؛ فرم ثبت‌نام وب، `/forgot` و `/password/reset` (با توکن `password_resets`) باقی است |
| ویوهای عمومی Blade | `resources/views/front/` | ۲۸ ویو | صفحه‌های SPA معادل دارند؛ فقط چند فرم (فراموشی رمز) صفحه SPA ندارد |
| کران‌جاب و Push ارسال | `CronJobController`, `Admin\PushController` | ۲۷۵ + ۶۶ خط | `GET /subcheck`، `GET /check-payment`، ارسال نوتیفیکیشن Web Push (اشتراک‌گیری اضافه شد) |
| به‌روزرسانی/ابزار | `UpdateController`, `Admin\CacheController`, `Summernote` upload | کوچک | مسیرهای آپدیت، پاک‌سازی کش، آپلود ویرایشگر |

## ۳. دلیل تقسیم‌بندی

پنل‌های ادمین و کاربر در PHP با Blade ساخته شده‌اند و در نسخه React هم عمداً روی Blade مانده‌اند
(`routes/react_front.php`: «admin & user panels stay on Blade»).
پورت آن‌ها در Rust به معنی بازنویسی ۳۴۵ صفحه و ۱۲ کنترلر بزرگ است و در یک مرحله ممکن نیست.
درگاه‌های آنلاین هم به ایمیل/فاکتور و تراکنش عضویت وابسته‌اند.

## ۴. قدم‌های بعدی پیشنهادی

1. لایه ایمیل SMTP (با تنظیمات `basic_extendeds`) + قالب‌های ایمیل → بعد بازیابی رمز و ثبت‌نام وب.
2. سه درگاه اول پرکاربرد (زرین‌پال، زیبال، آیدی‌پی) روی چک‌اوت فعلی + کال‌بک‌ها.
3. REST API پنل کاربر (پروفایل/نمونه‌کار/نوبت‌ها) و صفحه‌های SPA داشبورد.
4. میکروسایت کاربران با قالب‌های `user-front`.
5. پنل ادمین و بقیه درگاه‌ها.
