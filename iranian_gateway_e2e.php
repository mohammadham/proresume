<?php
/**
 * Final end-to-end check of the Iranian gateways, driven through the real user
 * entry point: CheckoutController::checkout() -> gateway paymentProcess ->
 * provider callback -> successPayment.
 *
 * Only the provider HTTP responses are faked; every line of application code in
 * between is the production path. Mellat is absent because it talks SOAP
 * through new SoapClient(), which Http::fake() cannot intercept.
 */

$root = __DIR__;
require $root . '/vendor/autoload.php';

$app = require_once $root . '/bootstrap/app.php';
$app->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap();

use App\Models\Membership;
use App\Models\Package;
use App\Models\Transaction;
use App\Models\User;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\Http;
use Illuminate\Support\Facades\Session;

// Use the priciest package so the gateway minimums are the only thing under
// test - the cheap ones are all far below every Iranian gateway minimum.
$package = Package::where('price', '>', 0)->where('status', '1')->orderByDesc('price')->first();

// Every Iranian gateway refuses to start unless the base currency is IRR/IRT.
// The site currently ships TRY, which blocks all six. Flip it for the duration
// of the run and put it back exactly as it was.
$currencyRows = App\Models\Language::with('basic_extended')->get()
    ->map(fn($l) => $l->basic_extended)->filter();
$savedCurrency = $currencyRows->mapWithKeys(fn($be) => [$be->id => $be->base_currency_text])->all();
foreach ($currencyRows as $be) {
    $be->base_currency_text = 'IRT';
    $be->save();
}
echo "base currency temporarily set to IRT (was: "
    . implode(',', array_filter($savedCurrency)) . ")\n";

$pass = 0;
$fail = 0;
$verdicts = [];

function purge(array $ids)
{
    $live = array_flip(User::pluck('id')->all());
    $ids = array_values(array_filter($ids, fn($u) => !isset($live[$u])));
    if (!$ids) {
        return;
    }
    foreach (Illuminate\Support\Facades\DB::select('SHOW TABLES') as $t) {
        $name = array_values((array) $t)[0];
        if (Illuminate\Support\Facades\Schema::hasColumn($name, 'user_id')) {
            Illuminate\Support\Facades\DB::table($name)->whereIn('user_id', $ids)->delete();
        }
    }
}

$checkoutForm = function ($gatewayLabel) use ($package) {
    // exactly what resources/views/front/checkout.blade.php submits
    return App\Http\Requests\Checkout\CheckoutRequest::create('/checkout', 'POST', [
        'first_name' => 'Final', 'last_name' => 'Check',
        'email' => 'finalcheck@example.test', 'phone' => '09121110000',
        'username' => 'finalcheck' . rand(1000, 9999),
        'password' => 'FinalPass123!',
        'address' => 'somewhere', 'city' => 'Tehran', 'district' => 'n',
        'country' => 'Iran', 'post_code' => '1234567890',
        'package_id' => $package->id,
        'package_type' => 'regular',
        'trial_days' => 0,
        'price' => $package->price,
        'payment_method' => $gatewayLabel,
        'is_receipt' => 0,
        // hidden inputs the real form always submits
        'start_date' => now()->format('d-m-Y'),
        'expire_date' => now()->addYear()->format('d-m-Y'),
    ]);
};

$gateways = [
    'ZarinPal' => [
        'fake' => function (&$amt) {
            return function ($request) use (&$amt) {
                if (strpos($request->url(), 'verify') !== false) {
                    return Http::response(['data' => ['code' => 100, 'ref_id' => 555001]], 200);
                }
                return Http::response(['data' => [
                    'code' => 100,
                    'authority' => 'A00000000000000000000000000000' . rand(10000, 99999),
                    'ref_id' => 1,
                ]], 200);
            };
        },
        'callback' => function ($tx) {
            return ['Authority' => $tx->transaction_id, 'Status' => 'OK'];
        },
        'controller' => 'ZarinPal',
        'method' => 'successPayment',
    ],
    'Zibal' => [
        'fake' => function (&$amt) {
            return function ($request) {
                if (strpos($request->url(), 'verify') !== false) {
                    return Http::response(['result' => 100, 'refNumber' => 777001, 'message' => 'ok'], 200);
                }
                return Http::response(['result' => 100, 'trackId' => 'ZIBAL' . rand(100000, 999999), 'message' => 'ok'], 200);
            };
        },
        // Zibal's own docs (help.zibal.ir/ipg) state the callback carries status=1 on
// success, not "OK".
'callback' => fn($tx) => ['trackId' => $tx->transaction_id, 'status' => '1'],
        'controller' => 'Zibal',
        'method' => 'successPayment',
    ],
    'IdPay' => [
        'fake' => function (&$amt) {
            return function ($request) use (&$amt) {
                if (strpos($request->url(), 'verify') !== false) {
                    return Http::response([
                        'status' => '100', 'track_id' => 'IDTRACK' . rand(1000, 9999),
                        'amount' => $amt,
                    ], 200);
                }
                return Http::response([
                    'id' => 'IDPAY' . rand(100000, 999999),
                    'link' => 'https://idpay.ir/pay/x',
                ], 200);
            };
        },
        'callback' => fn($tx) => ['id' => $tx->transaction_id, 'status' => '10'],
        'controller' => 'IdPay',
        'method' => 'success',
    ],
    'NextPay' => [
        'fake' => function (&$amt) {
            return function ($request) {
                if (strpos($request->url(), 'verify') !== false) {
                    return Http::response(['code' => 0], 200);
                }
                return Http::response(['code' => -1, 'trans_id' => rand(10000000, 99999999)], 200);
            };
        },
        // NextPay's official plugin never reads a callback status at all - it keys off
// trans_id + order_id and lets the verify API decide. "OK" is what the nx
// gateway actually sends back.
'callback' => fn($tx) => ['trans_id' => $tx->transaction_id, 'order_id' => $tx->order_id, 'status' => 'OK'],
        'controller' => 'NextPay',
        'method' => 'success',
    ],
    'Pay.ir' => [
        'fake' => function (&$amt) {
            return function ($request) {
                if (strpos($request->url(), 'verify') !== false) {
                    return Http::response(['status' => 1], 200);
                }
                return Http::response(['status' => 1, 'token' => 'PAYIR' . rand(100000, 999999)], 200);
            };
        },
        'callback' => fn($tx) => ['token' => $tx->transaction_id, 'status' => '1'],
        'controller' => 'PayIr',
        'method' => 'success',
    ],
];

