<?php

namespace App\Http\Controllers\User\Payment;

use App\Http\Controllers\Front\UsercheckoutController;
use App\Http\Helpers\MegaMailer;
use App\Models\Package;
use App\Models\Transaction;
use App\Http\Controllers\User\Payment\Concerns\HandlesLostCheckout;
use App\Models\User\UserPaymentGateway;
use Illuminate\Http\Request;
use App\Http\Controllers\Controller;
use Illuminate\Support\Facades\Session;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Http;
use Illuminate\Support\Facades\Log;
use Carbon\Carbon;
use Illuminate\Support\Facades\Redirect;
use App\Models\Language;
use App\Models\User\BasicSetting;
use App\Http\Helpers\UserPermissionHelper;
use Illuminate\Support\Str;

class ZarinPalController extends Controller
{
    use HandlesLostCheckout;

    private $merchant_id;
    private $sandbox_mode;
    private $callback_url;
    private $description;

    public function __construct()
    {
        // getUser() resolves the gateway owner from the request URL. It has
        // nothing to work with on the CLI, where Laravel builds the route
        // table by instantiating every controller (`artisan route:list`), so
        // this eager lookup used to abort the whole command. Bail out instead
        // of fataling; on a real request the owner is present and the gateway
        // config loads below.
        try {
            $gatewayOwner = getUser();
        } catch (\Illuminate\Database\Eloquent\ModelNotFoundException $e) {
            // getUser() resolves the owner from the request URL and throws when
            // the first path segment is not a profile. Gateway callbacks such as
            // /zarinpal/notify are reached outside any profile URL, so treat that as
            // "no owner" rather than rendering a 404. The callback re-reads the
            // gateway row off its transaction instead (loadGatewayConfig there).
            $gatewayOwner = null;
        }

        if (empty($gatewayOwner)) {
            return;
        }

        $this->loadGatewayConfig(
            UserPaymentGateway::whereKeyword('zarinpal')
                ->where('user_id', $gatewayOwner->id)
                ->first()
        );
    }

    /**
     * Map a user_payment_gateways row onto this controller's credentials.
     * Called from the constructor for the vendor's own pages, and from the
     * payment callback - which reaches a top-level /zarinpal/notify URL with no
     * profile in it - with the row read back off the transaction.
     */
    private function loadGatewayConfig($data): void
    {
        $paydata = $data->convertAutoData();
        $this->merchant_id = $paydata['merchant_id'] ?? '';
        $this->sandbox_mode = $paydata['sandbox_status'] ?? 1;
        $this->description = $paydata['text'] ?? 'پرداخت اشتراک';
        $this->callback_url = $paydata['callback_url'] ?? route('customer.appointment.zarinpal.notify');
    }

