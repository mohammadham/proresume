<?php
/**
 * What does a customer actually get when the bank confirms the payment but the
 * checkout session is gone (expired, cleared, different browser)?
 *
 * The provider is faked so verify() succeeds for real; everything after that is
 * the untouched production code path.
 */

$root = __DIR__;
require $root . '/vendor/autoload.php';

$app = require_once $root . '/bootstrap/app.php';
$app->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap();

use App\Models\Package;
use App\Models\Transaction;
use Illuminate\Http\Client\Factory as HttpFactory;
use Illuminate\Http\Client\Request as ClientRequest;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\Http;
use Illuminate\Support\Facades\Session;

$results = [];

function runCase(string $label, callable $driver)
{
    global $results;
    echo "\n===== $label =====\n";
    $outcome = $driver();
    $results[$label] = $outcome;
    foreach ($outcome as $k => $v) {
        echo "  $k: $v\n";
    }
}

$mkTx = function ($keyword, $gatewayId, $authority) {
    return Transaction::create([
        'gateway_id' => $gatewayId,
        'amount' => 1000,
        'currency' => 'IRR',
        'transaction_id' => $authority,
        'order_id' => strtoupper('ORD' . $authority),
        'tracking_code' => $authority,
        'status' => 'pending',
        'ip' => '127.0.0.1',
    ]);
};

$makeSessionPayload = function () {
    $package = Package::where('price', '>', 0)->where('status', '1')->orderBy('price')->first();
    return [
        'package_id' => $package->id,
        'package_type' => 'regular',
        'price' => $package->price,
        'password' => 'Secret123!',
        'first_name' => 'Sess', 'last_name' => 'Gone',
        'email' => 'sessgone@example.test', 'phone' => '09120000009',
        'username' => 'sessgoneuser', 'status' => 1, 'mode' => 'online',
        'receipt_name' => null, 'trial_days' => 0,
        // checkout.blade.php always submits these three, even when blank
        'address' => 'somewhere', 'district' => 'north', 'post_code' => '1234567890',
        'city' => 'Tehran', 'country' => 'Iran',
        'start_date' => now()->format('Y-m-d H:i:s'),
        'expire_date' => now()->addYear()->format('Y-m-d H:i:s'),
    ];
};

// A controller instance reads its credentials in the constructor, so build it
// while the gateway rows are in their normal state.
$controllers = [
    'zarinpal' => new App\Http\Controllers\Payment\ZarinPalController(),
    'zibal' => new App\Http\Controllers\Payment\ZibalController(),
];

