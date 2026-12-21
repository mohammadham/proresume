# Project Graph — ProResume

> Extracted: 2026-12-21T05:04:00.015Z · Source: current branch `react-frontend` (same Laravel app as `master` + React public SPA)
> Raw graph: [`project-graph.json`](./project-graph.json) · Extractor: `tools/rust-port/extract_graph.mjs`

The `graphify` skill is not installed in this environment, so this graph was extracted with an equivalent static-analysis pass over PHP, Blade, routes, migrations, and the React SPA.

## 1. Size and layers

| Metric | Count |
|---|---:|
| PHP classes/files (app + routes + config) | 1170 |
| Controllers | 158 |
| Models (incl. `app/Models/User/*`) | 77 |
| Migrations (database + updater) | 88 |
| Blade views | 778 |
| Declared routes (parsed from `routes/*.php`) | 807 |
| Routes reported by `php artisan route:list` | 842 |
| Tables touched by migrations | 80 |
| Tables in live MariaDB `proresume` | 80 (≈ 1.2M rows incl. 418 timezones, 943 subscribers) |
| React SPA source files | 18 (2.7k LOC, React 18 + Vite 5, no UI kit) |
| Language JSON files | 13 (3 namespaces: admin / user / front, 3 locales: en, ar, fa) |
| Third-party payment gateways | 25 online + offline gateways (6 Iranian: ZarinPal, Zibal, IDPay, NextPay, Pay.ir, Bank Mellat) |

| Layer | Files |
|---|---:|
| routes | 6 |
| controllers | 158 |
| models | 77 |
| services | 2 |
| middleware | 21 |
| helpers | 18 |
| mailJobsConsole | 16 |
| migrations | 88 |
| views | 778 |
| frontendSpa | 18 |
| langFiles | 13 |
| config | 25 |

## 2. Architecture

```mermaid
flowchart LR
  subgraph Browser
    SPA["React SPA (public, REACT_FRONT=1)"]
    BLADE["Blade views (admin + user + tenant microsites)"]
  end
  subgraph Laravel["Laravel 9 (PHP 8.3) — current origin"]
    R1["routes/web.php (792 Route calls)"]
    R2["routes/react_front.php (JSON /api/front/* + SPA shell)"]
    R3["routes/payment_gateways.php + routes/api.php (Sanctum v1)"]
    FC["Front\FrontendController (1850 LOC)"]
    FAC["Front\FrontApiController (806 LOC JSON mirror)"]
    CO["Front\CheckoutController (613 LOC)"]
    AD["Admin\* (50 controllers)"]
    US["User\* (75 controllers)"]
    PAY["Payment\* + User\Payment\* (25 gateways × 2)"]
    MD["Eloquent models (app/Models)"]
    HL["Helpers (Helper.php, UserPermissionHelper)"]
    VW["406 Blade views + 80 language JSON"]
  end
  DB[("MariaDB proresume — 80 tables")]
  SPA -->|/api/front/*| R2 --> FAC --> MD --> DB
  FAC --> CO --> MD
  SPA -->|HTML shell| R2
  BLADE --> R1 --> FC --> MD
  R1 --> AD --> MD
  R1 --> US --> MD
  R1 --> PAY --> MD
  FC --> VW
  AD --> VW
  US --> VW
  MD --> DB
  HL --> MD
```

## 3. Route files and prefixes

| Route file | Declared entries |
|---|---:|
| `routes/api.php` | 10 |
| `routes/payment_gateways.php` | 26 |
| `routes/react_front.php` | 39 |
| `routes/web.php` | 732 |

