<?php
// Removes the temporary rows created by the port's checkout and API tests.
$p = new PDO("mysql:host=127.0.0.1;dbname=proresume;charset=utf8mb4", "root", "");
$p->setAttribute(PDO::ATTR_ERRMODE, PDO::ERRMODE_EXCEPTION);
$ids = $p->query("SELECT id FROM users WHERE username LIKE 'zz_port_test_%' OR email = 'zz_api_test@example.com'")->fetchAll(PDO::FETCH_COLUMN);
$tables = ['user_languages', 'user_home_page_texts', 'memberships', 'user_permissions', 'user_basic_settings', 'user_days', 'user_payment_gateways', 'user_email_templates'];
foreach ($ids as $id) {
    $id = (int)$id;
    foreach ($tables as $t) {
        $p->exec("DELETE FROM $t WHERE user_id = $id");
    }
    $customerIds = $p->query("SELECT id FROM customers WHERE user_id = $id")->fetchAll(PDO::FETCH_COLUMN);
    foreach ($customerIds as $cid) {
        $p->exec("DELETE FROM appointment_bookings WHERE customer_id = " . (int)$cid);
    }
    $p->exec("DELETE FROM customers WHERE user_id = $id");
    $p->exec("DELETE FROM personal_access_tokens WHERE tokenable_id = $id AND tokenable_type = 'App\\\\Models\\\\User'");
    $p->exec("DELETE FROM users WHERE id = $id");
    echo "removed test user $id\n";
}
echo "remaining test users: " . $p->query("SELECT COUNT(*) FROM users WHERE username LIKE 'zz_port_test_%' OR email = 'zz_api_test@example.com'")->fetchColumn() . "\n";
