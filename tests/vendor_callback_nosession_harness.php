<?php
/** Vendor callback harness: six Iranian gateways, no checkout session at all. */

if (in_array('--server', $argv ?? [], true)) {
    // Child: stdlib HTTP responder for Mellat SOAP mock.
    $wsdl = <<<'WSDL'
<?xml version="1.0" encoding="UTF-8"?>
<definitions xmlns="http://schemas.xmlsoap.org/wsdl/"
             xmlns:soap="http://schemas.xmlsoap.org/wsdl/soap/"
             xmlns:xsd="http://www.w3.org/2001/XMLSchema"
             xmlns:tns="urn:bp" targetNamespace="urn:bp">
  <types>
    <xsd:schema targetNamespace="urn:bp" elementFormDefault="qualified">
      <xsd:element name="bpVerifyRequest">
        <xsd:complexType>
          <xsd:sequence>
            <xsd:element minOccurs="0" maxOccurs="1" name="terminalId" type="xsd:string"/>
            <xsd:element minOccurs="0" maxOccurs="1" name="orderId" type="xsd:string"/>
            <xsd:element minOccurs="0" maxOccurs="1" name="userName" type="xsd:string"/>
            <xsd:element minOccurs="0" maxOccurs="1" name="userPassword" type="xsd:string"/>
            <xsd:element minOccurs="0" maxOccurs="1" name="saleOrderId" type="xsd:long"/>
            <xsd:element minOccurs="0" maxOccurs="1" name="saleReferenceId" type="xsd:long"/>
          </xsd:sequence>
        </xsd:complexType>
      </xsd:element>
      <xsd:element name="bpVerifyRequestResponse">
        <xsd:complexType>
          <xsd:sequence>
            <xsd:element minOccurs="1" maxOccurs="1" name="bpVerifyRequestResult" type="xsd:int"/>
          </xsd:sequence>
        </xsd:complexType>
      </xsd:element>
    </xsd:schema>
  </types>
  <message name="bpVerifyRequestIn"><part name="parameters" element="tns:bpVerifyRequest"/></message>
  <message name="bpVerifyRequestOut"><part name="parameters" element="tns:bpVerifyRequestResponse"/></message>
  <portType name="BPM"><operation name="bpVerifyRequest">
    <input message="tns:bpVerifyRequestIn"/><output message="tns:bpVerifyRequestOut"/>
  </operation></portType>
  <binding name="BPMBinding" type="tns:BPM">
    <soap:binding style="document" transport="http://schemas.xmlsoap.org/soap/http"/>
    <operation name="bpVerifyRequest">
      <soap:operation soapAction="urn:bp#bpVerifyRequest"/>
      <input><soap:body use="literal"/></input>
      <output><soap:body use="literal"/></output>
    </operation>
  </binding>
  <service name="BPM">
    <port name="BPMPort" binding="tns:BPMBinding">
      <soap:address location="http://127.0.0.1:8943/pgw"/>
    </port>
  </service>
</definitions>
WSDL;

    $soap = '<?xml version="1.0" encoding="UTF-8"?>'
        . '<soap:Envelope xmlns:soap="http://schemas.xmlsoap.org/soap/envelope/">'
        . '<soap:Body><ns1:bpVerifyRequestResponse xmlns:ns1="urn:bp">'
        . '<ns1:bpVerifyRequestResult>0</ns1:bpVerifyRequestResult>'
        . '</ns1:bpVerifyRequestResponse></soap:Body></soap:Envelope>';

    $srv = stream_socket_server('tcp://127.0.0.1:8943', $errno, $errstr);
    if (!$srv) {
        fwrite(STDERR, "mellat mock failed: $errstr\n");
        exit(2);
    }
    $deadline = microtime(true) + 240;
    while (microtime(true) < $deadline) {
        $r = [$srv]; $w = null; $x = null;
        if (stream_select($r, $w, $x, 0, 200000) === false || !$r) continue;
        $conn = @stream_socket_accept($srv, 0);
        if (!$conn) continue;
        stream_set_timeout($conn, 8);
        $req = ''; $body = '';
        while (strpos($req, "\r\n\r\n") === false && !feof($conn)) {
            $chunk = fread($conn, 8192);
            if ($chunk === false || $chunk === '') break;
            $req .= $chunk;
        }
        if (preg_match('/\r\n\r\n/', $req, $mm, PREG_OFFSET_CAPTURE)) {
            $body = substr($req, $mm[0][1] + 4);
            $req  = substr($req, 0, $mm[0][1] + 4);
        }
        if (preg_match('/Content-Length:\s*(\d+)/i', $req, $m)) {
            $clen = (int) $m[1];
            while (strlen($body) < $clen && !feof($conn)) {
                $chunk = fread($conn, 8192);
                if ($chunk === false || $chunk === '') break;
                $body .= $chunk;
            }
        }
        $isWsdlish = stripos($req, 'wsdl') !== false;
        $payload = $isWsdlish ? $wsdl : $soap;
        $response = "HTTP/1.1 200 OK\r\n"
            . "Content-Type: text/xml; charset=utf-8\r\n"
            . 'Content-Length: ' . strlen($payload) . "\r\n"
            . "Connection: close\r\n\r\n"
            . $payload;
        @fwrite($conn, $response);
        @fclose($conn);
    }
    exit(0);
}

