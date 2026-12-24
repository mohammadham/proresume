# وضعیت هم‌ارزی پورت Rust با نسخه اصلی (app/ و resources/)

> ## وضعیت فعلی پورت Rust (بخش‌های ۱۸ تا ۴۳)
> **۴۹ تست واحد پاس‌شده (`cargo test --lib` بدون خطا)** · **بیلد Release تاییدشده روی MariaDB (`127.0.0.1:8010`)** · **مهاجرت خودکار اسکیما (`support/migrations.rs`)**.
> **قالب‌ها و پیش‌نمایش‌ها (۷ دسته یکپارچه):** **۲۰ قالب پروفایل** (`light`, `dark`, `1..=12`, و ۶ قالب تخصصی ایران)، **۱۶ کارت ویزیت** (`1..=16`) و **۸ قالب رزومه CV** (`1..=8`) + **۴۴ مسیر پیش‌نمایش زنده `/preview/*`** + **۱۸ تصویر پیش‌نمایش SVG اختصاصی** برای قالب‌های جدید ایرانی در `public/assets/front/img/` با پشتیبانی چاپ A4، خروجی `.vcf` و QR/اشتراک‌گذاری.
> **نوبت‌دهی سرتاسری (`نوبت دهی`):** تقویم شمسی (`jalali.rs`)، رزرو تراکنشی `FOR UPDATE`، رسید با محافظت حریم خصوصی (`/receipt/{code}`)، پیگیری/لغو عمومی (`/track`, `/cancel`) و داشبورد، تنظیمات و تولید دسته‌ای بازه‌ها در پنل کاربر.
> **تست E2E مرورگر زنده:** پنل ادمین (**20/20** مسیر دسکتاپ)، پنل کاربر (**25/25** مسیر دسکتاپ + `/Romario/appointment`)، رفع سرریز افقی موبایل (`390×844`) روی `Recent Memberships` هر دو داشبورد با `.table-wrap` و رفع شکست دوخطی `.badge`.
> **رجیستری افزونه‌ای درگاه‌ها (`gateway_plugins.rs`):** ۹ پلاگین ثبت‌شده شامل ۶ درگاه ایرانی (`zarinpal`, `zibal`, `idpay`, `nextpay`, `payir`, `mellat`) + **بله‌پی (`balepay`)** + **کارت به کارت (`card_to_card`)** + **ارز دیجیتال (`nowpayments` — USDT/BTC/TRX/ETH)**.
> **باقی‌مانده (فاز بعدی):** اعتبارنامه‌های واقعی درگاه‌ها و SMTP خارجی، ۱۹ درگاه بین‌المللی دیگر و ارسال Push ادمین.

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
| ویوهای React عمومی | `resources/views/front/*` | صفحه‌های اصلی SPA: خانه، قیمت‌ها، بلاگ، تماس، سوالات، صفحات پویا، پروفایل‌ها، قالب‌ها، کارت ویزیت، CV، ثبت‌نام، چک‌اوت، موفقیت، ورود؛ به‌روزرسانی `Galleries.jsx` با فیلتر ۷ دسته یکپارچه و اصلاح لینک `CV`، رفع اسکرول افقی موبایل `390px` در `modern.css`، افزودن `/sw.js` و تایید کامل در مرورگر زنده (`agent-browser`) روی دسکتاپ و موبایل `390px`. |
| میکروسایت‌ها | `Front\CustomerController`، ۲۱ ویو `user-front`، `vcard`، `cv` | **پیاده و تایید شد (بخش‌های ۲۳، ۳۹ و ۴۲):** ۲۰ قالب پروفایل (`light`, `dark`, `1..=12` و ۶ قالب تخصصی ایران)، ۱۶ قالب vCard (`1..=16`) و ۸ قالب CV (`1..=8`) در ۷ دسته + ۴۴ مسیر پیش‌نمایش زنده `/preview/*`؛ پشتیبانی چاپ A4، خروجی `.vcf` و مودال QR/اشتراک‌گذاری؛ جداسازی داده بر اساس زبان پیش‌فرض مستأجر (`user_languages`)، پاک‌سازی HTML ویرایشگر در کارت ویزیت، جایگزینی خودکار آواتار/دارایی مفقود، و تایید زنده مرورگر در دسکتاپ و موبایل. |
| نوبت‌دهی (`نوبت دهی`) | `Front\CustomerController` (نوبت‌دهی عمومی)، `User\AppointmentController`، `API\AppointmentController` | **پیاده و تایید E2E شد (بخش ۴۲):** مبدل شمسی/میلادی و اعتبارسنجی موبایل ایرانی (`jalali.rs`)، صفحه رزرو `/{username}/appointment`، اسلات‌های `/slots` (`effective_cap` برای اسلات‌های قدیمی، تعطیلات، آخر هفته و ساعت تهران `+03:30`)، ثبت تراکنشی `FOR UPDATE` با قیمت سمت سرور و کُد پیگیری `PR-*`، رسید `/receipt/{code}` با محافظت حریم خصوصی، پیگیری/لغو عمومی (`/track`, `/cancel`)، داشبورد `/user/appointments` (فیلتر، خروجی CSV ایمن)، تولید دسته‌ای بازه‌ها (`/user/time-slots/generate`)، تنظیمات کلینیک/سرویس و هم‌ترازی `/api/v1/appointment/*`. |
| ایمیل SMTP | `MegaMailer`, `makeInvoice` | تأیید حساب، فاکتور عضویت (PDF پیوست) و پیام تماس؛ TLS/STARTTLS/SSL/plain؛ تست فقط با SMTP محلی بدون TLS؛ PDF فقط ASCII و بدون فونت فارسی. |

