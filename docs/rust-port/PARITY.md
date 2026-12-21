# وضعیت هم‌ارزی پورت Rust با نسخه اصلی (app/ و resources/)

> ## وضعیت فعلی پورت Rust (بخش‌های ۱۸ تا ۳۸)
> **۲۴۳ مسیر فعال** (`web.rs`: ۲۳۲، `api.rs`: ۱۱) · **۱۴٬۶۹۸ خط کد Rust** · **۲۴ تست واحد پاس‌شده (`cargo test --lib` بدون هشدار)** · **۲۴ کامیت پی‌درپی روی برنچ `rust`**.
> **رجیستری افزونه‌ای درگاه‌ها (`gateway_plugins.rs`):** ۹ پلاگین ثبت‌شده شامل ۶ درگاه ایرانی (`zarinpal`, `zibal`, `idpay`, `nextpay`, `payir`, `mellat`) + **بله‌پی (`balepay`)** + **کارت به کارت (`card_to_card`)** + **ارز دیجیتال (`nowpayments` — USDT/BTC/TRX/ETH)**.
> **مقایسه `orginal/updater` با `updater/`:** ۵۸ فایل اضافه‌شده و ۲۳۷ فایل تغییریافته شناسایی شد؛ ویژگی‌های اصلی (`API Integration`, `provinces`/`cities`, `Watermark`, `Enamad`, `Transactions / Payment Digest`) همگی مستقیماً وارد هسته Rust شده‌اند (بدون نیاز به پوشه `updater/`).
> **باقی‌مانده (فاز بعدی):** تست زنده باینری Release روی MariaDB و مرورگر میزبان (خارج از سندباکس)، اعتبارنامه‌های واقعی درگاه‌ها، آپلودر تصویر/ویرایشگر پیشرفته و ۱۲ قالب چندگانه `user-front`.

مرجع اصلی: `app/` (کنترلرها) و `resources/` (ویوها). نسخه PHP دست‌نخورده است. نسخه Rust در `rust/` روی `127.0.0.1:8010` اجرا می‌شود.

## پیاده‌شده (با محدودیت‌های ذکرشده)

