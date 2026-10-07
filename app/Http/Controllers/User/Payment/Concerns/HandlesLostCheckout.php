<?php

namespace App\Http\Controllers\User\Payment\Concerns;

use Illuminate\Support\Facades\Log;

/**
 * What a vendor callback does when the buyer comes back without the checkout
 * session.
 *
 * These callbacks are reached at a top-level /<gateway>/notify URL, and IDPay,
 * NextPay, Pay.ir and Mellat are reached by a provider's server-to-server POST
 * - which carries no cookie at all. The session can also be gone simply because
 * the buyer paid on another device, cleared cookies, or the session expired at
 * the bank.
 *
 * Before this, that state produced the worst possible outcome: the money was
 * verified and captured, then $requestData (null) was dereferenced - a warning
 * on PHP 8, an ErrorException under Laravel, a 500 - with the row left at
 * 'processing', which the idempotency lock refuses forever. The buyer saw a
 * stack trace, nothing was granted, and nothing in the logs said so.
 *
 * So the guard runs as soon as the provider says the payment is real, before
 * any payload is touched: it marks the row 'unfulfilled' (money taken, nothing
 * delivered - neither 'success' nor 'failed', both of which lie), logs loudly
 * enough for the payment digest to pick up, and sends the buyer to support
 * instead of to a stack trace.
 */
trait HandlesLostCheckout
{
    /**
     * True when the session cannot tell us what was bought.
     *
     * @param  mixed  $requestData  Session::get('request'), whatever survived.
     * @param  mixed  $paymentFor   Session::get('paymentFor').
     */
    protected function checkoutPayloadLost($requestData, $paymentFor): bool
    {
        return !is_array($requestData)
            || empty($requestData['package_id'])
            || !in_array($paymentFor, ['membership', 'extend'], true);
    }

    /**
     * Record an undeliverable payment and hand the buyer to support.
     *
     * Redirects to the pricing page rather than back to the checkout that lost
     * its session: the package is unknown at this point, so there is nothing
     * to resume, and a checkout page that a buyer might submit again is the
     * worst possible answer to "we kept your money".
     *
     * @param  \App\Models\Transaction  $transaction
     * @return \Illuminate\Http\RedirectResponse
     */
    protected function lostCheckout($transaction, string $gateway, $paymentFor = null)
    {
        $transaction->update(['status' => 'unfulfilled']);

        Log::channel('payment')->error('Verified payment could not be delivered: no checkout session', [
            'gateway' => $gateway,
            'transaction_id' => $transaction->transaction_id ?? null,
            'order_id' => $transaction->order_id ?? null,
            'amount' => $transaction->amount ?? null,
            'payment_for' => $paymentFor,
            'session_request' => is_array(session('request')) ? 'present' : 'absent',
            'ip' => request()->ip(),
        ]);

        return redirect()->route('front.pricing')->with(
            'error',
            'پرداخت شما تأیید شد، اما اطلاعات خرید در این مرورگر در دسترس نبود و سرویس فعال نشد. '
            . 'مبلغ از حساب شما کسر شده است؛ لطفاً با پشتیبانی تماس بگیرید تا فعال‌سازی انجام شود.'
        );
    }
}