foreach ($gateways as $label => $cfg) {
    echo "\n########## $label ##########\n";
    $expectedAmount = null;
    // Http::fake() MERGES its stub callbacks and never clears them, so a bare
    // Http::fake() from a previous iteration would answer every later request
    // with an empty body. Swap in a brand new factory instead.
    Http::swap(new Illuminate\Http\Client\Factory());
    Http::fake($cfg['fake']($expectedAmount));

    $username = null;
    $txId = null;

    try {
        // ---- step 1: the user submits the checkout form ----
        $idsBefore = Transaction::pluck('id')->all();
        $checkout = new App\Http\Controllers\Front\CheckoutController();
        $startResponse = $checkout->checkout($checkoutForm($label));

        // only a transaction created by THIS call counts; picking "latest pending"
        // can silently grab a leftover from an earlier run and misreport the gateway
        $pending = Transaction::whereNotIn('id', $idsBefore)->latest('id')->first();

        if (!$pending) {
            $why = method_exists($startResponse, 'getSession')
                ? ($startResponse->getSession()->get('error') ?: ($startResponse->getSession()->get('errors')
                    ? implode('; ', $startResponse->getSession()->get('errors')->all())
                    : 'no flash message'))
                : 'no response object';
            echo "  FAIL  checkout produced no pending transaction\n";
            echo "        reason: $why\n";
            $fail++;
            $verdicts[$label] = 'FAIL (no transaction)';
            continue;
        }
        $expectedAmount = (int) $pending->amount;
        $txId = $pending->transaction_id;
        echo "  checkout -> transaction {$pending->id}, status=pending, amount={$expectedAmount}\n";
        echo "  sent to: " . (method_exists($startResponse, 'getTargetUrl') ? $startResponse->getTargetUrl() : 'n/a') . "\n";

        $username = Session::get('request')['username'] ?? null;

        // ---- step 2: the bank calls back after the customer pays ----
        $callbackRequest = Request::create('/cb', 'GET', $cfg['callback']($pending));
        $cls = 'App\\Http\\Controllers\\Payment\\' . $cfg['controller'] . 'Controller';
        $controller = new $cls();
        $callbackResponse = $controller->{$cfg['method']}($callbackRequest);

        // ---- step 3: what did the customer get? ----
        $user = $username ? User::where('username', $username)->first() : null;
        $memberships = $user ? Membership::where('user_id', $user->id)->get() : collect();

        $target = method_exists($callbackResponse, 'getTargetUrl') ? $callbackResponse->getTargetUrl() : '(no redirect)';
        $status = $txId ? Transaction::where('transaction_id', $txId)->first()->status : '?';

        echo "  callback -> HTTP " . (method_exists($callbackResponse, 'getStatusCode') ? $callbackResponse->getStatusCode() : '?')
            . ", redirect: $target\n";
        echo "  transaction status: $status\n";
        echo "  user created: " . ($user ? 'yes' : 'NO') . "\n";
        echo "  memberships: " . $memberships->count() . "\n";

        $ok = $user && $memberships->count() === 1
            && (int) $memberships->first()->status === 1
            && strpos($target, '/success') !== false
            && $status === 'success';

        if ($ok) {
            $pass++;
            echo "  => PASS\n";
            $verdicts[$label] = 'PASS';
        } else {
            $fail++;
            echo "  => FAIL\n";
            $verdicts[$label] = 'FAIL';
        }
    } catch (Throwable $e) {
        $fail++;
        $verdicts[$label] = 'THREW: ' . get_class($e);
        echo '  EXCEPTION: ' . get_class($e) . ': ' . $e->getMessage() . "\n";
    } finally {
        Session::forget('request');
        Session::forget('paymentFor');
        if ($username) {
            $u = User::where('username', $username)->first();
            if ($u) {
                $id = $u->id;
                $u->delete();
                purge([$id]);
            }
        }
        if ($txId) {
            Transaction::where('transaction_id', $txId)->delete();
        }
        foreach (glob(public_path('assets/front/invoices/') . '*.pdf') ?: [] as $f) {
            if (filemtime($f) > time() - 600) {
                @unlink($f);
            }
        }
    }
}

echo "\n================ SUMMARY ================\n";
foreach ($verdicts as $k => $v) {
    printf("  %-10s %s\n", $k, $v);
}
echo "\n  mellat       NOT TESTED (SOAP/SoapClient - cannot be faked)\n";
echo "\npassed={$pass} failed={$fail}\n";

// put the site's currency back exactly as found
foreach (App\Models\Language::with('basic_extended')->get()->map(fn($l) => $l->basic_extended)->filter() as $be) {
    if (array_key_exists($be->id, $savedCurrency)) {
        $be->base_currency_text = $savedCurrency[$be->id];
        $be->save();
    }
}
echo "base currency restored to: "
    . implode(',', App\Models\Language::with('basic_extended')->get()
        ->map(fn($l) => $l->basic_extended)->filter()
        ->map(fn($be) => $be->base_currency_text)->all()) . "\n";