| بخش | مرجع PHP | وضعیت واقعی در Rust |
| --- | --- | --- |
| API عمومی SPA | `Front\FrontApiController` (`routes/react_front.php`، ۲۲ مسیر `/api/front/*`) | ۲۲ مسیر با همان method/path در Rust ثبت شده (۱۵ GET + ۷ POST): `GET bootstrap, home, pricing, register/{status}/{id}, check-username/{username}, checkout-summary, blogs, blogs/{slug}/{id}, contact, faqs, templates, cv-templates, vcards, users, pages/{slug}` و `POST register, membership-checkout, coupon, payment-instructions, contact-message, subscribe, flash-clear`. **برابری کامل رفتار نیست:** در مقایسه زنده `compare.js` فقط ۱۱ اندپوینت داده‌ای GET روی داده فعلی برابر بودند و `bootstrap` فقط در `csrf` تفاوت داشت؛ ۱۰ اندپوینت دیگر در آن اسکریپت نیستند. `membership-checkout` فقط ۶ درگاه آنلاین از ۲۵ را دارد و بقیه ۴۲۲ می‌گیرند؛ validation ایمیل DNS ندارد. |
| سرو SPA | `Front\SpaController` | `spa.rs`؛ جای‌نگهداری‌های `__SITEBASE__`، `__SITE_TITLE__`، `/REACTBASE/` و متاتگ CSRF |
| دارایی‌ها | `public/assets` | سرو فقط‌خواندنی + تبدیل فایل‌های PHP رنگ CSS به CSS |
| چک‌اوت عضویت | `Front\CheckoutController@checkout/store` | اعتبارسنجی، کوپن، trial، رایگان، آفلاین با رسید؛ قیمت سمت سرور؛ ساخت کاربر و رکوردهای پیش‌فرض؛ تراکنش SQL ندارد. فقط ۶ درگاه آنلاین؛ ۱۹ درگاه دیگر ۴۲۲. |
| درگاه‌های آنلاین ایرانی | `Payment\{ZarinPal,Zibal,IdPay,NextPay,PayIr,Mellat}Controller` | شش درگاه با کال‌بک بدون CSRF، قفل `FOR UPDATE` و رد کال‌بک تکراری، verify سمت سرور با کنترل مبلغ، صدور عضویت از payload تراکنش. refund/void/inquiry ندارد. تست با ماک محلی، نه درگاه واقعی. |
| کوپن / راهنمای پرداخت | `Front\CheckoutController@coupon`, `FrontendController@paymentInstruction` | پیاده و با PHP مقایسه زنده شده (کوپن معتبر/نامعتبر؛ پاسخ متنی وب و JSON API) |
| ورود وب | `User\Auth\LoginController@login` | پیاده؛ قفل ۱۵ دقیقه، بن، شمارش تلاش، `session.regenerate()`، reCAPTCHA واقعی با Google (`siteverify`) وقتی `is_recaptcha=1` |
| تأیید ایمیل | `User\Auth\RegisterController@token` | لینک ارسال‌شده در ایمیل تأیید کار می‌کند: `/register/mode/{mode}/verify/{token}` و `/register/verify/{token}`؛ `email_verified=1`، ورود برای `online`. توکن نامعتبر به `/login` می‌رود (PHP پاسخ خالی ۲۰۰ می‌دهد). |
| REST API v1 | `API\AuthController`, `API\ProviderController`, `API\AppointmentController` | همان مسیرهای `routes/api.php` (۱۰ مسیر `/v1/*` + `/api/user`)؛ توکن سازگار Sanctum؛ رزرو در تراکنش با `FOR UPDATE`، بررسی مالکیت دسته، `contact_number`. |
| `/api/user` | `routes/api.php` | پیاده |
| خبرنامه / تماس | `FrontendController`, `FrontApiController` | ثبت خبرنامه؛ فرم تماس از طریق SMTP به `to_mail` ایمیل می‌فرستد و خطای SMTP را ۴۲۲ برمی‌گرداند |
| اشتراک Web Push | `Front\PushController@store` | ثبت اشتراک در `guests`/`push_subscriptions`؛ ارسال نوتیفیکیشن و کران‌جاب نیست |
| ایناماد | `EnamadController` | status/logo/verify/manual؛ تست verify با ماک |
| ویوهای React عمومی | `resources/views/front/*` | صفحه‌های اصلی SPA: خانه، قیمت‌ها، بلاگ، تماس، سوالات، صفحات پویا، پروفایل‌ها، قالب‌ها، کارت ویزیت، CV، ثبت‌نام، چک‌اوت، موفقیت، ورود. UI با مرورگر مرور نشده و فقط بیلد/۲۰۰ بررسی شده. |
| ایمیل SMTP | `MegaMailer`, `makeInvoice` | تأیید حساب، فاکتور عضویت (PDF پیوست) و پیام تماس؛ TLS/STARTTLS/SSL/plain؛ تست فقط با SMTP محلی بدون TLS؛ PDF فقط ASCII و بدون فونت فارسی. |

## پیاده‌نشده (باقی‌مانده)