try {
    runCase('ZarinPal: verify OK, session expired', function () use ($mkTx, $makeSessionPayload, $controllers) {
        $auth = 'PROOFTEST' . substr(md5((string) microtime(true)), 0, 6);
        $tx = $mkTx('zarinpal', 39, $auth);

        Http::fake([
            '*zarinpal.com/*' => Http::response([
                'data' => ['code' => 100, 'ref_id' => 555001, 'message' => 'Success'],
            ], 200),
        ]);

        Session::forget('request');
        Session::forget('paymentFor');

        $usersBefore = App\Models\User::count();
        $membBefore = App\Models\Membership::count();

        $response = $controllers['zarinpal']->successPayment(
            Request::create('/zarinpal/success', 'GET', ['Authority' => $auth, 'Status' => 'OK'])
        );

        $out = [
            'return type' => is_object($response) ? get_class($response) : gettype($response),
            'http status' => is_object($response) && method_exists($response, 'getStatusCode')
                ? $response->getStatusCode() : 'n/a',
            'body shown' => is_object($response) && method_exists($response, 'getContent')
                ? "'" . substr((string) $response->getContent(), 0, 60) . "'" : 'n/a',
            'users created' => App\Models\User::count() - $usersBefore,
            'memberships created' => App\Models\Membership::count() - $membBefore,
            'transaction status' => $tx->fresh()->status,
        ];

        Http::fake();
        $tx->delete();
        return $out;
    });

    runCase('Zibal: verify OK, session expired', function () use ($mkTx, $controllers) {
        $auth = 'A0000000000000000000000000000000000';
        $tx = $mkTx('zibal', 40, $auth);

        Http::fake([
            '*zibal.com/*' => Http::response([
                'result' => 100, 'refNumber' => 777001, 'trackId' => $auth,
                'amount' => 1000, 'message' => 'ok',
            ], 200),
        ]);

        Session::forget('request');
        Session::forget('paymentFor');

        $usersBefore = App\Models\User::count();
        $membBefore = App\Models\Membership::count();

        try {
            $response = $controllers['zibal']->successPayment(
                Request::create('/zibal/success', 'GET', ['trackId' => $auth, 'status' => 'OK'])
            );
            $out = [
                'return type' => is_object($response) ? get_class($response) : gettype($response),
                'http status' => is_object($response) && method_exists($response, 'getStatusCode')
                    ? $response->getStatusCode() : 'n/a',
                'body shown' => is_object($response) && method_exists($response, 'getContent')
                    ? "'" . substr((string) $response->getContent(), 0, 60) . "'" : 'n/a',
                'users created' => App\Models\User::count() - $usersBefore,
                'memberships created' => App\Models\Membership::count() - $membBefore,
                'transaction status' => $tx->fresh()->status,
            ];
        } catch (Throwable $e) {
            $out = [
                'return type' => 'THREW ' . get_class($e),
                'message' => $e->getMessage(),
                'users created' => App\Models\User::count() - $usersBefore,
                'memberships created' => App\Models\Membership::count() - $membBefore,
                'transaction status' => $tx->fresh()->status,
            ];
        }

        Http::fake();
        $tx->delete();
        return $out;
    });

    runCase('ZarinPal: session intact (control)', function () use ($mkTx, $makeSessionPayload, $controllers) {
        $auth = 'PROOFOK' . substr(md5((string) microtime(true)), 0, 6);
        $tx = $mkTx('zarinpal', 39, $auth);

        Http::fake([
            '*zarinpal.com/*' => Http::response([
                'data' => ['code' => 100, 'ref_id' => 555002, 'message' => 'Success'],
            ], 200),
        ]);

        Session::put('request', $makeSessionPayload());
        Session::put('paymentFor', 'membership');

        $usersBefore = App\Models\User::count();
        $membBefore = App\Models\Membership::count();

        try {
            $response = $controllers['zarinpal']->successPayment(
                Request::create('/zarinpal/success', 'GET', ['Authority' => $auth, 'Status' => 'OK'])
            );
            $out = [
                'return type' => is_object($response) ? get_class($response) : gettype($response),
                'http status' => is_object($response) && method_exists($response, 'getStatusCode')
                    ? $response->getStatusCode() : 'n/a',
                'redirects to' => is_object($response) && method_exists($response, 'getTargetUrl')
                    ? $response->getTargetUrl() : 'n/a',
                'users created' => App\Models\User::count() - $usersBefore,
                'memberships created' => App\Models\Membership::count() - $membBefore,
                'transaction status' => $tx->fresh()->status,
            ];
        } catch (Throwable $e) {
            $out = [
                'return type' => 'THREW ' . get_class($e),
                'message' => $e->getMessage(),
                'users created' => App\Models\User::count() - $usersBefore,
                'memberships created' => App\Models\Membership::count() - $membBefore,
                'transaction status' => $tx->fresh()->status,
            ];
        }

        Http::fake();
        Session::forget('request');
        Session::forget('paymentFor');

        // roll the control case back
        foreach (App\Models\User::where('username', 'sessgoneuser')->get() as $u) {
            App\Models\Membership::where('user_id', $u->id)->delete();
            $u->delete();
        }
        $tx->delete();
        return $out;
    });
} finally {
    $live = array_flip(App\Models\User::pluck('id')->all());
    $stale = array_values(array_filter(range(100, 200), fn($u) => !isset($live[$u])));
    if ($stale) {
        foreach (Illuminate\Support\Facades\DB::select('SHOW TABLES') as $t) {
            $name = array_values((array) $t)[0];
            if (Illuminate\Support\Facades\Schema::hasColumn($name, 'user_id')) {
                Illuminate\Support\Facades\DB::table($name)->whereIn('user_id', $stale)->delete();
            }
        }
    }
    echo "\ncleanup: leftover test users = "
        . App\Models\User::where('username', 'like', 'sessgone%')->count() . "\n";
    echo "cleanup: leftover proof transactions = "
        . Transaction::where('transaction_id', 'like', 'PROOF%')->count() . "\n";
}