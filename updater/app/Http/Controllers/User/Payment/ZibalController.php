<?php

namespace App\Http\Controllers\User\Payment;

use App\Http\Controllers\Front\UsercheckoutController;
use App\Http\Helpers\MegaMailer;
use App\Models\Package;
use App\Models\Transaction;
use App\Http\Controllers\User\Payment\Concerns\HandlesLostCheckout;
use App\Models\User\UserPaymentGateway;
use App\Http\Controllers\Controller;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\Session;
use Illuminate\Support\Facades\Http;
use Carbon\Carbon;
use Illuminate\Support\Facades\Redirect;
use App\Models\Language;
use App\Models\User\BasicSetting;
use App\Http\Helpers\UserPermissionHelper;
use Illuminate\Support\Str;
use Illuminate\Support\Facades\Log;
use Illuminate\Support\Facades\DB;

class ZibalController extends Controller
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
            // /zibal/notify are reached outside any profile URL, so treat that as
            // "no owner" rather than rendering a 404. The callback re-reads the
            // gateway row off its transaction instead (loadGatewayConfig there).
            $gatewayOwner = null;
        }

        if (empty($gatewayOwner)) {
            return;
        }

        $this->loadGatewayConfig(
            UserPaymentGateway::whereKeyword('zibal')
                ->where('user_id', $gatewayOwner->id)
                ->first()
        );
    }

    /**
     * Map a user_payment_gateways row onto this controller's credentials.
     * Called from the constructor for the vendor's own pages, and from the
     * payment callback - which reaches a top-level /zibal/notify URL with no
     * profile in it - with the row read back off the transaction.
     */
    private function loadGatewayConfig($data): void
    {
        $paydata = $data->convertAutoData();
        $this->merchant_id = $paydata['merchant_id'] ?? '';
        $this->sandbox_mode = $paydata['sandbox_status'] ?? 1;
        $this->description = $paydata['text'] ?? 'پرداخت اشتراک';
        $this->callback_url = $paydata['callback_url'] ?? route('customer.appointment.zibal.notify');
    }

    public function paymentProcess($request, $_amount, $_title, $_success_url, $_cancel_url)
    {
        $title = $_title;
        $price = $_amount;
        $cancel_url = $_cancel_url;
        $success_url = $_success_url;

        $requestData = is_array($request) ? $request : $request->all();
        $phone = is_array($request) ? ($request['phone'] ?? '') : ($request->phone ?? '');
        $ip = is_array($request) ? request()->ip() : $request->ip();

        // P1-2: Base currency check + convert Toman → Rial (Zibal requires Rial)
        $currentLang = session()->has('lang')
            ? Language::where('code', session()->get('lang'))->first()
            : Language::where('is_default', 1)->first();
        $baseCurrency = strtoupper($currentLang->basic_extended->base_currency_text ?? 'IRR');
        if (!in_array($baseCurrency, ['IRR', 'IRT'])) {
            return redirect($cancel_url)->with('error', 'ارز پایه سایت با درگاه ایرانی سازگار نیست.');
        }

        $amountInRial = (int) round($baseCurrency === 'IRT' ? $price * 10 : $price);

        // P1-3: Min amount check for Zibal (1,000 Rial)
        if ($amountInRial < 1000) {
            return redirect($cancel_url)->with('error', 'حداقل مبلغ قابل پرداخت ۱،۰۰۰ ریال است.');
        }

        // Generate unique order ID for idempotency
        $orderId = 'ZIBAL_' . Str::uuid()->toString();

        // Store request data in session for later use
        Session::put('request', $requestData);
        Session::put('amount', $_amount);
        Session::put('paymentFor', Session::get('paymentFor'));
        Session::put('zibal_order_id', $orderId);

        // Prepare data for Zibal API
        $merchant = $this->sandbox_mode == 1 ? 'zibal' : $this->merchant_id;
        $api_url = 'https://gateway.zibal.ir/v1/request';

        $payload = [
            'merchant' => $merchant,
            'amount' => $amountInRial,
            'callbackUrl' => $this->callback_url,
            'description' => $this->description,
            'mobile' => $phone,
            'orderId' => $orderId,
        ];

        try {
            $response = Http::timeout(30)->post($api_url, $payload);
            $result = $response->json();

            Log::channel('payment')->info('Zibal payment initiation (vendor)', [
                'order_id' => $orderId,
                'amount' => $amountInRial,
                'sandbox' => $this->sandbox_mode,
                'result' => $result['result'] ?? 'unknown',
                'has_track_id' => isset($result['trackId']),
            ]);

            if (isset($result['result']) && $result['result'] == 100) {
                $trackId = $result['trackId'];
                Session::put('zibal_track_id', $trackId);

                Transaction::create([
                    'user_id' => auth()->id() ?? null,
                    'gateway_id' => UserPaymentGateway::whereKeyword('zibal')->where('user_id', getUser()->id)->value('id'),
                    'amount' => $amountInRial,
                    'transaction_id' => $trackId,
                    'order_id' => $orderId,
                    'status' => 'pending',
                    'currency' => 'IRR',
                    'ip' => $ip,
                ]);

                $payment_url = 'https://gateway.zibal.ir/start/' . $trackId;

                return Redirect::away($payment_url);
            } else {
                $error_message = $result['message'] ?? 'خطا در اتصال به درگاه پرداخت';
                return redirect($cancel_url)->with('error', $error_message);
            }
        } catch (\Exception $e) {
            Log::channel('payment')->error('Zibal payment initiation error (vendor)', [
                'order_id' => $orderId,
                'error' => $e->getMessage(),
            ]);
            return redirect($cancel_url)->with('error', 'خطا در پرداخت. لطفاً مجدداً تلاش کنید.');
        }
    }

    public function successPayment(Request $request)
    {
        $requestData = Session::get('request');
        $currentLang = session()->has('lang') ? Language::where('code', session()->get('lang'))->first() : Language::where('is_default', 1)->first();
        $be = $currentLang->basic_extended;
        $bs = $currentLang->basic_setting;

        $trackId = is_array($request) ? ($request['trackId'] ?? '') : $request->get('trackId');
        $status = is_array($request) ? ($request['status'] ?? '') : $request->get('status');
        $cancel_url = route('customer.appointment.zibal.cancel');

        // P1-5: Idempotency - lockForUpdate to prevent race conditions
        try {
            $transaction = DB::transaction(function () use ($trackId) {
                $t = Transaction::where('transaction_id', $trackId)
                    ->whereIn('gateway_id', UserPaymentGateway::whereKeyword('zibal')->pluck('id'))
                    ->lockForUpdate()
                    ->first();
                if (!$t) {
                    throw new \DomainException('TRANSACTION_NOT_FOUND');
                }
                if ($t->status !== 'pending') {
                    throw new \DomainException('ALREADY_PROCESSED:' . $t->status);
                }
                $t->update(['status' => 'processing']);
                return $t;
            });
        } catch (\DomainException $e) {
            $msg = $e->getMessage();
            if ($msg === 'TRANSACTION_NOT_FOUND') {
                Log::channel('payment')->warning('Zibal callback: transaction not found', ['trackId' => $trackId]);
                return redirect($cancel_url)->with('error', 'کد مرجع پرداخت معتبر نیست');
            }
            Log::channel('payment')->info('Zibal callback: duplicate/already processed', ['trackId' => $trackId, 'state' => $msg]);
            return redirect($cancel_url)->with('warning', 'این تراکنش قبلاً پردازش شده است.');
        }

        // The provider called back outside any profile URL, so the constructor
        // could not resolve the vendor. Load the credentials from the row that
        // created this transaction, or the verify call goes out keyless.
        $this->loadGatewayConfig(UserPaymentGateway::find($transaction->gateway_id));

        // Check if payment was successful on Zibal side
        if ($status != 1) {
            $transaction->update(['status' => 'failed']);
            return redirect($cancel_url)->with('error', 'پرداخت توسط کاربر لغو شد یا ناموفق بود');
        }

        // Verify payment with Zibal API - always use production URL
        $api_url = 'https://gateway.zibal.ir/v1/verify';

        $payload = [
            'merchant' => $this->sandbox_mode == 1 ? 'zibal' : $this->merchant_id,
            'trackId' => $trackId,
        ];

        try {
            $response = Http::timeout(30)->post($api_url, $payload);
            $result = $response->json();

            // P1-4: Amount mismatch guard
            $amountOk = !isset($result['amount']) || (int) $result['amount'] === (int) $transaction->amount;

            // Code 100 = Success, 201 = Already verified
            if (isset($result['result']) && in_array($result['result'], [100, 201]) && $amountOk) {
                $ref_id = $result['refNumber'] ?? '';
                $paymentFor = Session::get('paymentFor');

                // The buyer came back without the session this payment
                // started in (a server-to-server POST carries no cookie,
                // and so do other devices, cleared cookies and expiry).
                // The money is real at this point; delivering nothing
                // silently is what this guard prevents.
                if ($this->checkoutPayloadLost($requestData, $paymentFor)) {
                    return $this->lostCheckout($transaction, 'Zibal', $paymentFor);
                }
                $package = Package::find($requestData['package_id']);
                $transaction_id = UserPermissionHelper::uniqidReal(8);
                $transaction_details = json_encode([
                    'trackId' => $trackId,
                    'ref_id' => $ref_id,
                    'code' => $result['result']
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
                    $file_name = $this->makeInvoice($requestData, 'membership', $user, $password, $amount, 'Zibal', $requestData['phone'], $be->base_currency_symbol_position, $be->base_currency_symbol, $be->base_currency_text, $transaction_id, $package->title);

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
                    Session::forget('zibal_track_id');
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
                    Session::forget('zibal_track_id');
                    return redirect()->route('success.page');
                }
            } else {
                $transaction->update(['status' => 'failed']);
                $error_message = !$amountOk
                    ? 'مبلغ تایید شده با سفارش هم‌خوانی ندارد.'
                    : ($result['message'] ?? 'خطا در تایید پرداخت');
                Log::channel('payment')->warning('Zibal verify failed (vendor)', [
                    'trackId' => $trackId,
                    'result' => $result['result'] ?? null,
                    'expected_amount' => $transaction->amount,
                    'received_amount' => $result['amount'] ?? null,
                ]);
                return redirect($cancel_url)->with('error', $error_message);
            }
        } catch (\Exception $e) {
            $transaction->update(['status' => 'failed']);
            Log::channel('payment')->error('Zibal verify error (vendor)', ['trackId' => $trackId, 'error' => $e->getMessage()]);
            return redirect($cancel_url)->with('error', 'خطا در تایید پرداخت.');
        }

        return redirect($cancel_url);
    }

    public function cancelPayment()
    {
        $requestData = Session::get('request');
        $paymentFor = Session::get('paymentFor');
        $trackId = Session::get('zibal_track_id');

        session()->flash('warning', __('cancel_payment'));
        Session::forget('zibal_track_id');

        // Update transaction status if trackId exists
        if ($trackId) {
            $transaction = Transaction::where('transaction_id', $trackId)
                ->whereIn('gateway_id', UserPaymentGateway::whereKeyword('zibal')->pluck('id'))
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
     */
    public function refund($trackId, $amount = null, $reason = 'Refund requested')
    {
        $api_url = 'https://gateway.zibal.ir/v1/refund';

        $gateway = UserPaymentGateway::whereKeyword('zibal')->where('user_id', getUser()->id)->first();
        $gatewayInfo = json_decode($gateway->information, true);
        $apiKey = $gatewayInfo['api_key'] ?? '';
        $sandbox = $gatewayInfo['sandbox_status'] ?? 0;

        if (!$apiKey) {
            return [
                'success' => false,
                'message' => 'درگاه Zibal تنظیم نشده است.',
            ];
        }

        $payload = [
            'merchant' => $this->merchant_id,
            'trackId' => $trackId,
        ];

        if ($amount !== null) {
            $payload['amount'] = $amount;
        }

        try {
            $response = Http::timeout(30)->post($api_url, $payload);
            $result = $response->json();

            if (isset($result['result']) && $result['result'] == 100) {
                return [
                    'success' => true,
                    'message' => 'بازپرداخت با موفقیت انجام شد.',
                    'ref_id' => $result['refNumber'] ?? null,
                ];
            } else {
                $error_message = $result['message'] ?? 'خطا در بازپرداخت';
                return [
                    'success' => false,
                    'message' => $error_message,
                ];
            }
        } catch (\Exception $e) {
            Log::channel('payment')->error('Zibal refund error (vendor)', [
                'trackId' => $trackId,
                'error' => $e->getMessage(),
            ]);
            return [
                'success' => false,
                'message' => 'خطا در بازپرداخت. لطفاً مجدداً تلاش کنید.',
            ];
        }
    }

    /**
     * Void a payment
     */
    public function void($trackId)
    {
        return $this->refund($trackId, null, 'Payment voided');
    }
}
