<?php
/**
 * End-to-end check for the GrantsPurchase trait.
 * Simulates a verified IDPay/NextPay/Pay.ir callback against the real database:
 * the customer must end up with a user, a membership, an invoice and a redirect.
 * Everything it creates is removed again on the way out.
 */

$root = __DIR__;
require $root . '/vendor/autoload.php';

$app = require_once $root . '/bootstrap/app.php';
$kernel = $app->make(Illuminate\Contracts\Console\Kernel::class);
$kernel->bootstrap();

use App\Models\Language;
use App\Models\Membership;
use App\Models\Package;
use App\Models\Transaction;
use App\Models\User;
use Illuminate\Support\Facades\Session;

$fail = function ($msg) {
    echo "FAIL: $msg\n";
    exit(1);
};

$lang = Language::where('is_default', 1)->first() ?: Language::first();
$be = $lang->basic_extended;
$bs = $lang->basic_setting;

// A paid package, not a free one. packages.is_trial only means "this plan offers a
// trial"; whether this checkout is a trial is decided by the payload below.
$package = Package::where('price', '>', 0)
    ->where('status', '1')
    ->orderBy('price')
    ->first();
if (!$package) {
    $fail('no paid package available to test with');
}
echo "using package: id={$package->id} {$package->title} price={$package->price}\n";

$stamp = 'granttest' . substr(md5((string) microtime(true)), 0, 8);
$username = $stamp;
$email = $stamp . '@example.test';

$requestData = [
    'first_name' => 'Grant',
    'last_name' => 'Test',
    'email' => $email,
    'phone' => '09120000000',
    'username' => $username,
    'address' => 'test address',
    'city' => 'Tehran',
    'district' => 'District',
    'country' => 'Iran',
    'post_code' => '1234567890',
    'status' => 1,
    'mode' => 'online',
    'receipt_name' => null,
    'package_id' => $package->id,
    'package_type' => 'regular',
    'trial_days' => 0,
    'price' => $package->price,
    'payment_method' => 'idpay',
    'start_date' => now()->format('Y-m-d H:i:s'),
    'expire_date' => now()->addYear()->format('Y-m-d H:i:s'),
    'password' => 'TestPass123!',
];

$transaction = Transaction::create([
    'user_id' => null,
    'gateway_id' => 0,
    'amount' => $package->price,
    'currency' => $be->base_currency_text ?: 'USD',
    'transaction_id' => strtoupper($stamp),
    'order_id' => $stamp,
    'sale_order_id' => null,
    'sale_reference_id' => null,
    'tracking_code' => $stamp,
    'status' => 'success',
    'ip' => '127.0.0.1',
    'payment_url' => null,
    'payload' => null,
]);

Session::put('paymentFor', 'membership');

$user = null;
$invoice = null;

// A previous run that blew up mid-cleanup can leave rows behind; drop them first
// so this check is safe to re-run.
foreach (User::where('username', 'like', 'granttest%')->get() as $stale) {
        echo "purged stale test user {$stale->id}\n";
        $stale->delete();
    }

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

$invoicesBefore = glob(public_path('assets/front/invoices/') . '*.pdf') ?: [];

try {
    // Snapshot the invoice directory first so we assert on the file this run
    // produced, not on a leftover from an earlier one.
    $invoiceDir = public_path('assets/front/invoices/');
    $before = is_dir($invoiceDir) ? glob($invoiceDir . '*.pdf') : [];
    $stampBefore = array_flip($before);

    $controller = new class extends App\Http\Controllers\Controller {
        use App\Http\Controllers\Payment\Concerns\GrantsPurchase;

        public function run(array $requestData, Transaction $transaction, string $gateway, $be, $bs)
        {
            return $this->grantPurchase($requestData, $transaction, $gateway, $be, $bs);
        }
    };

    $response = $controller->run($requestData, $transaction, 'IDPay', $be, $bs);

    $user = User::where('username', $username)->first();
    if (!$user) {
        $fail('no user was created for a verified payment');
    }
    echo "user created: id={$user->id} username={$user->username}\n";

    $memberships = Membership::where('user_id', $user->id)->get();
    if ($memberships->count() !== 1) {
        $fail('expected exactly 1 membership, got ' . $memberships->count());
    }
    $m = $memberships->first();
    echo "memberships granted: {$memberships->count()}\n";
    echo "  package_id={$m->package_id} price={$m->price} status={$m->status} is_trial={$m->is_trial}\n";
    echo "  start={$m->start_date} expire={$m->expire_date}\n";

    if ((int) $m->status !== 1) {
        $fail('membership is not active');
    }
    if ((float) $m->price <= 0) {
        $fail('membership price is zero, the payment was not carried over');
    }
    if ((int) $m->is_trial !== 0) {
        $fail('a paid package was recorded as a trial');
    }

    if (Session::has('paymentFor')) {
        $fail('paymentFor was left in the session, the next checkout would reuse it');
    }
    if (Session::has('request')) {
        $fail('request payload was left in the session');
    }
    echo "session cleaned: ok\n";

    $target = $response->getTargetUrl();
    echo "redirect: {$target}\n";
    if (strpos($target, '/success') === false) {
        $fail('did not redirect to the success page');
    }

    $after = glob($invoiceDir . '*.pdf') ?: [];
    $fresh = array_values(array_filter($after, function ($f) use ($stampBefore) {
        return !isset($stampBefore[$f]);
    }));
    if (count($fresh) !== 1) {
        $fail('expected exactly 1 new invoice PDF, got ' . count($fresh));
    }
    $invoice = $fresh[0];
    echo 'invoice: ' . basename($invoice) . ' (' . filesize($invoice) . " bytes)\n";
    if (filesize($invoice) < 500) {
        $fail('invoice PDF is suspiciously small');
    }

    echo "RESULT: PASS\n";
} catch (Throwable $e) {
    echo 'EXCEPTION: ' . get_class($e) . ': ' . $e->getMessage() . "\n";
    echo $e->getTraceAsString() . "\n";
    exit(1);
} finally {
    if ($user) {
        $id = $user->id;
        $user->delete();
        // purge after the delete: purgeUserRows deliberately skips ids that
        // still have a users row, so it would be a no-op beforehand.
        echo 'cleanup: ' . purgeUserRows([$id]) . " related rows removed\n";
        echo "cleanup: user {$id} removed\n";
    }
    $transaction->delete();
    echo "cleanup: transaction removed\n";
    foreach (glob(public_path('assets/front/invoices/') . '*.pdf') ?: [] as $f) {
        if (!in_array($f, $invoicesBefore, true)) {
            @unlink($f);
            echo 'cleanup: invoice ' . basename($f) . " removed\n";
        }
    }
    $leftover = User::where('username', 'like', 'granttest%')->count();
    echo "leftover test users: {$leftover}\n";
}
