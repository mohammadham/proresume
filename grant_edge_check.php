<?php
/**
 * Covers the branches of GrantsPurchase that the membership check does not:
 * the 'extend' path, and the three edges that must NOT create anything.
 * Creates a throwaway user and removes it (and everything hanging off it) after.
 */

$root = __DIR__;
require $root . '/vendor/autoload.php';

$app = require_once $root . '/bootstrap/app.php';
$app->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap();

use App\Models\Language;
use App\Models\Membership;
use App\Models\Package;
use App\Models\Transaction;
use App\Models\User;
use Illuminate\Support\Facades\Session;

$lang = Language::where('is_default', 1)->first() ?: Language::first();
$be = $lang->basic_extended;
$bs = $lang->basic_setting;

$package = Package::where('price', '>', 0)->where('status', '1')->orderBy('price')->first();

$pass = 0;
$failCount = 0;
function check($label, $ok, $detail = '') {
    global $pass, $failCount;
    if ($ok) {
        $pass++;
        echo "  PASS  $label" . ($detail ? " — $detail" : '') . "\n";
    } else {
        $failCount++;
        echo "  FAIL  $label" . ($detail ? " — $detail" : '') . "\n";
    }
}

$controller = new class extends App\Http\Controllers\Controller {
    use App\Http\Controllers\Payment\Concerns\GrantsPurchase;

    public function run(array $requestData, Transaction $transaction, string $gateway, $be, $bs)
    {
        return $this->grantPurchase($requestData, $transaction, $gateway, $be, $bs);
    }
};

$mktx = function () {
    static $n = 0;
    $n++;
    $code = 'grantedge' . $n . substr(md5((string) microtime(true)), 0, 6);
    return Transaction::create([
        'gateway_id' => 0,
        'amount' => 1,
        'currency' => 'IRR',
        'transaction_id' => strtoupper($code),
        'order_id' => $code,
        'tracking_code' => $code,
        'status' => 'success',
        'ip' => '127.0.0.1',
    ]);
};

// Wipe every user-scoped table, not just the handful this flow touches
// directly - checkout also writes user_days, user_email_templates and
// user_payment_gateways, and a partial purge leaves orphans behind.
function purgeUserRows(array $ids)
{
    $live = array_flip(\App\Models\User::pluck('id')->all());
    $ids = array_values(array_filter($ids, fn($u) => !isset($live[$u])));
    if (!$ids) {
        return 0;
    }
    $n = 0;
    foreach (\Illuminate\Support\Facades\DB::select('SHOW TABLES') as $t) {
        $name = array_values((array) $t)[0];
        if (\Illuminate\Support\Facades\Schema::hasColumn($name, 'user_id')) {
            $n += \Illuminate\Support\Facades\DB::table($name)->whereIn('user_id', $ids)->delete();
        }
    }
    return $n;
}

$madeTx = [];
$owner = null;

$invoiceDir = public_path('assets/front/invoices/');
$invoicesBefore = is_dir($invoiceDir) ? glob($invoiceDir . '*.pdf') : [];