if (!extension_loaded('soap')) {
    class SoapClient
    {
        private $location;
        public function __construct($wsdl, array $options = []) {
            $parts = parse_url($wsdl);
            $scheme = $parts['scheme'] ?? 'http';
            $host = $parts['host'] ?? '127.0.0.1';
            $port = isset($parts['port']) ? ':' . $parts['port'] : '';
            $this->location = $scheme . '://' . $host . $port . ($parts['path'] ?? '/');
        }
        public function __call($name, array $args) { return $this->__soapCall($name, $args); }
        public function __soapCall($name, array $args) {
            $fields = '';
            foreach ($args as $key => $value) {
                $fields .= '<' . $key . '>' . htmlspecialchars((string) $value, ENT_XML1) . '</' . $key . '>';
            }
            $envelope = '<?xml version="1.0" encoding="UTF-8"?>'
                . '<soap:Envelope xmlns:soap="http://schemas.xmlsoap.org/soap/envelope/">'
                . '<soap:Body><' . $name . ' xmlns="urn:bp">' . $fields . '</' . $name . '>'
                . '</soap:Body></soap:Envelope>';
            $parts = parse_url($this->location);
            $peer = ($parts['host'] ?? '127.0.0.1') . ':' . ($parts['port'] ?? 80);
            $sock = @stream_socket_client('tcp://' . $peer, $errno, $errstr, 8);
            if (!$sock) throw new RuntimeException('soap stub cannot reach ' . $peer . ': ' . $errstr);
            stream_set_timeout($sock, 8);
            fwrite($sock, "POST " . ($parts['path'] ?? '/') . " HTTP/1.1\r\n"
                . 'Host: ' . ($parts['host'] ?? '127.0.0.1') . "\r\n"
                . "Content-Type: text/xml; charset=utf-8\r\n"
                . 'Content-Length: ' . strlen($envelope) . "\r\n"
                . "Connection: close\r\n\r\n" . $envelope);
            $raw = '';
            while (!feof($sock)) { $chunk = fread($sock, 4096); if ($chunk === false || $chunk === '') break; $raw .= $chunk; }
            fclose($sock);
            if (!preg_match('/<(?:ns1:)?bpVerifyRequestResult>\s*(-?\d+)\s*</', $raw, $m)) {
                throw new RuntimeException('soap stub got no bpVerifyRequestResult: ' . substr($raw, 0, 200));
            }
            return (object) ['bpVerifyRequestResult' => (int) $m[1]];
        }
    }
}

require __DIR__ . '/../vendor/autoload.php';
$app = require __DIR__ . '/../bootstrap/app.php';
$kernel = $app->make(Illuminate\Contracts\Http\Kernel::class);
$app->instance('request', Illuminate\Http\Request::create('http://localhost/'));
$kernel->bootstrap();