| First path segment | Routes |
|---|---:|
| `/api-integration` | 445 |
| `/appointment` | 81 |
| `/vcard` | 31 |
| `/api` | 22 |
| `/cv` | 14 |
| `/v1` | 10 |
| `/register` | 9 |
| `/language` | 9 |
| `/enamad` | 6 |
| `/section` | 6 |
| `/time-slot` | 6 |
| `/zarinpal` | 5 |
| `/zibal` | 5 |
| `/form` | 5 |
| `/idpay` | 4 |
| `/nextpay` | 4 |
| `/payir` | 4 |
| `/mellat` | 4 |
| `/registration` | 4 |
| `/password` | 4 |
| `/qr-code` | 4 |
| `/login` | 3 |
| `/checkout` | 3 |
| `/profile` | 3 |
| `/saved` | 3 |
| `/holidays` | 3 |
| `/categories` | 3 |
| `/` | 2 |
| `/website-templates` | 2 |
| `/cv-templates` | 2 |
| `/vcards` | 2 |
| `/users` | 2 |
| `/contact` | 2 |
| `/faqs` | 2 |
| `/blogs` | 2 |
| `/pricing` | 2 |
| `/blog` | 2 |
| `/p` | 2 |
| `/success` | 2 |
| `/myfatoorah` | 2 |
| `/midtrans` | 2 |
| `/forgot` | 2 |
| `/reset` | 2 |
| `/mail` | 2 |
| `/color` | 2 |
| `/footer-section` | 2 |
| `/watermark` | 2 |
| `/preference` | 2 |
| `/basic-settings` | 2 |
| `/theme` | 2 |
| `/favicon` | 2 |
| `/logo` | 2 |
| `/preloader` | 2 |
| `/react` | 1 |
| `/templates` | 1 |
| `/check-payment` | 1 |
| `/changelanguage` | 1 |
| `/subcheck` | 1 |
| `/push` | 1 |
| `/subscribe` | 1 |
| `/check` | 1 |
| `/change-theme` | 1 |
| `/change-language` | 1 |
| `/rtlcheck` | 1 |
| `/dashboard` | 1 |
| `/logout` | 1 |
| `/change-status` | 1 |
| `/payment-log` | 1 |
| `/domains` | 1 |
| `/request` | 1 |
| `/subdomain` | 1 |
| `/follower-list` | 1 |
| `/following-list` | 1 |
| `/follow` | 1 |
| `/unfollow` | 1 |
| `/setting` | 1 |
| `/update-appointment-setting` | 1 |
| `/all` | 1 |
| `/pending` | 1 |
| `/approved` | 1 |
| `/completed` | 1 |
| `/rejected` | 1 |
| `/bulk-delete-appointment` | 1 |
| `/details` | 1 |
| `/edit` | 1 |
| `/fetch-timeslot` | 1 |
| `/check-timeslot` | 1 |
| `/update` | 1 |
| `/bulk-delete-category` | 1 |
| `/get-all-languages` | 1 |
| `/category` | 1 |
| `/form-builder` | 1 |
| `/quote` | 1 |
| `/reset-serial` | 1 |
| `/user` | 1 |
| `/register-user` | 1 |
| `/mail_templates` | 1 |
| `/edit_mail_template` | 1 |
| `/update_mail_template` | 1 |
| `/change-password` | 1 |
| `/languages` | 1 |
| `/add-keyword` | 1 |
| `/plugins` | 1 |
| `/update-analytics` | 1 |
| `/update-whatsapp` | 1 |
| `/update-disqus` | 1 |
| `/update-pixel` | 1 |
| `/update-tawkto` | 1 |

Top controllers by number of route entries:

| Controller | Routes | File |
|---|---:|---|
| `Front\FrontendController` | 42 | `D:\Program Files\XAMPP\htdocs\proresume\updater\app\Http\Controllers\Front\FrontendController.php` |
| `User\GatewayController` | 31 | `D:\Program Files\XAMPP\htdocs\proresume\updater\app\Http\Controllers\User\GatewayController.php` |
| `Admin\GatewayController` | 31 | `D:\Program Files\XAMPP\htdocs\proresume\updater\app\Http\Controllers\Admin\GatewayController.php` |
| `User\VcardController` | 31 | `D:\Program Files\XAMPP\htdocs\proresume\updater\app\Http\Controllers\User\VcardController.php` |
| `User\AppointmentController` | 26 | `D:\Program Files\XAMPP\htdocs\proresume\updater\app\Http\Controllers\User\AppointmentController.php` |
| `Admin\BasicController` | 25 | `D:\Program Files\XAMPP\htdocs\proresume\updater\app\Http\Controllers\Admin\BasicController.php` |
| `Admin\LanguageController` | 24 | `D:\Program Files\XAMPP\htdocs\proresume\updater\app\Http\Controllers\Admin\LanguageController.php` |
| `Front\FrontApiController` | 22 | `D:\Program Files\XAMPP\htdocs\proresume\app\Http\Controllers\Front\FrontApiController.php` |
| `User\BasicController` | 22 | `D:\Program Files\XAMPP\htdocs\proresume\updater\app\Http\Controllers\User\BasicController.php` |
| `Admin\RegisterUserController` | 22 | `D:\Program Files\XAMPP\htdocs\proresume\updater\app\Http\Controllers\Admin\RegisterUserController.php` |
| `User\UserController` | 18 | `D:\Program Files\XAMPP\htdocs\proresume\updater\app\Http\Controllers\User\UserController.php` |
| `Front\SpaController` | 17 | `D:\Program Files\XAMPP\htdocs\proresume\app\Http\Controllers\Front\SpaController.php` |
| `Front\CustomerController` | 17 | `D:\Program Files\XAMPP\htdocs\proresume\updater\app\Http\Controllers\Front\CustomerController.php` |
| `User\LanguageController` | 12 | `D:\Program Files\XAMPP\htdocs\proresume\updater\app\Http\Controllers\User\LanguageController.php` |
| `User\PortfolioController` | 12 | `D:\Program Files\XAMPP\htdocs\proresume\updater\app\Http\Controllers\User\PortfolioController.php` |
| `Admin\PackageController` | 12 | `D:\Program Files\XAMPP\htdocs\proresume\updater\app\Http\Controllers\Admin\PackageController.php` |
| `User\CvController` | 10 | `D:\Program Files\XAMPP\htdocs\proresume\updater\app\Http\Controllers\User\CvController.php` |
| `User\CvSectionController` | 10 | `D:\Program Files\XAMPP\htdocs\proresume\updater\app\Http\Controllers\User\CvSectionController.php` |
| `User\BlogController` | 9 | `D:\Program Files\XAMPP\htdocs\proresume\updater\app\Http\Controllers\User\BlogController.php` |
| `Admin\PopupController` | 9 | `D:\Program Files\XAMPP\htdocs\proresume\updater\app\Http\Controllers\Admin\PopupController.php` |

## 4. Models and relationships