try {
    // ---------- 1. extend path ----------
    echo "\n[extend path]\n";
    $owner = User::create([
        'first_name' => 'Edge', 'last_name' => 'Tester',
        'email' => 'grantedge@example.test', 'phone' => '09120000001',
        'username' => 'grantedgeuser', 'password' => bcrypt('EdgePass123!'),
        'status' => 1, 'address' => 'a', 'city' => 'c', 'state' => 's',
        'country' => 'i', 'zip_code' => '1', 'verification_link' => 'x',
    ]);

    // an active membership that is about to expire, to prove it gets extended
    Membership::create([
        'price' => 5, 'currency' => 'IRR', 'currency_symbol' => '$',
        'payment_method' => 'idpay', 'transaction_id' => 'seed', 'status' => 1,
        'receipt' => null, 'transaction_details' => 'seed', 'settings' => '{}',
        'package_id' => $package->id, 'user_id' => $owner->id,
        'start_date' => now()->subDays(335)->toDateTimeString(),
        'expire_date' => now()->addDays(30)->toDateTimeString(),
        'is_trial' => 0, 'trial_days' => 0,
    ]);
    $beforeExpire = Membership::where('user_id', $owner->id)->orderBy('id', 'DESC')->first()->expire_date;

    $tx = $mktx();
    $madeTx[] = $tx;
    Session::put('paymentFor', 'extend');
    Session::put('request', ['x' => 1]);

    $payload = [
        'user_id' => $owner->id,
        'package_id' => $package->id,
        'package_type' => 'regular',
        'price' => $package->price,
        'payment_method' => 'idpay',
        'status' => 1,
        'mode' => 'online',
        'receipt_name' => null,
        'start_date' => now()->toDateTimeString(),
        'expire_date' => now()->addDays(30)->addYear()->toDateTimeString(),
    ];
    $resp = $controller->run($payload, $tx, 'NextPay', $be, $bs);

    $rows = Membership::where('user_id', $owner->id)->get();
    check('extend creates a second membership', $rows->count() === 2, "count={$rows->count()}");

    $newest = Membership::where('user_id', $owner->id)->orderBy('id', 'DESC')->first();
    check('extend row is active', (int) $newest->status === 1, "status={$newest->status}");
    check('extend row is not a trial', (int) $newest->is_trial === 0, "is_trial={$newest->is_trial}");
    check(
        'new expiry is later than the old one',
        Carbon\Carbon::parse($newest->expire_date)->gt(Carbon\Carbon::parse($beforeExpire)),
        "old={$beforeExpire} new={$newest->expire_date}"
    );
    check('extends the existing user', $newest->user_id === $owner->id);
    check('redirects to success', strpos($resp->getTargetUrl(), '/success') !== false, $resp->getTargetUrl());
    check('clears paymentFor', !Session::has('paymentFor'));

    // ---------- 2. edge: no checkout payload in session ----------
    echo "\n[edge: empty session payload]\n";
    $tx = $mktx();
    $madeTx[] = $tx;
    Session::put('paymentFor', 'membership');
    $before = Membership::count();
    $resp = $controller->run([], $tx, 'IDPay', $be, $bs);
    check('does not fatal on empty payload', true);
    check('redirects to pricing', strpos($resp->getTargetUrl(), '/pricing') !== false, $resp->getTargetUrl());
    check('carries an error message', $resp->getSession()->has('error'));
    check('creates no membership', Membership::count() === $before, "delta=" . (Membership::count() - $before));

    // ---------- 3. edge: package deleted between checkout and callback ----------
    echo "\n[edge: package no longer exists]\n";
    $tx = $mktx();
    $madeTx[] = $tx;
    Session::put('paymentFor', 'membership');
    $before = Membership::count();
    $resp = $controller->run(['package_id' => 987654321, 'price' => 10, 'password' => 'x'], $tx, 'Pay.ir', $be, $bs);
    check('redirects to pricing', strpos($resp->getTargetUrl(), '/pricing') !== false, $resp->getTargetUrl());
    check('carries an error message', $resp->getSession()->has('error'));
    check('creates no membership', Membership::count() === $before, "delta=" . (Membership::count() - $before));

    // ---------- 4. edge: paymentFor is neither membership nor extend ----------
    echo "\n[edge: unknown paymentFor]\n";
    $tx = $mktx();
    $madeTx[] = $tx;
    Session::put('paymentFor', 'something_else');
    $before = Membership::count();
    $resp = $controller->run([
        'package_id' => $package->id, 'price' => 10, 'password' => 'x',
        'first_name' => 'a', 'last_name' => 'b', 'email' => 'a@b.test',
        'phone' => '1', 'username' => 'nope', 'status' => 1, 'mode' => 'online',
        'receipt_name' => null, 'package_type' => 'regular', 'start_date' => now()->toDateTimeString(),
        'expire_date' => now()->addYear()->toDateTimeString(),
    ], $tx, 'IDPay', $be, $bs);
    check('redirects to pricing', strpos($resp->getTargetUrl(), '/pricing') !== false, $resp->getTargetUrl());
    check('carries an error message', $resp->getSession()->has('error'));
    check('creates no membership', Membership::count() === $before, "delta=" . (Membership::count() - $before));

    echo "\npassed={$pass} failed={$failCount}\n";
    echo $failCount === 0 ? "RESULT: PASS\n" : "RESULT: FAIL\n";
} catch (Throwable $e) {
    echo 'EXCEPTION: ' . get_class($e) . ': ' . $e->getMessage() . "\n";
    echo $e->getTraceAsString() . "\n";
    $failCount++;
    echo "RESULT: FAIL\n";
} finally {
    $stale = User::where('username', 'like', 'grantedge%')
        ->orWhere('email', 'like', 'grantedge%')
        ->get();
    $ids = $stale->pluck('id')->all();
    $names = $stale->pluck('username', 'id');
    foreach ($stale as $u) {
        $u->delete();
    }
    // purge after the deletes: purgeUserRows deliberately skips ids that still
    // have a users row, so it would be a no-op beforehand.
    $rows = purgeUserRows($ids);
    foreach ($names as $id => $name) {
        echo "cleanup: user {$id} ({$name}) removed\n";
    }
    echo "cleanup: {$rows} related rows removed\n";
    foreach (glob($invoiceDir . '*.pdf') ?: [] as $f) {
        if (!in_array($f, $invoicesBefore, true)) {
            @unlink($f);
            echo 'cleanup: invoice ' . basename($f) . " removed\n";
        }
    }
    foreach ($madeTx as $t) {
        $t->delete();
    }
    echo 'cleanup: ' . count($madeTx) . " transactions removed\n";
    echo 'leftover test users: ' . User::where('username', 'like', 'grantedge%')->count() . "\n";
    echo 'leftover test transactions: ' . Transaction::where('tracking_code', 'like', 'grantedge%')->count() . "\n";
}