    public function paymentProcess($request, $_amount, $_title, $_success_url, $_cancel_url)
    {
        $title = $_title;
        $price = $_amount;
        $cancel_url = $_cancel_url;
        $success_url = $_success_url;

        $requestData = is_array($request) ? $request : $request->all();
        $phone = is_array($request) ? ($request['phone'] ?? '') : ($request->phone ?? '');
        $email = is_array($request) ? ($request['email'] ?? '') : ($request->email ?? '');
        $ip = is_array($request) ? request()->ip() : $request->ip();

        // P1-2: Base currency check (ZarinPal V4 requires amount in Rial)
        $currentLang = session()->has('lang')
            ? Language::where('code', session()->get('lang'))->first()
            : Language::where('is_default', 1)->first();
        $baseCurrency = strtoupper($currentLang->basic_extended->base_currency_text ?? 'IRT');
        if (!in_array($baseCurrency, ['IRR', 'IRT'])) {
            return redirect($cancel_url)->with('error', 'ارز پایه سایت با درگاه ایرانی سازگار نیست.');
        }

        // ZarinPal V4 expects amount in Rial. Convert Toman → Rial if needed.
        $amountInRial = (int) round($baseCurrency === 'IRT' ? $price * 10 : $price);

        // P1-3: Min amount (1,000 Rial)
        if ($amountInRial < 1000) {
            return redirect($cancel_url)->with('error', 'مبلغ کمتر از حداقل مجاز درگاه است.');
        }

        $orderId = 'ZARINPAL_' . Str::uuid()->toString();
        Session::put('request', $requestData);
        Session::put('amount', $amountInRial);
        Session::put('paymentFor', Session::get('paymentFor'));
        Session::put('zarinpal_order_id', $orderId);

        $api_url = $this->sandbox_mode == 1
            ? 'https://sandbox.zarinpal.com/pg/v4/payment/request.json'
            : 'https://api.zarinpal.com/pg/v4/payment/request.json';

        $payload = [
            'merchant_id' => $this->merchant_id,
            'amount' => $amountInRial,
            'callback_url' => $this->callback_url,
            'description' => $this->description,
            'metadata' => [
                'mobile' => $phone,
                'email' => $email,
            ],
        ];

        try {
            $response = Http::timeout(30)->post($api_url, $payload);
            $result = $response->json();

            Log::channel('payment')->info('ZarinPal payment initiation (vendor)', [
                'amount' => $price, 'sandbox' => $this->sandbox_mode,
                'code' => $result['data']['code'] ?? 'unknown', 'order_id' => $orderId,
            ]);

            if (isset($result['data']['code']) && $result['data']['code'] == 100) {
                $authority = $result['data']['authority'];
                Session::put('zarinpal_authority', $authority);

                Transaction::create([
                    'user_id' => auth()->id() ?? null,
                    'gateway_id' => UserPaymentGateway::whereKeyword('zarinpal')->where('user_id', getUser()->id)->value('id'),
                    'amount' => $amountInRial,
                    'transaction_id' => $authority,
                    'order_id' => $orderId,
                    'status' => 'pending',
                    'currency' => 'IRR',
                    'ip' => $ip,
                ]);

                $payment_url = $this->sandbox_mode == 1
                    ? 'https://sandbox.zarinpal.com/pg/StartPay/' . $authority
                    : 'https://www.zarinpal.com/pg/StartPay/' . $authority;
                return Redirect::away($payment_url);
            }

            $error_message = $result['errors']['message'] ?? 'خطا در اتصال به درگاه پرداخت';
            Log::channel('payment')->warning('ZarinPal init failed (vendor)', ['result' => $result]);
            return redirect($cancel_url)->with('error', $error_message);
        } catch (\Exception $e) {
            Log::channel('payment')->error('ZarinPal init error (vendor)', ['error' => $e->getMessage()]);
            return redirect($cancel_url)->with('error', 'خطا در اتصال به درگاه پرداخت.');
        }
    }

