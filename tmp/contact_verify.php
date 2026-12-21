<?php
// temp contact-message verification harness
function post($u, $fields = null, $extraHeaders = [])
{
    $ch = curl_init($u);
    $opts = [
        CURLOPT_RETURNTRANSFER => true,
        CURLOPT_COOKIEFILE => '/tmp/procookie.txt',
        CURLOPT_COOKIEJAR => '/tmp/procookie.txt',
        CURLOPT_FOLLOWLOCATION => true,
    ];
    if ($fields !== null) {
        $opts[CURLOPT_POST] = 1;
        $opts[CURLOPT_POSTFIELDS] = $fields;
        $h = ['X-Requested-With: XMLHttpRequest'];
        foreach ($extraHeaders as $k => $v) { $h[] = "$k: $v"; }
        $opts[CURLOPT_HTTPHEADER] = $h;
    }
    curl_setopt_array($ch, $opts);
    $r = curl_exec($ch);
    $c = curl_getinfo($ch, CURLINFO_HTTP_CODE);
    curl_close($ch);
    return [$c, $r];
}

function get($u)
{
    $ch = curl_init($u);
    curl_setopt_array($ch, [CURLOPT_RETURNTRANSFER => true, CURLOPT_COOKIEFILE => '/tmp/procookie.txt', CURLOPT_COOKIEJAR => '/tmp/procookie.txt']);
    $r = curl_exec($ch);
    curl_close($ch);
    return $r;
}

get('http://localhost/proresume/');
[$c, $b] = post('http://localhost/proresume/api/front/bootstrap');
$csrf = json_decode($b, true)['csrf'];

// valid submission
$fields = [
    'name' => 'QA Verify',
    'email' => 'qa.verify@gmail.com',
    'subject' => 'QA Verify Hello',
    'message' => 'Real test message via harness.',
    '_token' => $csrf,
];
[$c, $r] = post('http://localhost/proresume/api/front/contact-message', $fields, ['X-CSRF-TOKEN' => $csrf]);
echo "status=$c body=" . substr((string)$r, 0, 260) . "\n";