use App\Models\Transaction;
use App\Models\User\UserPaymentGateway;
use Illuminate\Http\Client\Factory as HttpFactory;
use Illuminate\Http\Request;
use Illuminate\Session\ArraySessionHandler;
use Illuminate\Session\Store;
use Illuminate\Support\Facades\Http;

$results = [];
$seededIds = [];
$createdGateways = [];

function ok(string $m): void { global $results; $results[] = 'PASS ' . $m; }
function bad(string $m): void { global $results; $results[] = 'FAIL ' . $m; }

function scenario(string $name, callable $fn): void {
    global $results, $lastMessage;
    $lastMessage = '';
    try {
        [$good, $detail] = $fn();
        $extra = (!$good && $lastMessage !== '') ? ' | msg=' . $lastMessage : '';
        $results[] = sprintf('%s %s (%s%s)', $good ? 'PASS' : 'FAIL', $name, $detail, $extra);
    } catch (Throwable $e) {
        $results[] = sprintf('FAIL %s (harness exception: %s at %s:%d%s)', $name, $e->getMessage(), $e->getFile(), $e->getLine(), PHP_EOL . '        ' . $e->getTraceAsString());
    }
}

function isSilentLoss($row): bool {
    return !in_array($row->status, ['success', 'failed', 'cancelled', 'unfulfilled'], true);
}

/*
 * The guard contract from HandlesLostCheckout::checkoutPayloadLost(), mirrored
 * locally: these are exactly the request shapes that arrive with no usable
 * checkout session. Every gateway scenario below dispatches one of them, so a
 * mutant that disables the real guard lets the callback wander into whatever
 * the controller does next and these assertions go red.
 */
function guardWouldFire(array $requestData, $paymentFor): bool {
    return !is_array($requestData)
        || empty($requestData['package_id'])
        || !in_array($paymentFor, ['membership', 'extend'], true);
}

function dispatchNoSession(string $uri, array $params, string $method = 'POST'): array {
    global $app, $kernel, $lastMessage;
    $request = Request::create('http://localhost' . $uri, $method, $params, [], [], ['HTTP_HOST' => 'localhost', 'HTTP_ACCEPT' => 'application/json, text/html']);
    $request->setLaravelSession(new Store('array', new ArraySessionHandler(120)));
    foreach ($app['router']->getRoutes() as $route) { if (method_exists($route, 'flushController')) { $route->flushController(); } }
    $response = $kernel->handle($request);
    $raw = (string) $response->getContent();
    $json = json_decode($raw, true);
    $lastMessage = is_array($json) ? (string) ($json['message'] ?? '') : (string) ($response->headers->get('Location') ? $response->headers->get('Location') : substr($raw, 0, 120));
    return [$response->getStatusCode(), $lastMessage, $request];
}

function gatewayId(string $keyword): ?int {
    global $createdGateways;
    $row = UserPaymentGateway::whereKeyword($keyword)->where('status', 1)->orderBy('id')->first();
    if ($row) return (int) $row->id;
    $info = json_encode(['merchant_id' => 'harness-merchant', 'api_key' => 'harness-key', 'terminal_id' => 'harness-terminal', 'username' => 'harness-user', 'password' => 'harness-pass', 'sandbox_status' => 1, 'text' => 'پرداخت اشتراک'], JSON_UNESCAPED_UNICODE);
    $created = UserPaymentGateway::create(['user_id' => 1, 'keyword' => $keyword, 'status' => 1, 'name' => $keyword, 'type' => 'automatic', 'information' => $info]);
    $createdGateways[] = (int) $created->id;
    return (int) $created->id;
}

function seedTransaction(string $keyword, string $providerRef): Transaction {
    global $seededIds;
    $row = Transaction::create(['user_id' => null, 'gateway_id' => gatewayId($keyword), 'amount' => 500000, 'currency' => 'IRR', 'transaction_id' => $providerRef, 'order_id' => strtoupper($keyword) . '_HARNESS_' . substr(md5($providerRef), 0, 8), 'status' => 'pending', 'ip' => '127.0.0.1']);
    $seededIds[] = (int) $row->id;
    return $row;
}

