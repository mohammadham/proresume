import React, { useEffect, useRef, useState } from 'react';
import DOMPurify from 'dompurify';
import { api, csrfHeader } from '../api';
import { useBootstrap } from '../store-hooks';
import { Layout } from '../components/Layout';

export function Checkout() {
  const { t } = useBootstrap();
  const [page, setPage] = useState(null);
  const [errors, setErrors] = useState({});
  const [selectedMethod, setSelectedMethod] = useState('');
  const [instructions, setInstructions] = useState(null);
  const [receiptRequired, setReceiptRequired] = useState(false);
  const [stripeReady, setStripeReady] = useState(false);
  const [, setAnetReady] = useState(false);
  const [anetErrors, setAnetErrors] = useState([]);
  const [stripeError, setStripeError] = useState('');
  const stripeRef = useRef(null);
  const cardRef = useRef(null);
  const formRef = useRef(null);

  useEffect(() => {
    fetch(api('/api/front/checkout-summary'), { credentials: 'same-origin' })
      .then((r) => r.json())
      .then((d) => setPage(d));
  }, []);

  const isFree = page && (page.status === 'trial' || page.coupon_amount >= page.package.price);

  useEffect(() => {
    if (!page) return undefined;
    if (page.stripe_key) {
      const s = document.createElement('script');
      s.src = 'https://js.stripe.com/v3/';
      s.onload = () => setStripeReady(true);
      document.body.appendChild(s);
    }
    if (page.anet && page.anet.src) {
      const s = document.createElement('script');
      s.src = page.anet.src;
      s.onload = () => setAnetReady(true);
      document.body.appendChild(s);
    }
    return undefined;
  }, [page]);

  useEffect(() => {
    if (!stripeReady || !stripeRef.current || cardRef.current || !window.Stripe) return;
    const stripe = window.Stripe(page.stripe_key);
    const elements = stripe.elements();
    cardRef.current = elements.create('card', {
      style: {
        base: {
          iconColor: '#0f172a',
          color: '#0f172a',
          fontWeight: 500,
          lineHeight: '44px',
          fontSmoothing: 'antialiased',
        },
      },
    });
    cardRef.current.mount(stripeRef.current);
  }, [stripeReady, page]);

  if (!page) {
    return (
      <Layout title="Checkout" breadcrumbTitle="Checkout">
        <section className="pr-section"><div className="pr-container" style={{ minHeight: '50vh' }} /></section>
      </Layout>
    );
  }
  if (page.redirect) {
    window.location.href = page.redirect;
    return (
      <Layout title="Checkout" breadcrumbTitle="Checkout">
        <section className="pr-section"><div className="pr-container" style={{ minHeight: '50vh' }} /></section>
      </Layout>
    );
  }

  const pkg = page.package;

  function freePrice() {
    if (page.status === 'trial') return `${t('Free')} (${pkg.trial_days} days)`;
    if (pkg.price == 0) return t('Free');
    return pkg.price_formatted;
  }

  function totalAfterDiscount() {
    if (page.status === 'trial') return `${t('Free')} (${pkg.trial_days} days)`;
    const finalAmt = Math.max(0, Number(pkg.price || 0) - Number(page.coupon_amount || 0));
    if (finalAmt === 0) return t('Free');
    const numStr = String(pkg.price_formatted || '').replace(/[0-9.,]+/g, finalAmt.toLocaleString('en-US'));
    return numStr || String(finalAmt);
  }

  function applyCoupon() {
    const input = formRef.current?.querySelector("input[name='coupon']");
    const code = input ? input.value : '';
    const fd = new FormData();
    fd.append('coupon', code);
    fd.append('package_id', pkg.id);
    fetch(api('/api/front/coupon'), { method: 'POST', body: fd, credentials: 'same-origin', headers: csrfHeader() })
      .then((r) => r.json())
      .then((d) => {
        if (d.status === 'success') {
          window.toastr && window.toastr.success(t('Coupon applied successfully'));
          fetch(api('/api/front/checkout-summary'), { credentials: 'same-origin' })
            .then((r2) => r2.json())
            .then((summary) => setPage(summary));
        } else {
          window.toastr && window.toastr.warning(d.status);
        }
      });
  }

  function changeMethod(e) {
    const method = e.target.value;
    setSelectedMethod(method);
    setInstructions(null);
    setReceiptRequired(false);

    if ((page.offline_names || []).indexOf(method) !== -1) {
      const fd = new FormData();
      fd.append('name', method);
      fetch(page.instructions_url, { method: 'POST', body: fd, credentials: 'same-origin', headers: csrfHeader() })
        .then((r) => r.json())
        .then((d) => {
          setInstructions(d);
          setReceiptRequired(d.is_receipt === 1);
        });
    }
  }

  function submit(e) {
    e.preventDefault();
    const fd = new FormData(formRef.current);
    fd.set('payment_method', selectedMethod);
    fd.set('is_receipt', receiptRequired ? '1' : '0');

    const afterSend = (r) => r.json().then((d) => {
      if (d.errors) {
        setErrors(d.errors);
        window.scrollTo({ top: 0, behavior: 'smooth' });
      } else if (d.redirect) {
        window.location.href = d.redirect;
      }
    });

    if (selectedMethod === 'Stripe') {
      if (!window.Stripe || !cardRef.current) return;
      window.Stripe(page.stripe_key).createToken(cardRef.current).then((result) => {
        if (result.error) {
          setStripeError(t('Your card number is incomplete'));
          return;
        }
        fd.set('stripeToken', result.token.id);
        fetch(page.submit_url, { method: 'POST', body: fd, credentials: 'same-origin', headers: csrfHeader() }).then(afterSend);
      });
    } else if (selectedMethod === 'Authorize.net') {
      if (!window.Accept) return;
      const secureData = {
        authData: { clientKey: page.anet.public_key, apiLoginID: page.anet.login_id },
        cardData: {
          cardNumber: document.getElementById('anetCardNumber').value,
          month: document.getElementById('anetExpMonth').value,
          year: document.getElementById('anetExpYear').value,
          cardCode: document.getElementById('anetCardCode').value,
        },
      };
      window.Accept.dispatchData(secureData, (response) => {
        if (response.messages.resultCode === 'Error') {
          setAnetErrors(response.messages.message.map((m) => m.text));
          return;
        }
        fd.set('opaqueDataDescriptor', response.opaqueData.dataDescriptor);
        fd.set('opaqueDataValue', response.opaqueData.dataValue);
        fetch(page.submit_url, { method: 'POST', body: fd, credentials: 'same-origin', headers: csrfHeader() }).then(afterSend);
      });
    } else {
      fetch(page.submit_url, { method: 'POST', body: fd, credentials: 'same-origin', headers: csrfHeader() }).then(afterSend);
    }
  }

  const err = (field) => errors[field] && <p className="pr-field-error">{errors[field][0]}</p>;

  return (
    <Layout title="Checkout" breadcrumbTitle="Checkout">
      <section className="pr-section">
        <div className="pr-container">
          <form ref={formRef} onSubmit={submit} encType="multipart/form-data" id="my-checkout-form">
            <input type="hidden" name="username" value={page.username} />
            <input type="hidden" name="package_type" value={page.status} />
            <input type="hidden" name="email" value={page.email} />
            <input type="hidden" name="price" value={page.status === 'trial' ? 0 : pkg.price - page.coupon_amount} />
            <input type="hidden" name="package_id" value={page.id} />
            <input type="hidden" name="payment_method" id="payment" value={selectedMethod} />
            <input type="hidden" name="trial_days" id="trial_days" value={pkg.trial_days} />
            <input type="hidden" name="start_date" value={page.start_date} />
            <input type="hidden" name="expire_date" value={page.expire_date} />

            <div className="pr-checkout-grid">
              <div className="pr-card">
                <h3 style={{ margin: '0 0 22px', fontSize: '1.25rem', fontWeight: 800 }}>{t('Billing Details')}</h3>
                <div className="pr-form-row-2">
                  <div className="pr-field">
                    <label className="pr-label" htmlFor="first_name">{t('First Name')} *</label>
                    <input id="first_name" type="text" className="pr-input" name="first_name" required />
                    {err('first_name')}
                  </div>
                  <div className="pr-field">
                    <label className="pr-label" htmlFor="last_name">{t('Last Name')} *</label>
                    <input id="last_name" type="text" className="pr-input" name="last_name" required />
                    {err('last_name')}
                  </div>
                </div>
                <div className="pr-field">
                  <label className="pr-label" htmlFor="phone">{t('Phone Number')} *</label>
                  <input id="phone" type="text" className="pr-input" name="phone" required />
                  {err('phone')}
                </div>
                <div className="pr-form-row-2">
                  <div className="pr-field">
                    <label className="pr-label" htmlFor="email">{t('Email Address')} *</label>
                    <input id="email" type="email" className="pr-input" name="email" value={page.email} disabled readOnly />
                  </div>
                  <div className="pr-field">
                    <label className="pr-label" htmlFor="company_name">{t('Company Name')}</label>
                    <input id="company_name" type="text" className="pr-input" name="company_name" />
                  </div>
                </div>
                <div className="pr-field">
                  <label className="pr-label" htmlFor="address">{t('Street Address')}</label>
                  <input id="address" type="text" className="pr-input" name="address" />
                </div>
                <div className="pr-form-row-2">
                  <div className="pr-field">
                    <label className="pr-label" htmlFor="city">{t('City')} *</label>
                    <input id="city" type="text" className="pr-input" name="city" required />
                    {err('city')}
                  </div>
                  <div className="pr-field">
                    <label className="pr-label" htmlFor="district">{t('State')}</label>
                    <input id="district" type="text" className="pr-input" name="district" />
                  </div>
                </div>
                <div className="pr-form-row-2">
                  <div className="pr-field">
                    <label className="pr-label" htmlFor="post_code">{t('Postcode/Zip')}</label>
                    <input id="post_code" type="text" className="pr-input" name="post_code" />
                  </div>
                  <div className="pr-field">
                    <label className="pr-label" htmlFor="country">{t('Country')} *</label>
                    <input id="country" type="text" className="pr-input" name="country" required />
                    {err('country')}
                  </div>
                </div>
              </div>

              <div className="pr-card">
                <h3 style={{ margin: '0 0 18px', fontSize: '1.25rem', fontWeight: 800 }}>{t('Package Summary')}</h3>
                <ul className="pr-summary-list">
                  <li><span>{t('Package')}</span><strong>{pkg.title}</strong></li>
                  <li><span>{t('Start Date')}</span><strong>{page.start_date}</strong></li>
                  <li><span>{t('Expiry Date')}</span><strong>{page.status === 'trial' || pkg.term !== 'lifetime' ? page.expire_date : t('Lifetime')}</strong></li>
                  {page.coupon_applied && (
                    <>
                      <li><span>{t('Package Price')}</span><strong>{freePrice()}</strong></li>
                      <li><span>{t('Discount')}</span><strong style={{ color: '#059669' }}>- {page.coupon_amount}</strong></li>
                    </>
                  )}
                </ul>
                <div className="pr-summary-total">
                  <span>{t('Total')}</span>
                  <span>{page.coupon_applied ? totalAfterDiscount() : freePrice()}</span>
                </div>

                {pkg.price > 0 && page.status !== 'trial' && (
                  page.coupon_applied ? (
                    <div className="pr-alert-ok">{t('Coupon already applied')}</div>
                  ) : (
                    <div className="pr-coupon-row">
                      <input type="text" className="pr-input" name="coupon" placeholder={t('Enter Coupon Code Here')} />
                      <button type="button" className="pr-btn pr-btn-secondary" onClick={applyCoupon}>{t('Apply')}</button>
                    </div>
                  )
                )}

                {!isFree && (
                  <div className="pr-field">
                    <label className="pr-label" htmlFor="payment-gateway">{t('Payment Method')}</label>
                    <select id="payment-gateway" className="pr-select" value={selectedMethod} onChange={changeMethod}>
                      <option value="" disabled>{t('Choose an option')}</option>
                      {(page.payment_methods || []).map((name) => (
                        <option key={name} value={name}>{t(name)}</option>
                      ))}
                    </select>
                    {err('payment_method')}
                  </div>
                )}

                {selectedMethod === 'Stripe' && (
                  <div className="pr-field">
                    <div id="stripe-element" ref={stripeRef} className="pr-input" />
                    {stripeError && <p className="pr-field-error">{stripeError}</p>}
                  </div>
                )}

                {selectedMethod === 'Authorize.net' && (
                  <div className="pr-form-row-2">
                    <input className="pr-input" type="text" id="anetCardNumber" placeholder={t('Card Number')} />
                    <input className="pr-input" type="text" id="anetExpMonth" placeholder={t('Expire Month')} />
                    <input className="pr-input" type="text" id="anetExpYear" placeholder={t('Expire Year')} />
                    <input className="pr-input" type="text" id="anetCardCode" placeholder={t('Card Code')} />
                    {anetErrors.map((e2, i) => <p className="pr-field-error" key={i}>{e2}</p>)}
                  </div>
                )}

                {instructions && (
                  <div style={{ marginBottom: 16 }}>
                    <div className="pr-prose" dangerouslySetInnerHTML={{ __html: DOMPurify.sanitize(instructions.instructions || '') }} />
                    {instructions.description != null && <p className="pr-prose">{instructions.description}</p>}
                    {instructions.is_receipt === 1 && (
                      <div className="pr-field">
                        <label className="pr-label">{t('Receipt')} *</label>
                        <input type="file" name="receipt" className="pr-input" required />
                      </div>
                    )}
                    {err('receipt')}
                  </div>
                )}

                <button id="confirmBtn" className="pr-btn pr-btn-primary pr-btn-lg" style={{ width: '100%' }} type="submit">
                  {t('Confirm')}
                </button>
              </div>
            </div>
          </form>
        </div>
      </section>
    </Layout>
  );
}
