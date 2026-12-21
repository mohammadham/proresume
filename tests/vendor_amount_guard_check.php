<?php
/**
 * The vendor amount guards must compare against the TRANSACTION ROW, never the
 * session. Two ways the session copy is wrong, both of them money-path:
 *
 *   - it is the raw input (Session::put('amount', $_amount)), while the
 *     provider charges the converted figure stored on the row, so on an IRT
 *     install the guard compares Rial against Toman and rejects every
 *     legitimate payment;
 *   - these gateways are reached by a provider's server-to-server POST, which
 *     carries no cookie. Session::get then returns null, the expected amount
 *     becomes 0, and a paid order is rejected for good: the idempotency lock
 *     has already moved the row to 'processing', so no retry is accepted.
 *
 * A session read of 'amount' is legitimate in exactly one place - the display
 * figure handed to the checkout store and the invoice, which is the base
 * currency the customer is shown (grantPurchase() uses $requestData['price']
 * for the same reason). This check pins both halves of that rule, proves it can
 * fail, and keeps the updater mirrors in step.
 *
 * Usage: php tests/vendor_amount_guard_check.php
 * Exit code 0 = the invariant holds.
 */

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

$root = dirname(__DIR__);
$vendor = ['IdPay', 'NextPay', 'PayIr'];
$legacy = ['ZarinPal', 'Zibal', 'Mellat'];

echo "== vendor amount guards read the transaction row ==\n";
foreach ($vendor as $g) {
    $rel = "app/Http/Controllers/User/Payment/{$g}Controller.php";
    $src = (string) file_get_contents("$root/$rel");

    strpos($src, '$expectedAmount = (int) $transaction->amount;') !== false
        ? ok("$g guard compares against transactions.amount")
        : bad("$g guard does not read the transaction row - it regressed to the session");

    // any surviving session read of 'amount' must be the display read
    $display = 0;
    $other = [];
    if (preg_match_all("/^.*Session::get\('amount'\).*$/m", $src, $m)) {
        foreach ($m[0] as $line) {
            if (preg_match('/^\s*\$amount = Session::get\(\'amount\'\);\s*$/', $line)) {
                $display++;
                continue;
            }
            $other[] = trim($line);
        }
    }
    $other === []
        ? ok("$g keeps only the display read of the session amount ($display)")
        : bad("$g reads the session amount somewhere it must not: " . implode(' | ', $other));
}

echo "\n== NextPay sends the transaction figure to the provider ==\n";
$nextpay = (string) file_get_contents($root . '/app/Http/Controllers/User/Payment/NextPayController.php');
strpos($nextpay, "'amount' => \$transaction->amount,") !== false
    ? ok('NextPay verify payload carries transactions.amount')
    : bad("NextPay verify payload still sends the session amount");

echo "\n== the six membership controllers never had the defect ==\n";
foreach (array_merge($vendor, $legacy) as $g) {
    $rel = "app/Http/Controllers/Payment/{$g}Controller.php";
    $src = (string) file_get_contents("$root/$rel");
    $offenders = [];
    if (preg_match_all("/^.*Session::get\('amount'\).*$/m", $src, $m)) {
        foreach ($m[0] as $line) {
            if (!preg_match('/^\s*\$amount = Session::get\(\'amount\'\);\s*$/', $line)) {
                $offenders[] = trim($line);
            }
        }
    }
    $offenders === []
        ? ok("$rel: session amount only feeds the display read")
        : bad("$rel reads the session amount in the money path: " . implode(' | ', $offenders));
}

echo "\n== negative control: the predicate must fail on a regressed copy ==\n";
$regressed = str_replace(
    '$expectedAmount = (int) $transaction->amount;',
    '$expectedAmount = (int) Session::get(\'amount\');',
    (string) file_get_contents($root . '/app/Http/Controllers/User/Payment/IdPayController.php'),
    $count
);
$caught = $count === 1 && strpos($regressed, '$expectedAmount = (int) $transaction->amount;') === false;
$caught
    ? ok('a guard reverted to the session is detected')
    : bad('negative control did not fire - this check cannot detect the regression it exists for');

echo "\n== updater mirrors are byte-identical ==\n";
foreach (array_merge($vendor, $legacy) as $g) {
    foreach (["app/Http/Controllers/User/Payment/{$g}Controller.php", "app/Http/Controllers/Payment/{$g}Controller.php"] as $rel) {
        $app = "$root/$rel";
        $upd = "$root/updater/$rel";
        if (!is_file($upd)) {
            bad("bundle does not ship $rel");
            continue;
        }
        hash_file('sha256', $app) === hash_file('sha256', $upd)
            ? ok("byte-identical to app: $rel")
            : bad("DRIFTED from app: $rel");
    }
}

echo "\nPASS: $passes  FAIL: $failures\n";
exit($failures === 0 ? 0 : 1);