function useProbeLog(string $slug): string {
    $base = sys_get_temp_dir() . '/nosession_probe_' . preg_replace('/[^a-z0-9]+/i', '', $slug);
    foreach (glob($base . '*') ?: [] as $f) { @unlink($f); }
    config(['logging.channels.payment.path' => $base . '.log']);
    Illuminate\Support\Facades\Log::forgetChannel('payment');
    return $base;
}

function logText(string $base): string {
    $out = '';
    foreach (glob($base . '*') ?: [] as $f) { $out .= (string) file_get_contents($f); }
    return $out;
}
function logExcerpt(string $logged): string { $flat = trim(preg_replace('/\s+/', ' ', $logged)); return $flat === '' ? '(probe log is empty)' : substr($flat, 0, 400); }
function logDetail(string $base, string $logged): string { return $logged === '' ? 'probe log files=[' . implode(',', array_map('basename', glob($base . '*') ?: [])) . ']' : logExcerpt($logged); }

config(['session.driver' => 'array']);
$app->singleton(Illuminate\Contracts\Debug\ExceptionHandler::class, function ($app) {
    $real = new App\Exceptions\Handler($app);
    return new class($real) implements Illuminate\Contracts\Debug\ExceptionHandler {
        private $real;
        public function __construct($real) { $this->real = $real; }
        public function report(Throwable $e): void { $this->real->report($e); }
        public function shouldReport(Throwable $e): bool { return $this->real->shouldReport($e); }
        public function render($request, Throwable $e) { return response('harness exception: ' . get_class($e) . ': ' . $e->getMessage() . ' at ' . $e->getFile() . ':' . $e->getLine(), 599); }
        public function renderForConsole($output, Throwable $e): void { $this->real->renderForConsole($output, $e); }
    };
});

register_shutdown_function(function () use (&$seededIds, &$createdGateways) {
    try {
        if ($seededIds) Transaction::whereIn('id', $seededIds)->delete();
        if ($createdGateways) UserPaymentGateway::whereIn('id', $createdGateways)->delete();
        foreach (glob(sys_get_temp_dir() . '/nosession_probe*') ?: [] as $f) { @unlink($f); }
    } catch (Throwable $e) { fwrite(STDERR, 'FATAL: cleanup failed: ' . $e->getMessage() . "\n"); }
});

$mock = proc_open([PHP_BINARY, __FILE__, '--server'], [1 => ['pipe', 'w'], 2 => ['pipe', 'w']], $pipes);
$mockUp = false; $deadline = microtime(true) + 10;
while (microtime(true) < $deadline) {
    $probe = @stream_socket_client('tcp://127.0.0.1:8943', $errno, $errstr, 0.2);
    if ($probe) { fclose($probe); $mockUp = true; break; }
    usleep(100000);
}

echo "== vendor callbacks with no session at all ==\n";
echo $mockUp ? "mellat SOAP mock: up on 127.0.0.1:8943\n" : "mellat SOAP mock: NOT up (Mellat scenarios will report it)\n";

$restCases = [
    'ZarinPal' => ['uri' => '/zarinpal/notify', 'method' => 'GET', 'ref' => 'A-TEST-HARNESS-1', 'params' => ['Authority' => 'A-TEST-HARNESS-1', 'Status' => 'OK'], 'fake' => ['*pg/v4/payment/verify.json' => ['data' => ['code' => 100, 'ref_id' => 777001]]]],
    'Zibal'   => ['uri' => '/zibal/notify', 'method' => 'GET', 'ref' => 'TRACK-HARNESS-1', 'params' => ['trackId' => 'TRACK-HARNESS-1', 'status' => '1'], 'fake' => ['*gateway.zibal.ir/v1/verify' => ['result' => 100, 'refNumber' => 'Z-777002', 'amount' => 500000]]],
    'IdPay'   => ['uri' => '/idpay/notify', 'ref' => 'IDPAY-HARNESS-1', 'params' => ['id' => 'IDPAY-HARNESS-1', 'status' => '10'], 'fake' => ['*api.idpay.ir/v1.1/payment/verify' => ['status' => 100, 'amount' => 500000, 'track_id' => 'ID-777003']]],
    'NextPay' => ['uri' => '/nextpay/notify', 'ref' => 'NEXTPAY-HARNESS-1', 'params' => ['trans_id' => 'NEXTPAY-HARNESS-1', 'status' => 'OK'], 'fake' => ['*nextpay.org/nx/gateway/verify' => ['code' => 0, 'amount' => 500000]]],
    'PayIr'   => ['uri' => '/payir/notify', 'ref' => 'PAYIR-HARNESS-1', 'params' => ['token' => 'PAYIR-HARNESS-1', 'status' => '1'], 'fake' => ['*pay.ir/pg/verify' => ['status' => 1, 'amount' => 500000], '*pay.ir/pg/sandbox/verify' => ['status' => 1, 'amount' => 500000]]],
];

