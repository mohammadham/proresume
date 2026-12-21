<?php
/**
 * Self-contained runner: executes a root check script with SMTP delivery
 * disabled, on the same host this project's mail() actually fast-fails on.
 *
 * Why this exists: MegaMailer sends through PHPMailer with SMTP settings from
 * the basic_extendeds table. With is_smtp=1 and an unreachable relay, the TCP
 * connect hangs for PHPMailer's ~300s timeout, so any check that touches the
 * delivery path appears to hang. On this XAMPP host, mail() (the is_smtp=0
 * path) returns in ~2s because php.ini maps it to the local loopback, where it
 * fails fast and PHPMailer throws; MegaMailer's catch swallows it.
 *
 * How it stays safe when the parent is hard-killed:
 *   - stage A flips basic_extendeds to is_smtp=0 and writes the original
 *     values to tmp/check_smtp_off.json;
 *   - stage B runs the check via include() - no child process, nothing to
 *     orphan - with register_shutdown_function restoring the DB from the
 *     in-memory snapshot and deleting the sidecar. This runs even when the
 *     script exit()s, but NOT when the process is hard-killed;
 *   - that case self-heals: any later run restores from the sidecar first.
 *
 * Manual recovery: php tmp/check_smtp_off.php --restore
 *
 * Usage: php tmp/check_smtp_off.php <script> [args...]  (path relative to root)
 */

$root = dirname(__DIR__);
$sidecar = __DIR__ . '/check_smtp_off.json';

if (($argv[1] ?? '') === '--restore') {
    require "$root/vendor/autoload.php";
    $app = require "$root/bootstrap/app.php";
    $app->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap();
    if (is_file($sidecar)) {
        $saved = json_decode((string) file_get_contents($sidecar), true) ?: [];
        foreach ($saved as $id => $v) {
            \Illuminate\Support\Facades\DB::table('basic_extendeds')->where('id', $id)->update($v);
        }
        @unlink($sidecar);
        echo "smtp restored from sidecar\n";
    } else {
        echo "no sidecar - nothing to restore\n";
    }
    exit(0);
}

$script = $argv[1] ?? '';
if ($script === '' || !is_file("$root/$script")) {
    fwrite(STDERR, "usage: php tmp/check_smtp_off.php <script-relative-to-root> [args...]\n");
    exit(2);
}

require "$root/vendor/autoload.php";
$app = require "$root/bootstrap/app.php";
$app->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap();

// Self-heal: if a previous stage B was hard-killed mid-run, restore now.
if (is_file($sidecar)) {
    $saved = json_decode((string) file_get_contents($sidecar), true) ?: [];
    foreach ($saved as $id => $v) {
        \Illuminate\Support\Facades\DB::table('basic_extendeds')->where('id', $id)->update($v);
    }
    @unlink($sidecar);
    fwrite(STDERR, "[self-heal: restored smtp settings left over from a killed run]\n");
}

// ---- stage A: snapshot, flip, persist the snapshot ----
$saved = [];
foreach (\Illuminate\Support\Facades\DB::table('basic_extendeds')->get(['id', 'is_smtp', 'smtp_host', 'smtp_port']) as $r) {
    $saved[$r->id] = ['is_smtp' => $r->is_smtp, 'smtp_host' => $r->smtp_host, 'smtp_port' => $r->smtp_port];
}
if ($saved === []) {
    fwrite(STDERR, "basic_extendeds is empty - nothing to flip\n");
    exit(2);
}
file_put_contents($sidecar, json_encode($saved));
\Illuminate\Support\Facades\DB::table('basic_extendeds')->update([
    'is_smtp' => 0, 'smtp_host' => '127.0.0.1', 'smtp_port' => 1,
]);

// Verify the flip actually stuck before risking a 300s SMTP hang in the child.
$stillSmtp = \Illuminate\Support\Facades\DB::table('basic_extendeds')->where('is_smtp', 1)->count();
if ($stillSmtp > 0) {
    fwrite(STDERR, "flip did not stick - aborting, restoring\n");
    foreach ($saved as $id => $v) {
        \Illuminate\Support\Facades\DB::table('basic_extendeds')->where('id', $id)->update($v);
    }
    @unlink($sidecar);
    exit(2);
}
fwrite(STDERR, "[smtp disabled for this run - mail() fast-fail path]\n\n");

register_shutdown_function(function () use ($saved, $sidecar) {
    foreach ($saved as $id => $v) {
        \Illuminate\Support\Facades\DB::table('basic_extendeds')->where('id', $id)->update($v);
    }
    @unlink($sidecar);
});

// ---- stage B: run the check in a fresh process ----
// The check scripts do `require_once bootstrap/app.php` themselves; running
// them in-process would make that return true and blow up. A child process
// bootstraps cleanly on its own.
// default_socket_timeout keeps DomPDF's isRemoteEnabled fetch of the Google
// Fonts @import in membership-pdf.css from stalling forever on a dead network:
// the fetch aborts, dompdf falls back, invoice generation completes.
$cmd = escapeshellarg(PHP_BINARY) . ' -d default_socket_timeout=5 '
    . escapeshellarg("$root/" . ltrim(str_replace('\\', '/', $script), '/'));
foreach (array_slice($argv, 2) as $a) {
    $cmd .= ' ' . escapeshellarg($a);
}

$exit = 1;
$proc = proc_open($cmd, [1 => ['pipe', 'w'], 2 => ['pipe', 'w']], $pipes);
if (!is_resource($proc)) {
    fwrite(STDERR, "proc_open failed\n");
    exit(2);
}

stream_set_blocking($pipes[1], false);
stream_set_blocking($pipes[2], false);
$deadline = microtime(true) + 240;

while (true) {
    foreach ([1 => $pipes[1], 2 => $pipes[2]] as $fd => $p) {
        if (!is_resource($p)) {
            continue;
        }
        $b = @fread($p, 8192);
        if ($b === false || $b === '') {
            continue;
        }
        if ($fd === 1) {
            echo $b;
        } else {
            fwrite(STDERR, $b);
        }
    }

    $st = proc_get_status($proc);
    if (!$st['running']) {
        foreach ([1 => $pipes[1], 2 => $pipes[2]] as $fd => $p) {
            if (!is_resource($p)) {
                continue;
            }
            $b = @fread($p, 8192);
            if ($b === false || $b === '') {
                continue;
            }
            if ($fd === 1) {
                echo $b;
            } else {
                fwrite(STDERR, $b);
            }
        }
        proc_close($proc);
        $exit = $st['exitcode'] ?? 1;
        break;
    }

    if (microtime(true) >= $deadline) {
        fwrite(STDERR, "\n[check_smtp_off: child exceeded 240s - killed]\n");
        proc_terminate($proc, SIGKILL);
        proc_close($proc);
        $exit = 124;
        break;
    }

    usleep(100000);
}

exit($exit);
