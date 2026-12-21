<?php
/**
 * The six vendor callbacks must survive a checkout session that is simply not
 * there.
 *
 * They are reached at a top-level /<gateway>/notify URL, and IDPay, NextPay,
 * Pay.ir and Mellat are reached by a provider's server-to-server POST - which
 * carries no cookie. Other devices, cleared cookies and session expiry do the
 * same thing. In that state the provider has already verified and captured the
 * money, so the code after the verify call must never dereference $requestData:
 * it used to, which produced a warning on PHP 8, an ErrorException under
 * Laravel, a 500 with the row stuck at 'processing' (a state the idempotency
 * lock refuses forever), and nothing in the logs.
 *
 * Two halves to the guarantee:
 *   static  - every callback calls checkoutPayloadLost() before the first
 *             payload dereference, and the trait + all six ship in the bundle;
 *   runtime - the guard really does mark the row 'unfulfilled', log, and hand
 *             the buyer to support, and its truth table rejects a payload that
 *             cannot identify a purchase.
 *
 * Usage: php tests/vendor_lost_session_check.php
 * Exit code 0 = the invariant holds.
 */

$root = dirname(__DIR__);
$passes = 0;
$failures = 0;

function ok(string $m): void
{
    global $passes;
    $passes++;
    echo "PASS $m\n";
}

function bad(string $m): void
{
    global $failures;
    $failures++;
    echo "FAIL $m\n";
}

$gateways = ['ZarinPal', 'Zibal', 'IdPay', 'NextPay', 'PayIr', 'Mellat'];
$traitRel = 'app/Http/Controllers/User/Payment/Concerns/HandlesLostCheckout.php';

echo "== the guard runs before the payload is touched ==\n";
$sources = [];
foreach ($gateways as $g) {
    $rel = "app/Http/Controllers/User/Payment/{$g}Controller.php";
    $src = (string) file_get_contents("$root/$rel");
    $sources[$g] = $src;

    $guard = strpos($src, 'checkoutPayloadLost($requestData, $paymentFor)');
    $guard !== false
        ? ok("$g calls the guard")
        : bad("$g never calls checkoutPayloadLost - a null session would reach the delivery code");

    if ($guard === false) {
        continue;
    }

    $uses = 1;
    foreach (['Package::find($requestData[', 'Package::findOrFail($requestData[', '->store($requestData', 'makeInvoice($requestData'] as $danger) {
        $at = strpos($src, $danger);
        if ($at === false) {
            continue;
        }
        $uses++;
        $at < $guard
            ? bad("$g dereferences the payload ($danger) before the guard")
            : ok("$g touches the payload only after the guard ($danger)");
    }
    $uses === 1 && ok("$g has no unguarded payload dereference");
}

echo "\n== the trait is wired into all six and ships in the bundle ==\n";
foreach ($gateways as $g) {
    $src = $sources[$g];
    strpos($src, 'use App\Http\Controllers\User\Payment\Concerns\\HandlesLostCheckout;') !== false
        && strpos($src, 'use HandlesLostCheckout;') !== false
        ? ok("$g imports and uses the trait")
        : bad("$g does not use the trait");
}
is_file("$root/$traitRel")
    ? ok("trait ships in the app: $traitRel")
    : bad("trait missing from the app: $traitRel");
if (is_file("$root/$traitRel") && is_file("$root/updater/$traitRel")) {
    hash_file('sha256', "$root/$traitRel") === hash_file('sha256', "$root/updater/$traitRel")
        ? ok('trait is byte-identical in the bundle')
        : bad('trait DRIFTED from app in the bundle');
} else {
    bad('bundle does not ship the trait - a customer update would fatal all six callbacks');
}
foreach ($gateways as $g) {
    $rel = "app/Http/Controllers/User/Payment/{$g}Controller.php";
    is_file("$root/updater/$rel") && hash_file('sha256', "$root/$rel") === hash_file('sha256', "$root/updater/$rel")
        ? ok("byte-identical to app: $rel")
        : bad("DRIFTED or missing in the bundle: $rel");
}