    public function successPayment(Request $request)
    {
        $requestData = Session::get('request');
        $currentLang = session()->has('lang') ? Language::where('code', session()->get('lang'))->first() : Language::where('is_default', 1)->first();
        $be = $currentLang->basic_extended;
        $bs = $currentLang->basic_setting;

        $authority = is_array($request) ? ($request['Authority'] ?? '') : $request->get('Authority');
        $status = is_array($request) ? ($request['Status'] ?? '') : $request->get('Status');
        $cancel_url = route('customer.appointment.zarinpal.cancel');

        // P1-5: Idempotency — lockForUpdate
        try {
            $transaction = DB::transaction(function () use ($authority) {
                $t = Transaction::where('transaction_id', $authority)
                    ->whereIn('gateway_id', UserPaymentGateway::whereKeyword('zarinpal')->pluck('id'))
                    ->lockForUpdate()->first();
                if (!$t) { throw new \DomainException('TRANSACTION_NOT_FOUND'); }
                if ($t->status !== 'pending') { throw new \DomainException('ALREADY_PROCESSED:' . $t->status); }
                $t->update(['status' => 'processing']);
                return $t;
            });
        } catch (\DomainException $e) {
            $msg = $e->getMessage();
            if ($msg === 'TRANSACTION_NOT_FOUND') {
                Log::channel('payment')->warning('ZarinPal callback: transaction not found (vendor)', ['authority' => $authority]);
                return redirect($cancel_url)->with('error', 'کد مرجع پرداخت معتبر نیست');
            }
            Log::channel('payment')->info('ZarinPal callback: duplicate (vendor)', ['authority' => $authority, 'state' => $msg]);
            return redirect($cancel_url)->with('warning', 'این تراکنش قبلاً پردازش شده است.');
        }

        // The provider called back outside any profile URL, so the constructor
        // could not resolve the vendor. Load the credentials from the row that
        // created this transaction, or the verify call goes out keyless.
        $this->loadGatewayConfig(UserPaymentGateway::find($transaction->gateway_id));

        // Check if payment was successful on ZarinPal side
        if ($status != 'OK') {
            $transaction->update(['status' => 'failed']);
            return redirect($cancel_url)->with('error', 'پرداخت توسط کاربر لغو شد یا ناموفق بود');
        }

        // Verify payment with ZarinPal API
        $api_url = $this->sandbox_mode == 1
            ? 'https://sandbox.zarinpal.com/pg/v4/payment/verify.json'
            : 'https://api.zarinpal.com/pg/v4/payment/verify.json';

        $payload = [
            'merchant_id' => $this->merchant_id,
            'amount' => $transaction->amount,
            'authority' => $authority
        ];

        try {
            $response = Http::timeout(30)->post($api_url, $payload);
            $result = $response->json();

            // Code 100 = Success, 101 = Already verified
            if (isset($result['data']['code']) && in_array($result['data']['code'], [100, 101])) {
                $ref_id = $result['data']['ref_id'] ?? '';
                $paymentFor = Session::get('paymentFor');

                // The buyer came back without the session this payment
                // started in (a server-to-server POST carries no cookie,
                // and so do other devices, cleared cookies and expiry).
                // The money is real at this point; delivering nothing
                // silently is what this guard prevents.
                if ($this->checkoutPayloadLost($requestData, $paymentFor)) {
                    return $this->lostCheckout($transaction, 'ZarinPal', $paymentFor);
                }
                $package = Package::find($requestData['package_id']);
                $transaction_id = UserPermissionHelper::uniqidReal(8);
                $transaction_details = json_encode([
                    'authority' => $authority,
                    'ref_id' => $ref_id,
                    'code' => $result['data']['code']
                ]);

                // Update transaction status
                $transaction->update([
                    'status' => 'success',
                    'tracking_code' => $ref_id,
                ]);

                if ($paymentFor == 'membership') {
                    $amount = $requestData['price'];
                    $password = $requestData['password'];
                    $checkout = new UsercheckoutController();
                    $user = $checkout->store($requestData, $transaction_id, $transaction_details, $amount, $be, $password);

                    $lastMemb = $user->memberships()->orderBy('id', 'DESC')->first();
                    $activation = Carbon::parse($lastMemb->start_date);
                    $expire = Carbon::parse($lastMemb->expire_date);
                    $file_name = $this->makeInvoice($requestData, 'membership', $user, $password, $amount, 'ZarinPal', $requestData['phone'], $be->base_currency_symbol_position, $be->base_currency_symbol, $be->base_currency_text, $transaction_id, $package->title);

                    $mailer = new MegaMailer();
                    $data = [
                        'toMail' => $user->email,
                        'toName' => $user->fname,
                        'username' => $user->username,
                        'package_title' => $package->title,
                        'package_price' => ($be->base_currency_text_position == 'left' ? $be->base_currency_text . ' ' : '') . $package->price . ($be->base_currency_text_position == 'right' ? ' ' . $be->base_currency_text : ''),
                        'activation_date' => $activation->toFormattedDateString(),
                        'expire_date' => Carbon::parse($expire->toFormattedDateString())->format('Y') == '9999' ? 'Lifetime' : $expire->toFormattedDateString(),
                        'membership_invoice' => $file_name,
                        'website_title' => $bs->website_title,
                        'templateType' => 'registration_with_premium_package',
                        'type' => 'registrationWithPremiumPackage',
                    ];
                    $mailer->mailFromAdmin($data);
                    session()->flash('success', __('successful payment'));
                    Session::forget('request');
                    Session::forget('paymentFor');
                    Session::forget('zarinpal_authority');
                    return redirect()->route('success.page');
                } elseif ($paymentFor == 'extend') {
                    $amount = $requestData['price'];
                    $password = uniqid('qrcode');
                    $checkout = new UsercheckoutController();
                    $user = $checkout->store($requestData, $transaction_id, $transaction_details, $amount, $be, $password);
                    $lastMemb = $user->memberships()->orderBy('id', 'DESC')->first();
                    $activation = Carbon::parse($lastMemb->start_date);
                    $expire = Carbon::parse($lastMemb->expire_date);
                    $file_name = $this->makeInvoice($requestData, 'extend', $user, $password, $amount, $requestData['payment_method'], $user->phone_number, $be->base_currency_symbol_position, $be->base_currency_symbol, $be->base_currency_text, $transaction_id, $package->title);
                    $mailer = new MegaMailer();
                    $data = [
                        'toMail' => $user->email,
                        'toName' => $user->fname,
                        'username' => $user->username,
                        'package_title' => $package->title,
                        'package_price' => ($be->base_currency_text_position == 'left' ? $be->base_currency_text . ' ' : '') . $package->price . ($be->base_currency_text_position == 'right' ? ' ' . $be->base_currency_text : ''),
                        'activation_date' => $activation->toFormattedDateString(),
                        'expire_date' => Carbon::parse($expire->toFormattedDateString())->format('Y') == '9999' ? 'Lifetime' : $expire->toFormattedDateString(),
                        'membership_invoice' => $file_name,
                        'website_title' => $bs->website_title,
                        'templateType' => 'membership_extend',
                        'type' => 'membershipExtend',
                    ];
                    $mailer->mailFromAdmin($data);
                    session()->flash('success', __('successful payment'));
                    Session::forget('request');
                    Session::forget('paymentFor');
                    Session::forget('zarinpal_authority');
                    return redirect()->route('success.page');
                }
            } else {
                $transaction->update(['status' => 'failed']);
                $error_message = $result['errors']['message'] ?? 'خطا در تایید پرداخت';
                return redirect($cancel_url)->with('error', $error_message);
            }
        } catch (\Exception $e) {
            $transaction->update(['status' => 'failed']);
            Log::channel('payment')->error('ZarinPal verify error (vendor)', ['authority' => $authority, 'error' => $e->getMessage()]);
            return redirect($cancel_url)->with('error', 'خطا در تایید پرداخت.');
        }

        return redirect($cancel_url);
    }