| Model | File | Relations |
|---|---|---|
| Admin | `updater/app/Models/Admin.php` | belongsTo → Role |
| ApiIntegration | `updater/app/Models/ApiIntegration.php` | — |
| BasicExtended | `updater/app/Models/BasicExtended.php` | belongsTo → Language |
| BasicSetting | `updater/app/Models/BasicSetting.php` | belongsTo → Language |
| Bcategory | `updater/app/Models/Bcategory.php` | hasMany → Blog |
| Blog | `updater/app/Models/Blog.php` | belongsTo → Bcategory<br>belongsTo → Language |
| City | `updater/app/Models/City.php` | — |
| Coupon | `updater/app/Models/Coupon.php` | — |
| Customer | `updater/app/Models/Customer.php` | — |
| EmailTemplate | `updater/app/Models/EmailTemplate.php` | — |
| Faq | `updater/app/Models/Faq.php` | — |
| Feature | `updater/app/Models/Feature.php` | belongsTo → Language |
| Guest | `updater/app/Models/Guest.php` | — |
| Language | `updater/app/Models/Language.php` | hasOne → BasicSetting<br>hasOne → BasicExtended<br>hasOne → Seo<br>hasMany → Menu<br>hasMany → Feature<br>hasMany → Testimonial<br>hasMany → Partner<br>hasMany → Ulink<br>hasMany → Page<br>hasMany → Faq<br>hasMany → Bcategory<br>hasMany → Process<br>hasMany → Blog<br>hasMany → Popup |
| Membership | `updater/app/Models/Membership.php` | — |
| Menu | `updater/app/Models/Menu.php` | belongsTo → Language |
| OfflineGateway | `updater/app/Models/OfflineGateway.php` | — |
| Package | `updater/app/Models/Package.php` | hasMany → Membership |
| Page | `updater/app/Models/Page.php` | belongsTo → Language |
| Partner | `updater/app/Models/Partner.php` | belongsTo → Language |
| PaymentGateway | `updater/app/Models/PaymentGateway.php` | — |
| Popup | `updater/app/Models/Popup.php` | — |
| Process | `updater/app/Models/Process.php` | belongsTo → Language |
| Province | `updater/app/Models/Province.php` | — |
| Role | `updater/app/Models/Role.php` | hasMany → Admin |
| Scategory | `updater/app/Models/Scategory.php` | belongsTo → Language |
| Seo | `updater/app/Models/Seo.php` | — |
| Sitemap | `updater/app/Models/Sitemap.php` | — |
| Social | `updater/app/Models/Social.php` | — |
| Subscriber | `updater/app/Models/Subscriber.php` | — |
| Testimonial | `updater/app/Models/Testimonial.php` | belongsTo → Language |
| Timezone | `updater/app/Models/Timezone.php` | — |
| Transaction | `updater/app/Models/Transaction.php` | — |
| Ulink | `updater/app/Models/Ulink.php` | belongsTo → Language |
| User\Achievement | `updater/app/Models/User/Achievement.php` | — |
| User\AppointmentBooking | `updater/app/Models/User/AppointmentBooking.php` | — |
| User\BasicSetting | `updater/app/Models/User/BasicSetting.php` | hasMany → User\Language |
| User\Blog | `updater/app/Models/User/Blog.php` | belongsTo → User<br>belongsTo → User\BlogCategory |
| User\BlogCategory | `updater/app/Models/User/BlogCategory.php` | hasMany → User\Blog |
| User\Category | `updater/app/Models/User/Category.php` | — |
| User\ContactMessage | `updater/app/Models/User/ContactMessage.php` | — |
| User\Education | `updater/app/Models/User/Education.php` | — |
| User\ExperienceCategory | `updater/app/Models/User/ExperienceCategory.php` | — |
| User\Feature | `updater/app/Models/User/Feature.php` | — |
| User\Follower | `updater/app/Models/User/Follower.php` | — |
| User\FormInput | `updater/app/Models/User/FormInput.php` | — |
| User\FormInputOption | `updater/app/Models/User/FormInputOption.php` | — |
| User\Gallery | `updater/app/Models/User/Gallery.php` | — |
| User\HomePageText | `updater/app/Models/User/HomePageText.php` | belongsTo → User\Language |
| User\JobExperience | `updater/app/Models/User/JobExperience.php` | — |
| User\Language | `updater/app/Models/User/Language.php` | hasOne → BasicSetting<br>hasMany → User\UserService<br>hasMany → User\UserTestimonial<br>hasMany → User\Blog<br>hasMany → User\BlogCategory<br>hasMany → User\Skill<br>hasMany → User\Achievement<br>hasMany → User\Portfolio<br>hasMany → User\PortfolioCategory<br>hasMany → User\JobExperience<br>hasMany → User\SEO<br>hasMany → User\HomePageText<br>hasMany → User\Education |
| User\Portfolio | `updater/app/Models/User/Portfolio.php` | belongsTo → User\PortfolioCategory<br>hasMany → User\PortfolioImage |
| User\PortfolioCategory | `updater/app/Models/User/PortfolioCategory.php` | hasMany → User\Portfolio |
| User\PortfolioImage | `updater/app/Models/User/PortfolioImage.php` | belongsTo → User\Portfolio |
| User\SEO | `updater/app/Models/User/SEO.php` | — |
| User\Skill | `updater/app/Models/User/Skill.php` | — |
| User\SkillCategory | `updater/app/Models/User/SkillCategory.php` | hasMany → User\Skill |
| User\Social | `updater/app/Models/User/Social.php` | — |
| User\UserCustomDomain | `updater/app/Models/User/UserCustomDomain.php` | belongsTo → User |
| User\UserCv | `updater/app/Models/User/UserCv.php` | belongsTo → User<br>hasMany → User\UserCvSection |
| User\UserCvSection | `updater/app/Models/User/UserCvSection.php` | belongsTo → User\UserCv |
| User\UserDay | `updater/app/Models/User/UserDay.php` | — |
| User\UserEmailTemplate | `updater/app/Models/User/UserEmailTemplate.php` | — |
| User\UserHoliday | `updater/app/Models/User/UserHoliday.php` | — |
| User\UserOfflinePaymentGateway | `updater/app/Models/User/UserOfflinePaymentGateway.php` | — |
| User\UserPaymentGateway | `updater/app/Models/User/UserPaymentGateway.php` | — |
| User\UserPermission | `updater/app/Models/User/UserPermission.php` | — |
| User\UserQrCode | `updater/app/Models/User/UserQrCode.php` | — |
| User\UserService | `updater/app/Models/User/UserService.php` | — |
| User\UserTestimonial | `updater/app/Models/User/UserTestimonial.php` | — |
| User\UserTimeSlot | `updater/app/Models/User/UserTimeSlot.php` | — |
| User\UserVcard | `updater/app/Models/User/UserVcard.php` | belongsTo → User<br>hasMany → User\UserVcardService<br>hasMany → User\UserVcardProject<br>hasMany → User\UserVcardTestimonial |
| User\UserVcardProject | `updater/app/Models/User/UserVcardProject.php` | belongsTo → User\UserVcard |
| User\UserVcardService | `updater/app/Models/User/UserVcardService.php` | belongsTo → User\UserVcard |
| User\UserVcardTestimonial | `updater/app/Models/User/UserVcardTestimonial.php` | belongsTo → User\UserVcard |
| User\WorkProcess | `updater/app/Models/User/WorkProcess.php` | — |
| User | `updater/app/Models/User.php` | hasMany → Membership<br>hasMany → User\UserCustomDomain<br>hasOne → User\UserPermission<br>hasOne → User\BasicSetting<br>hasMany → User\Portfolio<br>hasMany → User\PortfolioCategory<br>hasMany → User\Skill<br>hasMany → User\Achievement<br>hasMany → User\UserService<br>hasMany → User\SEO<br>hasMany → User\UserTestimonial<br>hasMany → User\Blog<br>hasMany → User\BlogCategory<br>hasMany → User\Social<br>hasMany → User\JobExperience<br>hasMany → User\Education<br>hasOne → User\UserPermission<br>hasMany → User\Language<br>hasMany → User\HomePageText<br>hasMany → User\UserCustomDomain<br>hasMany → User\UserCv<br>hasMany → User\UserQrCode<br>hasMany → User\UserVcard |

