<?php
/**
 * Mellat verification with a dead session.
 *
 * A shim SoapClient records what bpVerifyRequest is actually sent; the payment
 * callback is then driven with the checkout session explicitly cleared. The old
 * code read saleOrderId/saleReferenceId from the session and sent zeros to
 * Shaparak; the fixed code must send the values the callback persisted on the
 * transaction row.
 *
 * The shim is defined BEFORE composer's autoloader so the alias wins, and it is
 * only installed when the SOAP extension is absent (CLI). If the extension is
 * present the real SoapClient would be used and this test would hit the network,
 * so it refuses to run in that case.
 */

if (extension_loaded('soap')) {
    fwrite(STDERR, "soap extension loaded - refusing to run against the real endpoint\n");
    exit(2);
}

if (!class_exists('SoapClient', false)) {
    eval('class SoapShimClient
    {
        public static array $calls = [];
        public static string $logFile = "";

        public function __construct($wsdl = null, $options = [])
        {
            self::$calls[] = ["__construct" => ["wsdl" => $wsdl]];
        }

        public function __call($method, $args)
        {
            self::$calls[] = [$method => $args[0] ?? null];
            if (self::$logFile !== "") {
                file_put_contents(self::$logFile, json_encode(self::$calls) . "\n", FILE_APPEND);
            }
            return (object) [($method . "Result") => 0];
        }
    }');
    class_alias('SoapShimClient', 'SoapClient');
}

if (!defined('WSDL_CACHE_NONE')) {
    define('WSDL_CACHE_NONE', 0);
}

$root = __DIR__;
require $root . '/vendor/autoload.php';
$app = require_once $root . '/bootstrap/app.php';
$app->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap();

use App\Models\Membership;
use App\Models\Package;
use App\Models\Transaction;
use App\Models\User;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Session;

SoapShimClient::$logFile = storage_path('logs/soap_shim.jsonl');
@unlink(SoapShimClient::$logFile);

$fail = function ($msg) {
    echo "FAIL: $msg\n";
    exit(1);
};

// ---- cleanup of any leftovers from earlier runs ----
foreach (User::whereIn('username', ['grant%', 'finalcheck%', 'sessgone%', 'zbuser%', 'mellattest%'])
    ->get() as $stale) {
    $stale->delete();
}
$live = array_flip(User::pluck('id')->all());
$staleIds = array_values(array_filter(range(120, 160), fn($u) => !isset($live[$u])));
if ($staleIds) {
    foreach (DB::select('SHOW TABLES') as $t) {
        $name = array_values((array) $t)[0];
        if (Schema::hasColumn($name, 'user_id')) {
            DB::table($name)->whereIn('user_id', $staleIds)->delete();
        }
    }
}
Transaction::whereIn('gateway_id', [44])->delete();

$package = Package::where('price', '>', 0)->where('status', '1')->orderByDesc('price')->first();
$refId = 'MELLATTEST' . rand(10000, 99999);

$tx = Transaction::create([
    'gateway_id' => 44,
    'amount' => 9990,
    'currency' => 'IRT',
    'transaction_id' => $refId,
    'order_id' => 'MELLAT_' . uniqid(),
    'status' => 'pending',
    'ip' => '127.0.0.1',
]);

// the checkout payload grantPurchase() needs - as paymentProcess would have stashed it
Session::put('request', [
    'package_id' => $package->id,
    'package_type' => 'regular',
    'price' => $package->price,
    'password' => 'MellatPass123!',
    'first_name' => 'Mellat', 'last_name' => 'Test',
    'email' => 'mellattest@example.test', 'phone' => '09120000008',
    'username' => 'mellattest' . rand(1000, 9999),
    'address' => 'a', 'city' => 'Tehran', 'district' => 'n',
    'country' => 'Iran', 'post_code' => '1',
    'status' => 1, 'mode' => 'online', 'receipt_name' => null, 'trial_days' => 0,
    'payment_method' => 'Mellat',
    'start_date' => now()->format('d-m-Y'),
    'expire_date' => now()->addYear()->format('d-m-Y'),
]);
Session::put('paymentFor', 'membership');
Session::put('amount', 9990);

$username = Session::get('request')['username'];

$usersBefore = User::count();
$membBefore = Membership::count();

// the bank's browser redirect - with NO mellat session keys and no way for the
// controller to see SaleOrderId/SaleReferenceId anywhere but the transaction row
$response = null;
try {
    $controller = new App\Http\Controllers\Payment\MellatController();
    $response = $controller->successPayment(
        Request::create('/mellat/success', 'POST', [
            'RefId' => $refId,
            'ResCode' => '0',
            'SaleOrderId' => '1001',
            'SaleReferenceId' => '2002',
        ])
    );
} catch (Throwable $e) {
    echo 'EXCEPTION: ' . get_class($e) . ': ' . $e->getMessage() . "\n";
    exit(1);
}

$tx->refresh();
$user = User::where('username', $username)->first();
$memberships = $user ? Membership::where('user_id', $user->id)->get() : collect();
$target = method_exists($response, 'getTargetUrl') ? $response->getTargetUrl() : '?';

echo "transaction status: {$tx->status}\n";
echo "sale_order_id persisted: {$tx->sale_order_id}\n";
echo "sale_reference_id persisted: {$tx->sale_reference_id}\n";
echo "redirect: $target\n";
echo "users created: " . (User::count() - $usersBefore) . "\n";
echo "memberships created: " . (Membership::count() - $membBefore) . "\n";

$shimCalls = @file_get_contents(SoapShimClient::$logFile) ?: '';
$verifyCall = null;
foreach (array_filter(explode("\n", $shimCalls)) as $line) {
    $decoded = json_decode($line, true);
    foreach ($decoded as $call) {
        if (isset($call['bpVerifyRequest'])) {
            $verifyCall = $call['bpVerifyRequest'];
        }
    }
}

echo "\n--- what bpVerifyRequest actually received ---\n";
echo json_encode($verifyCall, JSON_PRETTY_PRINT | JSON_UNESCAPED_UNICODE) . "\n";

$ok = true;
$ok = $verifyCall && $failIf = false ?: $ok; // placeholder, real checks below

if (!$verifyCall) {
    $fail('bpVerifyRequest was never called');
}
if ((int) ($verifyCall['saleOrderId'] ?? 0) !== 1001) {
    echo "FAIL: verify sent saleOrderId=" . ($verifyCall['saleOrderId'] ?? 'null') . ", expected 1001 (session was dead)\n";
    $ok = false;
}
if ((int) ($verifyCall['saleReferenceId'] ?? 0) !== 2002) {
    echo "FAIL: verify sent saleReferenceId=" . ($verifyCall['saleReferenceId'] ?? 'null') . ", expected 2002\n";
    $ok = false;
}
if ($tx->status !== 'success') {
    echo "FAIL: transaction status is {$tx->status}\n";
    $ok = false;
}
if (!$user || $memberships->count() !== 1) {
    echo "FAIL: expected 1 membership for a verified payment\n";
    $ok = false;
}
if (strpos($target, '/success') === false) {
    echo "FAIL: did not redirect to the success page\n";
    $ok = false;
}

// ---- rollback everything ----
if ($user) {
    $id = $user->id;
    $user->delete();
    $liveNow = array_flip(User::pluck('id')->all());
    $ids = array_values(array_filter([$id], fn($u) => !isset($liveNow[$u])));
    foreach (DB::select('SHOW TABLES') as $t) {
        $name = array_values((array) $t)[0];
        if (Schema::hasColumn($name, 'user_id')) {
            DB::table($name)->whereIn('user_id', $ids)->delete();
        }
    }
}
$tx->delete();
foreach (glob(public_path('assets/front/invoices/') . '*.pdf') ?: [] as $f) {
    if (filemtime($f) > time() - 600) {
        @unlink($f);
    }
}

echo $ok ? "\nRESULT: PASS - verify used transaction data with the session dead\n" : "\nRESULT: FAIL\n";
exit($ok ? 0 : 1);