echo "\n== negative control: removing the guard must be detected ==\n";
$stripped = str_replace('checkoutPayloadLost($requestData, $paymentFor)', 'false', $sources['ZarinPal'], $count);
$caught = $count === 1 && strpos($stripped, 'checkoutPayloadLost($requestData, $paymentFor)') === false;
$caught
    ? ok('a callback with the guard removed is detected')
    : bad('negative control did not fire - this check cannot detect the regression it exists for');

echo "\n== runtime: the guard does what the buyer is told ==\n";
require __DIR__ . '/../vendor/autoload.php';
$app = require __DIR__ . '/../bootstrap/app.php';
$app->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap();

// keep the probe out of the real payment log, which the digest reads
$probeLog = sys_get_temp_dir() . '/lost_session_probe.log';
@unlink($probeLog);
config(['logging.channels.payment.path' => $probeLog]);

$probe = new class {
    use App\Http\Controllers\User\Payment\Concerns\HandlesLostCheckout;

    public function payloadLost($requestData, $paymentFor): bool
    {
        return $this->checkoutPayloadLost($requestData, $paymentFor);
    }

    public function lost($transaction, string $gateway, $paymentFor = null)
    {
        return $this->lostCheckout($transaction, $gateway, $paymentFor);
    }
};

$truth = [
    'null session' => [null, 'membership', true],
    'array without package_id' => [['price' => 1000], 'membership', true],
    'package_id present, no paymentFor' => [['package_id' => 3], null, true],
    'unknown paymentFor' => [['package_id' => 3], 'something_else', true],
    'a real membership checkout' => [['package_id' => 3, 'price' => 1000], 'membership', false],
    'a real plan extension' => [['package_id' => 3, 'price' => 1000], 'extend', false],
];
foreach ($truth as $name => [$data, $for, $want]) {
    $got = $probe->payloadLost($data, $for);
    $got === $want
        ? ok("payloadLost: $name -> " . var_export($got, true))
        : bad("payloadLost: $name -> " . var_export($got, true) . ", expected " . var_export($want, true));
}

$transaction = new class {
    public $transaction_id = 'PROBE-1';
    public $order_id = 'PROBE-ORDER-1';
    public $amount = 500000;
    public $updated = [];

    public function update(array $data)
    {
        $this->updated = $data;
        return $this;
    }
};

$response = $probe->lost($transaction, 'ZarinPal', 'membership');

($transaction->updated['status'] ?? null) === 'unfulfilled'
    ? ok("the row is marked unfulfilled ({$transaction->updated['status']})")
    : bad('the row was not marked unfulfilled - status reads ' . var_export($transaction->updated['status'] ?? null, true));

$response instanceof Illuminate\Http\RedirectResponse
    ? ok('the buyer gets a redirect, not a stack trace')
    : bad('the guard did not return a redirect: ' . get_class($response));

strpos((string) $response->getTargetUrl(), 'pricing') !== false
    ? ok('the redirect goes somewhere safe: ' . $response->getTargetUrl())
    : bad('unexpected redirect target: ' . $response->getTargetUrl());

$error = session('error') ?? '';
(strpos($error, 'پشتیبانی') !== false && strpos($error, 'کسر شده') !== false)
    ? ok('the buyer is told the money was taken and support can finish the job')
    : bad("the buyer is not told what happened: " . var_export($error, true));

$logged = '';
// the payment channel is a DAILY channel, so the writer lands on
// <path>-Y-m-d.log, not <path>. Reading the bare name finds nothing.
foreach (glob(sys_get_temp_dir() . '/lost_session_probe*.log') ?: [] as $written) {
    $logged .= (string) file_get_contents($written);
    @unlink($written);
}
strpos($logged, 'no checkout session') !== false && strpos($logged, 'PROBE-1') !== false
    ? ok('the failure is logged with the transaction id, so the digest can find it')
    : bad('nothing was logged for the undeliverable payment');

echo "\nPASS: $passes  FAIL: $failures\n";
exit($failures === 0 ? 0 : 1);