## 5. Biggest controllers (porting hot-spots)

| Controller | Lines |
|---|---:|
| `Front/FrontendController.php` | 1851 |
| `Admin/LanguageController.php` | 1771 |
| `Admin/RegisterUserController.php` | 1193 |
| `User/GatewayController.php` | 958 |
| `User/VcardController.php` | 914 |
| `Front/CustomerController.php` | 870 |
| `Front/FrontApiController.php` | 807 |
| `Payment/MellatController.php` | 721 |
| `User/GatewayController.php.tmp` | 716 |
| `User/Payment/MellatController.php` | 711 |
| `Front/UsercheckoutController.php` | 632 |
| `Front/CheckoutController.php` | 614 |
| `Admin/BasicController.php` | 583 |
| `User/BasicController.php` | 581 |
| `Admin/GatewayController.php` | 547 |

## 6. React SPA (public site) — already light, becomes the Rust front-end

| File | Lines |
|---|---:|
| `frontend/src/api.js` | 58 |
| `frontend/src/components/Footer.jsx` | 140 |
| `frontend/src/components/Header.jsx` | 148 |
| `frontend/src/components/Layout.jsx` | 309 |
| `frontend/src/components/SmartLink.jsx` | 20 |
| `frontend/src/main.jsx` | 78 |
| `frontend/src/pages/Blog.jsx` | 176 |
| `frontend/src/pages/Checkout.jsx` | 428 |
| `frontend/src/pages/Galleries.jsx` | 132 |
| `frontend/src/pages/Home.jsx` | 424 |
| `frontend/src/pages/Misc.jsx` | 299 |
| `frontend/src/pages/Pricing.jsx` | 29 |
| `frontend/src/pages/Register.jsx` | 235 |
| `frontend/src/pages/Success.jsx` | 54 |
| `frontend/src/store-hooks.jsx` | 18 |
| `frontend/src/store.js` | 26 |
| `frontend/src/theme.js` | 77 |
| `frontend/src/utils.js` | 46 |

SPA calls (deduplicated): 23 references to `/api/front/*` endpoints; see `api_calls` in the JSON graph.

## 7. Porting implication for Laravel Rust

1. **Shared database**: Rust reads the existing MariaDB schema; PHP keeps ownership of the schema until the Rust migration set is proven on a copy.
2. **Public SPA first**: `FrontApiController` is a self-contained JSON mirror (39 routes) → direct 1:1 port to Rust handlers + raw SQL.
3. **Views cannot be translated mechanically**: 406 Blade views map to either the React SPA (public) or Jinja templates / Inertia pages (admin/user). Port in domain slices.
4. **Payment callbacks**: 25 gateways × (plan + user) are isolated in controller classes; port Iranian gateways first (ZarinPal, Zibal, IDPay, NextPay, Pay.ir, Mellat), keep the rest on PHP until ported.
5. **Auth**: PHP session cookies and Sanctum tokens are not readable by the Rust app; the Rust app issues its own session cookie and accepts/creates Sanctum-compatible tokens in `personal_access_tokens` (sha256 hash format).