    public function cancelPayment()
    {
        $requestData = Session::get('request');
        $paymentFor = Session::get('paymentFor');
        $authority = Session::get('zarinpal_authority');

        session()->flash('warning', __('cancel_payment'));
        Session::forget('zarinpal_authority');

        // Update transaction status if authority exists
        if ($authority) {
            $transaction = Transaction::where('transaction_id', $authority)
                ->whereIn('gateway_id', UserPaymentGateway::whereKeyword('zarinpal')->pluck('id'))
                ->first();
            if ($transaction) {
                $transaction->update(['status' => 'cancelled']);
            }
        }

        // The cancel URL is a public gateway callback: it can be opened cold (no
        // session) or long after the checkout session expired. Fall back to the
        // pricing page instead of reading offsets off a null array.
        $requestData = is_array($requestData) ? $requestData : [];

        if ($paymentFor == 'membership' && !empty($requestData['package_id'])) {
            return redirect()
                ->route('front.register.view', ['status' => $requestData['package_type'] ?? 'default', 'id' => $requestData['package_id']])
                ->withInput($requestData);
        } elseif (!empty($requestData['package_id'])) {
            return redirect()
                ->route('user.plan.extend.checkout', ['package_id' => $requestData['package_id']])
                ->withInput($requestData);
        }

        return redirect()->route('front.pricing');
    }