## پیاده‌نشده (باقی‌مانده)

| بخش | مرجع PHP | توضیح |
| --- | --- | --- |
| پنل کاربر (هسته SSR + ماژول‌ها) | ۴۴ کنترلر، ۲۱۰ ویو | **هسته + ماژول‌های SSR پیاده و در مرورگر تایید شد (بخش‌های ۲۱، ۲۴، ۲۶، ۳۹ و ۴۲):** داشبورد، پروفایل، تنظیمات سایت، رمز عبور، سوابق پرداخت، دنبال‌کنندگان/دنبال‌شوندگان، مهارت‌ها، خدمات، نمونه‌کارها، تجربیات کاری، تحصیلات، دستاوردها، نظرات، وبلاگ، پیام‌های تماس (`user_contact_messages`)، وی‌کارت، رزومه CV، شبکه‌های اجتماعی، انتخابگر تم با فیلتر ۷ دسته (`/user/themes`)، داشبورد/بازه‌ها/تولید دسته‌ای و تنظیمات نوبت‌دهی (`/user/appointments`, `/user/time-slots`, `/user/appointment-settings`, `/user/appointment-categories`) با برند یکپارچه `panel_brand(&session)` و منوی RTL. دامنه پیشرفته و درگاه‌های اختصاصی کاربر باقی است. |
| پنل ادمین (هسته SSR + ماژول‌ها) | ۴۱ کنترلر، ۱۰۷ ویو | **هسته + ماژول‌های CRUD SSR پیاده و در مرورگر تایید شد (بخش‌های ۲۲، ۲۵، ۲۷ و ۴۲):** ورود/خروج، داشبورد، کاربران (+ مسدود/فعال‌سازی و ثبت کاربر)، پکیج‌ها (+ ایجاد/toggle/حذف با رفع تایپ `ENUM('0','1')`)، گزارش پرداخت و اتصال `transactions.gateway_id`، درگاه‌ها (+ toggle)، فرآیندها (`processes.image`)، کوپن‌ها، وبلاگ، صفحات، FAQs، منو‌ساز (`menus`)، تنظیمات پایه سایت، نقش‌ها، مدیران، زبان‌ها، مشترکین با برند یکپارچه `panel_brand(&session)` و منوی RTL. ویرایش نقش/SEO/پاپ‌آپ و ارسال Push باقی است. |
| ۱۹ درگاه آنلاین دیگر | `app/Http/Controllers/Payment/*` | استرایپ، پی‌پال، ... همچنان ۴۲۲؛ کال‌بک‌های نوبت کاربر هم نیست |
| refund/void/inquiry درگاه‌ها | همان کنترلرها | پیاده نشده |
| درگاه‌های پرداخت کاربر | ۲۵ کنترلر، ۵٬۴۴۴ خط | پرداخت نوبت و تمدید عضویت |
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

- **`cargo test --lib`:** **۴۹ تست واحد پاس‌شده (`49 passed; 0 failed`)** شامل تست‌های مبدل شمسی (`jalali.rs`)، قالب‌ها (`themes.rs`)، درگاه‌ها، SEO، جایگزینی آواتار مفقود و پاک‌سازی HTML کارت ویزیت (`microsite.rs`).
- **بیلد و هم‌ترازی بیلدهای فرانت‌اند:** بیلد موفق `cargo build --release` و تطابق دقیق `SHA-256` فایل‌های `frontend/dist/` با `rust/public/react/` و `rust/frontend/dist/`.
- **بررسی مرورگر زنده (`agent-browser`) روی سرور `http://127.0.0.1:8010`:** تایید بدون خطا روی دسکتاپ (`1280x800`) و موبایل (`390x844`) با سرریز افقی صفر (`scrollWidth <= innerWidth`) و صفر تصویر شکسته برای SPA، پنل ادمین، پنل کاربر، میکروسایت‌ها، ۴۴ مسیر پیش‌نمایش `/preview/*` (۲۰ قالب پروفایل، ۱۶ vCard، ۸ CV) و جریان کامل E2E نوبت‌دهی (`/slots` → `POST /book` → `/receipt/{code}` → `/track` → `POST /cancel`) به‌همراه پاک‌سازی کامل داده‌های تستی در MariaDB.
- **`compare.js` و مسیرهای ماک‌شده پیشین:** ۱۱ اندپوینت داده‌ای GET برابر با PHP روی داده فعلی و `bootstrap` فقط `$.csrf` متفاوت؛ مسیرهای ایناماد، Web Push، تأیید ایمیل، reCAPTCHA، کوپن، پیام تماس، API v1، شش درگاه با ماک و SMTP محلی تست شده‌اند.
- **موارد تست‌نشده با سرویس خارجی واقعی:** درگاه‌های پرداخت واقعی (با اعتبارنامه تولیدی) و سرور SMTP خارجی با TLS واقعی.