| بخش | مرجع PHP | توضیح |
| --- | --- | --- |
| پنل کاربر (هسته SSR + ماژول‌ها) | ۴۴ کنترلر، ۲۱۰ ویو | **هسته + ۱۳ ماژول SSR پیاده شد (بخش‌های ۲۱، ۲۴ و ۲۶):** داشبورد، پروفایل، تنظیمات سایت، رمز عبور، سوابق پرداخت، دنبال‌کنندگان/دنبال‌شوندگان، مهارت‌ها، خدمات، نمونه‌کارها، تجربیات کاری، تحصیلات، دستاوردها، نظرات، وبلاگ، وی‌کارت، رزومه CV، شبکه‌های اجتماعی و نوبت‌ها. ویرایش‌های پیشرفته، دامنه، QR و درگاه‌های کاربر باقی است. |
| پنل ادمین (هسته SSR + ماژول‌ها) | ۴۱ کنترلر، ۱۰۷ ویو | **هسته + ماژول‌های CRUD SSR پیاده شد (بخش‌های ۲۲، ۲۵ و ۲۷):** ورود/خروج، داشبورد، کاربران (+ مسدود/فعال‌سازی)، پکیج‌ها (+ ایجاد/toggle/حذف)، گزارش پرداخت، درگاه‌ها (+ toggle)، کوپن‌ها (+ ایجاد/حذف)، وبلاگ (+ ایجاد/حذف)، صفحات (+ ایجاد/حذف)، FAQs (+ ایجاد/حذف)، منو‌ساز (`menus`)، تنظیمات پایه سایت، نقش‌ها، مدیران، زبان‌ها، مشترکین (+ حذف). ویرایش نقش/SEO/پاپ‌آپ و Push ارسال باقی است. |
| ۱۹ درگاه آنلاین دیگر | `app/Http/Controllers/Payment/*` | استرایپ، پی‌پال، ... همچنان ۴۲۲؛ کال‌بک‌های نوبت کاربر هم نیست |
| refund/void/inquiry درگاه‌ها | همان کنترلرها | پیاده نشده |
| درگاه‌های پرداخت کاربر | ۲۵ کنترلر، ۵٬۴۴۴ خط | پرداخت نوبت و تمدید عضویت |
| میکروسایت‌ها | `Front\CustomerController`، ۲۱ ویو `user-front`، `vcard`، `cv` | **پیاده شد (بخش‌های ۲۳ و ۳۹):** ۱۴ قالب پروفایل (`light`, `dark`, `1..=12`)، ۱۰ قالب vCard (`1..=10`) و ۲ قالب CV (`1..=2`) با رندر SSR سریع، نشان واترمارک/اینماد، ناوبری زیرصفحات (`services`, `portfolios`, `blogs`, `contact`) و انتخابگر بصری تم در `/user/themes`. |
| بازیابی رمز، خروج و ثبت‌نام وب | `ForgotPasswordController`, `ResetPasswordController`, `LoginController@logout`, `RegisterController` | `/user/logout`، `/forgot`، `/password/email`، `/password/reset` و `/password/reset/{token}/email/{email}` همراه با صفحات SPA پیاده و با تست واحد اعتبارسنجی شدند (بخش ۱۹). فرم ثبت‌نام وب مستقل (خارج از چک‌اوت SPA) باقی است. |
| ایمیل‌های دیگر و کران‌جاب | `CronJobController`, `Admin\PushController` | `GET /subcheck` و `GET /check-payment` به همراه `permissions.rs` و ایمیل‌های انقضا/یادآوری پیاده شدند (بخش ۲۰). تأیید ریموت Iyzico و ارسال Push ادمین باقی است. |
| یکپارچه‌سازی پیامک/واتساپ/تاوک | ویوها و تنظیمات | اسکریپت‌ها در bootstrap هستند ولی رفتارها بازسازی نشده |
| منوی SPA (`menus`/`socials`) | `AppServiceProvider.php` (جداول `menus` و `socials`) | برطرف شد در `front_api.rs` (بخش ۱۸): خواندن مستقیم از جدول‌های `menus` (با نگاشت شناسه صفحات به `slug`) و `socials` مرتب‌شده با `serial_number`. نیاز به بیلد مجدد و ری‌استارت باینری زنده برای نمایش در مرورگر. |

## تفاوت‌های شناخته‌شده

- validation ایمیل در Rust فقط نحوی است؛ PHP در فرم تماس `email:rfc,dns` دارد.
- `membership.settings` در Rust زیرمجموعه‌ای از `basic_extendeds` است.
- خروجی `/enamad/logo` فقط در escape اسلش JSON فرق دارد؛ معنایی یکسان است.
- `payment/instructions` با نام ناموجود: PHP خطای ۵۰۰، Rust ۴۰۴.
- `POST /admin/contact-msg` موفق: هر دو ۳۰۲؛ Rust ایمیل می‌فرستد با SMTP تنظیمات سایت (PHP در این مسیر PHPMailer با STARTTLS/587 دارد).
- کال‌بک تأیید ایمیل `online` در PHP به `/user/dashboard` می‌رود؛ در Rust به `/` (داشبورد پورت نشده).

## تست‌های انجام‌شده (خلاصه)

- `compare.js`: ۱۱ اندپوینت داده‌ای GET برابر با PHP روی داده فعلی و `bootstrap` فقط `$.csrf` متفاوت.
- تست‌های زنده روی مسیرهای جدید: ایناماد، Web Push، تأیید ایمیل، reCAPTCHA، کوپن معتبر/نامعتبر، پیام تماس، API v1، شش درگاه با ماک، SMTP با ماک؛ همه با پاک‌سازی داده تستی.
- UI SPA در مرورگر دیده نشده؛ TLS واقعی SMTP و درگاه‌های واقعی تست نشده‌اند.
