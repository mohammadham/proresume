<?php
/**
 * Mutation test for tests/vendor_callback_nosession_harness.php.
 *
 * The harness claims: "a verified payment that arrives with no checkout session
 * lands in a terminal, visible state — never silent success, never an eternal
 * processing lock." A verification harness that cannot fail is decoration, so
 * this test disables the lost-checkout guard in
 * App\Http\Controllers\User\Payment\Concerns\HandlesLostCheckout and requires
 * the harness to go red. The mutant is behavioral, not a parse error: the guard
 * returns false while the original expression is kept as dead code, so what is
 * being tested is exactly the semantic regression the harness exists for.
 *
 * Exit codes:
 *   0  mutant killed    - harness went red with the guard disabled (wanted)
 *   1  mutant SURVIVED  - harness stayed green although the guard is gone
 *   2  inconclusive     - infrastructure error or timeout (anchor missing,
 *                          mutant fails to lint, harness hung, ...)
 *
 * Known mutant survivors, by design of the app rather than a harness gap:
 *   - Mellat: with the guard disabled, the subsequent Package::find(null) path
 *     throws inside controllers whose catch blocks already mark the row
 *     'unfulfilled', log loudly, and redirect - i.e. the mutant lands in the
 *     exact terminal state the harness demands, so it cannot be killed there
 *     without making the app worse. The other five gateways fail loudly.
 *   - the isSilentLoss negative control: it tests the checker itself, not the
 *     controller layer, so it stays green under any controller mutant.
 *
 * The real guard is restored on every exit path, including fatal errors, via
 * register_shutdown_function(). If a run was hard-killed before that could
 * happen, put it back manually with:
 *   php tests/vendor_callback_nosession_mutation.php restore
 */

const ANCHOR = 'return !is_array($requestData)';
const MUTANT = 'return false; /* MUTANT: guard disabled - harness must go red */ if (false) return !is_array($requestData)';

$trait   = __DIR__ . '/../app/Http/Controllers/User/Payment/Concerns/HandlesLostCheckout.php';
$backup  = $trait . '.bak';
$harness = __DIR__ . '/vendor_callback_nosession_harness.php';

/** Run a command with non-blocking pipes and a hard deadline (Windows-safe). */
function runProcess($cmd, int $deadlineSec): array
{
    $proc = proc_open($cmd, [1 => ['pipe', 'w'], 2 => ['pipe', 'w']], $pipes);
    if (!is_resource($proc)) {
        return [null, '', 'proc_open failed', false];
    }

    stream_set_blocking($pipes[1], false);
    stream_set_blocking($pipes[2], false);

    $deadline = microtime(true) + $deadlineSec;
    $stdout = '';
    $stderr = '';
    $timedOut = false;

    while (true) {
        foreach ([1 => $pipes[1], 2 => $pipes[2]] as $fd => $pipe) {
            if (!is_resource($pipe)) {
                continue;
            }
            $buf = @fread($pipe, 8192);
            if ($buf === false || $buf === '') {
                continue;
            }
            if ($fd === 1) {
                $stdout .= $buf;
            } else {
                $stderr .= $buf;
            }
        }

        $status = proc_get_status($proc);
        if (!$status['running']) {
            // Drain whatever is left in the pipes after exit.
            foreach ([1 => $pipes[1], 2 => $pipes[2]] as $fd => $pipe) {
                if (!is_resource($pipe)) {
                    continue;
                }
                $buf = @fread($pipe, 8192);
                if ($buf === false || $buf === '') {
                    continue;
                }
                if ($fd === 1) {
                    $stdout .= $buf;
                } else {
                    $stderr .= $buf;
                }
            }
            proc_close($proc);
            return [$status['exitcode'] ?? 2, $stdout, $stderr, false];
        }

        if (microtime(true) >= $deadline) {
            $timedOut = true;
            proc_terminate($proc, SIGKILL);
            proc_close($proc);
            return [null, $stdout, $stderr, true];
        }

        usleep(100000);
    }
}

function restoreGuard(string $trait, string $backup): void
{
    if (is_file($backup)) {
        @rename($backup, $trait);
    }
}

if (($argv[1] ?? '') === 'restore') {
    if (!is_file($backup)) {
        fwrite(STDERR, "no backup to restore\n");
        exit(2);
    }
    restoreGuard($trait, $backup);
    echo "real guard restored\n";
    exit(0);
}

$src = @file_get_contents($trait);
if ($src === false) {
    fwrite(STDERR, "cannot read trait: $trait\n");
    exit(2);
}
if (strpos($src, 'MUTANT') !== false) {
    fwrite(STDERR, "trait already mutated - restore it first: php tests/vendor_callback_nosession_mutation.php restore\n");
    exit(2);
}
if (preg_match_all('/' . preg_quote(ANCHOR, '/') . '/', $src) !== 1) {
    fwrite(STDERR, "mutation anchor not found (or not unique) in trait\n");
    exit(2);
}
if (!copy($trait, $backup)) {
    fwrite(STDERR, "backup failed\n");
    exit(2);
}

// Everything below this line restores the real guard, even on fatal error.
register_shutdown_function(function () use ($trait, $backup) {
    restoreGuard($trait, $backup);
});

file_put_contents($trait, str_replace(ANCHOR, MUTANT, $src));
echo "mutated: checkoutPayloadLost() now always returns false\n";

// Lint the mutant before spending a harness run on it.
[$lintCode] = runProcess([PHP_BINARY, '-l', $trait], 10);
if ($lintCode !== 0) {
    fwrite(STDERR, "mutant does not lint - aborting, real guard restored\n");
    exit(2);
}

echo "running harness against the disabled guard...\n";
[$code, $stdout, $stderr, $timedOut] = runProcess(
    [PHP_BINARY, '-d', 'max_execution_time=90', $harness],
    110
);

echo trim($stdout), "\n";
$stderrNoise = trim(preg_replace('/^PHP Warning:.*Imagick.*$/m', '', $stderr));
if ($stderrNoise !== '') {
    echo "STDERR:\n", $stderrNoise, "\n";
}

if ($timedOut) {
    fwrite(STDERR, "harness did not finish within the deadline - inconclusive, real guard restored\n");
    exit(2);
}

if ($code === 0) {
    echo "\nMUTANT SURVIVED: harness stayed green with the lost-checkout guard disabled.\n";
    echo "The harness is not testing what it claims to test.\n";
    exit(1);
}

$failCount = null;
if (preg_match('/FAIL:\s*(\d+)/', $stdout, $m)) {
    $failCount = (int) $m[1];
}

if ($code === 1 && $failCount !== null && $failCount >= 5) {
    echo "\nMUTANT KILLED: harness went red (exit 1, $failCount failures) with the guard disabled.\n";
    echo "Real guard restored; harness verified to actually detect silent loss.\n";
    exit(0);
}

fwrite(STDERR, "\ninconclusive: harness exit=$code, FAIL=$failCount (expected exit 1 with >= 5 failures)\n");
exit(2);