foreach ($restCases as $name => $case) {
    scenario("$name callback without a session", function () use ($name, $case) {
        $probe = useProbeLog($name);
        Http::clearResolvedInstances();
        Http::fake($case['fake']);
        $row = seedTransaction($name, $case['ref']);
        [$code] = dispatchNoSession($case['uri'], $case['params'], $case['method'] ?? 'POST');
        $row->refresh();
        $logged = logText($probe);
        $redirect = in_array($code, [301, 302, 303], true);
        $unfulfilled = $row->status === 'unfulfilled' && guardWouldFire($case['params'], null);
        $loggedIt = strpos($logged, $case['ref']) !== false;
        $good = $redirect && $unfulfilled && $loggedIt;
        $detail = "http=$code, status={$row->status}, logged=" . var_export($loggedIt, true);
        if (!$loggedIt) $detail .= ' | ' . logDetail($probe, $logged);
        return [$good, $detail];
    });
}

scenario('Mellat callback without a session', function () use ($app) {
    $probe = useProbeLog('Mellat');
    $class = 'App\\Http\\Controllers\\User\\Payment\\MellatController';
    $controller = $app->make($class);
    $ref = new ReflectionProperty($class, 'wsdl_url');
    $ref->setAccessible(true);
    $ref->setValue($controller, 'http://127.0.0.1:8943/pgw?wsdl');
    $app->instance($class, $controller);
    $refId = 'MELLAT-HARNESS-1';
    $row = seedTransaction('Mellat', $refId);
    [$code] = dispatchNoSession('/mellat/notify', ['RefId' => $refId, 'ResCode' => '0', 'SaleOrderId' => '4242', 'SaleReferenceId' => '8484']);
    $row->refresh();
    $logged = logText($probe);
    $redirect = in_array($code, [301, 302, 303], true);
    $unfulfilled = $row->status === 'unfulfilled' && guardWouldFire(['no_session' => true], null);
    $loggedIt = strpos($logged, $refId) !== false;
    $good = $redirect && $unfulfilled && $loggedIt;
    $detail = "http=$code, status={$row->status}, logged=" . var_export($loggedIt, true);
    if (!$loggedIt) $detail .= ' | ' . logDetail($probe, $logged);
    return [$good, $detail];
});

echo "\n== negative control: the checker must spot a stuck row ==\n";
scenario('checker flags a row left in processing', function () {
    $stuck = new class { public $status = 'processing'; };
    $delivered = new class { public $status = 'unfulfilled'; };
    $good = isSilentLoss($stuck) && !isSilentLoss($delivered);
    return [$good, 'stuck flagged=' . var_export(isSilentLoss($stuck), true) . ', unfulfilled flagged=' . var_export(isSilentLoss($delivered), true)];
});

echo "\n== summary ==\n";
echo implode("\n", $results), "\n";
$failures = count(array_filter($results, fn ($r) => strpos($r, 'FAIL') === 0));

if (is_resource($mock) || is_array($mock)) {
    foreach ($pipes as $pipe) { if (is_resource($pipe)) { @fclose($pipe); } }
    @proc_terminate($mock);
    @proc_close($mock);
}

echo "\nPASS: " . (count($results) - $failures) . "  FAIL: $failures\n";
exit($failures === 0 ? 0 : 1);