    /**
     * Refund a payment
     *
     * @param string $authority The authority from original payment
     * @param float|null $amount Amount to refund (null = full refund)
     * @param string $reason Reason for refund
     * @return array Result with success status and message
     */
    public function refund($authority, $amount = null, $reason = 'Refund requested')
    {
        // $api_url = $this->sandbox_mode == 1
        //     ? 'https://sandbox.zarinpal.com/pg/v4/payment/refund.json'
        //     : 'https://api.zarinpal.com/pg/v4/payment/refund.json';

        // $payload = [
        //     'merchant_id' => $this->merchant_id,
        //     'authority' => $authority,
        // ];

        // if ($amount !== null) {
        //     $payload['amount'] = $amount;
        // }

        // try {
        //     $response = Http::timeout(30)->post($api_url, $payload);
        //     $result = $response->json();

        //     if (isset($result['data']['code']) && $result['data']['code'] == 100) {
        //         return [
        //             'success' => true,
        //             'message' => 'بازپرداخت با موفقیت انجام شد.',
        //             'ref_id' => $result['data']['ref_id'] ?? null,
        //         ];
        //     } else {
        //         $error_code = $result['data']['code'] ?? 0;
        //         $error_messages = [
        //             -9 => 'خطای اعتبارسنجی داده‌ها',
        //             -10 => 'مرچنت کد یافت نشد',
        //             -11 => 'مرچنت غیرفعال است',
        //             -12 => 'مبلغ نامعتبر است',
        //             -13 => 'مبلغ کمتر از حداقل مجاز',
        //             -14 => 'مبلغ بیشتر از حداکثر مجاز',
        //             -15 => 'تراکنش تکراری',
        //             -16 => 'خطای داخلی',
        //             -17 => 'IP مسدود شده',
        //             -18 => 'مرچنت تایید نشده',
        //             -19 => 'Callback URL نامعتبر',
        //             -20 => 'Description نامعتبر',
        //             -21 => 'موبایل نامعتبر',
        //             -22 => 'ایمیل نامعتبر',
        //             -30 => 'تراکنش یافت نشد',
        //             -31 => 'تراکنش تایید شده است',
        //             -32 => 'مبلغ تایید شده با مبلغ درخواستی متفاوت است',
        //             -33 => 'تراکنش انقضا یافته',
        //             -34 => 'تراکنش لغو شده',
        //             -35 => 'تراکنش نامعتبر',
        //             -36 => 'تراکنش تکراری',
        //             -40 => 'خطای سیستمی',
        //             -41 => 'مرچنت تایید نشده',
        //             -42 => 'تراکنش در انتظار تایید',
        //             -50 => 'خطای بانک',
        //             -51 => 'بانک در دسترس نیست',
        //             -52 => 'خطای شبکه',
        //             -53 => 'مبلغ کمتر از حداقل',
        //             -54 => 'مبلغ بیشتر از حداکثر',
        //             -60 => 'بازپرداخت امکان‌پذیر نیست',
        //             -61 => 'مبلغ بازپرداخت بیشتر از مبلغ تراکنش',
        //         ];
        //         $error_message = $error_messages[$error_code] ?? ($result['errors']['message'] ?? 'خطا در بازپرداخت');
        //         return [
        //             'success' => false,
        //             'message' => $error_message,
        //         ];
        //     }
        // } catch (\Exception $e) {
        //     return [
        //         'success' => false,
        //         'message' => 'خطا در بازپرداخت: ' . $e->getMessage(),
        //     ];
        // }
        // NOTE: ZarinPal V4 refund requires OAuth Bearer access token + session_id
        // (not merchant_id + authority). Throw until OAuth is wired up.
        throw new \RuntimeException('ZarinPal refund is not configured. Please contact support.');
    }

    /**
     * Void a payment (cancel before settlement)
     *
     * @param string $authority The authority from original payment
     * @return array Result with success status and message
     */
    public function void($authority)
    {
        return $this->refund($authority, null, 'Payment voided');
    }
}
