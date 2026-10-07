import React, { useEffect, useRef, useState } from 'react';
import { api, routeUrl, getCookie, csrfHeader } from '../api';
import { useBootstrap } from '../store-hooks';
import { Layout } from '../components/Layout';

export function Checkout() {
  const { data, t } = useBootstrap();
  const [page, setPage] = useState(null);
  const [errors, setErrors] = useState({});
  const [selectedMethod, setSelectedMethod] = useState('');
  const [instructions, setInstructions] = useState(null);
  const [receiptRequired, setReceiptRequired] = useState(false);
  const [stripeReady, setStripeReady] = useState(false);
  const [anetReady, setAnetReady] = useState(false);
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

  // Load the Stripe / Accept.js scripts once the summary is known.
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

  // Mount the Stripe card element.
  useEffect(() => {
    if (!stripeReady || !stripeRef.current || cardRef.current || !window.Stripe) return;
    const stripe = window.Stripe(page.stripe_key);
    const elements = stripe.elements();
    cardRef.current = elements.create('card', {
      style: {
        base: {
          iconColor: '#454545', color: '#454545', fontWeight: 500, lineHeight: '50px',
          fontSmoothing: 'antialiased', backgroundColor: '#f2f2f2',
          ':-webkit-autofill': { color: '#454545' },
          '::placeholder': { color: '#454545' },
        },
      },
    });
    cardRef.current.mount(stripeRef.current);
  }, [stripeReady, page]);

  if (!page) return <Layout title="Checkout" breadcrumbTitle="Checkout"><div style={{ minHeight: '60vh' }} /></Layout>;
  if (page.redirect) {
    window.location.href = page.redirect;
    return <Layout title="Checkout" breadcrumbTitle="Checkout"><div style={{ minHeight: '60vh' }} /></Layout>;
  }

  const pkg = page.package;

  function freePrice() {
    if (page.status === 'trial') return `${t('Free')} (${pkg.trial_days} days)`;
    if (pkg.price == 0) return t('Free');
    return pkg.price_formatted;
  }

  function totalAfterDiscount() {
    if (page.status === 'trial') return `${t('Free')} (${pkg.trial_days} days)`;
    if (pkg.price == 0) return t('Free');
    return pkg.price_formatted.replace(String(pkg.price), String(pkg.price - page.coupon_amount));
  }

  function applyCoupon(e) {
    e.preventDefault();
    const code = e.target.closest('.input-group').querySelector("input[name='coupon']").value;
    const fd = new FormData();
    fd.append('coupon', code);
    fd.append('package_id', pkg.id);
    fetch(api('/api/front/coupon'), { method: 'POST', body: fd, credentials: 'same-origin', headers: csrfHeader() })
      .then((r) => r.json())
      .then((d) => {
        if (d.status === 'success') {
          window.toastr && window.toastr.success(t('Coupon applied successfully'));
          window.location.reload();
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
      fetch(page.instructions_url, { method: 'POST', body: fd, credentials: 'same-origin', headers: { 'X-CSRF-TOKEN': getCsrf() } })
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
        fetch(page.submit_url, { method: 'POST', body: fd, credentials: 'same-origin', headers: { 'X-CSRF-TOKEN': getCsrf() } }).then(afterSend);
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
          const translations = {
            'Please provide valid credit card number.': t('Please provide valid credit card number'),
            'Please provide valid expiration year.': t('Please provide valid expiration year'),
            'Please provide valid expiration month.': t('Please provide valid expiration month'),
            'Expiration date must be in the future.': t('Expiration date must be in the future'),
            'Please provide valid CVV.': t('Please provide valid CVV'),
          };
          setAnetErrors(response.messages.message.map((m) => translations[m.text] || m.text));
          return;
        }
        fd.set('opaqueDataDescriptor', response.opaqueData.dataDescriptor);
        fd.set('opaqueDataValue', response.opaqueData.dataValue);
        fetch(page.submit_url, { method: 'POST', body: fd, credentials: 'same-origin', headers: { 'X-CSRF-TOKEN': getCsrf() } }).then(afterSend);
      });
    } else {
      fetch(page.submit_url, { method: 'POST', body: fd, credentials: 'same-origin', headers: { 'X-CSRF-TOKEN': getCsrf() } }).then(afterSend);
    }
  }

  function getCsrf() {
    const m = document.querySelector('meta[name="csrf-token"]');
    return m ? m.getAttribute('content') : '';
  }

  const err = (field) => errors[field] && <span className="error"><strong>{errors[field][0]}</strong></span>;

  return (
    <Layout title="Checkout" breadcrumbTitle="Checkout">
      <link rel="stylesheet" href={api('/assets/front/css/checkout.css')} />
      <section className="saas_checkout pt-150 pb-110">
        <div className="container">
          <form ref={formRef} onSubmit={submit} encType="multipart/form-data" id="my-checkout-form">
            <div className="row">
              <div className="col-lg-6">
                <div className="section_title mb-30">
                  <h3>{t('Billing Details')}</h3>
                </div>
                <div className="billing_form mb-40">
                  <div className="row">
                    <input type="hidden" name="username" value={page.username} />
                    <input type="hidden" name="password" value={page.password} />
                    <input type="hidden" name="package_type" value={page.status} />
                    <input type="hidden" name="email" value={page.email} />
                    <input type="hidden" name="price" value={page.status === 'trial' ? 0 : pkg.price - page.coupon_amount} />
                    <input type="hidden" name="package_id" value={page.id} />
                    <input type="hidden" name="payment_method" id="payment" value={selectedMethod} />
                    <input type="hidden" name="trial_days" id="trial_days" value={pkg.trial_days} />
                    <input type="hidden" name="start_date" value={page.start_date} />
                    <input type="hidden" name="expire_date" value={page.expire_date} />

                    <div className="col-lg-6">
                      <div className="form_group">
                        <label htmlFor="first_name">{t('First Name')}*</label>
                        <input id="first_name" type="text" className="form_control" name="first_name" placeholder={t('First Name')} required />
                        {err('first_name')}
                      </div>
                    </div>
                    <div className="col-lg-6">
                      <div className="form_group">
                        <label htmlFor="last_name">{t('Last Name')}*</label>
                        <input id="last_name" type="text" className="form_control" name="last_name" placeholder={t('Last Name')} required />
                        {err('last_name')}
                      </div>
                    </div>
                    <div className="col-lg-12">
                      <div className="form_group">
                        <label htmlFor="phone">{t('Phone Number')}*</label>
                        <input id="phone" type="text" className="form_control" name="phone" placeholder={t('Phone Number')} required />
                        {err('phone')}
                      </div>
                    </div>
                    <div className="col-lg-6">
                      <div className="form_group">
                        <label htmlFor="email">{t('Email Address')}*</label>
                        <input id="email" type="email" className="form_control" name="email" value={page.email} disabled readOnly />
                        {err('email')}
                      </div>
                    </div>
                    <div className="col-lg-6">
                      <div className="form_group">
                        <label htmlFor="company_name">{t('Company Name')}</label>
                        <input id="company_name" type="text" className="form_control" name="company_name" placeholder={t('Company Name')} />
                        {err('company_name')}
                      </div>
                    </div>
                    <div className="col-lg-12">
                      <div className="form_group">
                        <label htmlFor="address">{t('Street Address')}</label>
                        <input id="address" type="text" className="form_control" name="address" placeholder={t('Street Address')} />
                        {err('address')}
                      </div>
                    </div>
                    <div className="col-lg-6">
                      <div className="form_group">
                        <label htmlFor="city">{t('City')} *</label>
                        <input id="city" type="text" className="form_control" name="city" placeholder={t('City')} required />
                        {err('city')}
                      </div>
                    </div>
                    <div className="col-lg-6">
                      <div className="form_group">
                        <label htmlFor="district">{t('State')}</label>
                        <input id="district" type="text" className="form_control" name="district" placeholder={t('State')} />
                        {err('district')}
                      </div>
                    </div>
                    <div className="col-lg-6">
                      <div className="form_group">
                        <label htmlFor="post_code">{t('Postcode/Zip')}</label>
                        <input id="post_code" type="text" className="form_control" name="post_code" placeholder={t('Post Code')} />
                        {err('post_code')}
                      </div>
                    </div>
                    <div className="col-lg-6">
                      <div className="form_group">
                        <label htmlFor="country">{t('Country')} *</label>
                        <input id="country" type="text" className="form_control" name="country" placeholder={t('Country')} required />
                        {err('country')}
                      </div>
                    </div>
                  </div>
                </div>
              </div>

              <div className="col-lg-6">
                <div className="order_wrap_box mb-40">
                  <div id="couponReload">
                    <div className="order_product_info mb-30 mt-30">
                      <h3>{t('Package Summary')}</h3>
                      <div className="order_list_info">
                        <ul>
                          <li>{t('Package')} <span>{pkg.title}</span></li>
                          <li>{t('Start Date')} <span>{page.start_date}</span></li>
                          <li>{t('Expiry Date')} <span>{page.status === 'trial' || pkg.term !== 'lifetime' ? page.expire_date : t('Lifetime')}</span></li>
                        </ul>
                      </div>
                      <div className="order_list_bottom">
                        <ul>
                          <li><span>{t('Total')}</span></li>
                          <li>
                            <span className="price">{freePrice()}</span>
                          </li>
                        </ul>
                      </div>
                    </div>

                    {page.coupon_applied && (
                      <React.Fragment>
                        <li>
                          <span>{t('Package Price')}</span>
                          <span className="price">{freePrice()}</span>
                        </li>
                        <li>
                          <span>{t('Discount')}</span>
                          <span className="price text-success">- {page.coupon_amount}</span>
                        </li>
                        <li className="border-0">
                          <span>{t('Total')}</span>
                          <span className="price">{totalAfterDiscount()}</span>
                        </li>
                      </React.Fragment>
                    )}

                    {pkg.price > 0 && page.status !== 'trial' && (
                      page.coupon_applied ? (
                        <div className="alert alert-success">{t('Coupon already applied')}</div>
                      ) : (
                        <div className="row">
                          <div className="col-12">
                            <div className="input-group mb-3">
                              <input type="text" className="form-control form-control-lg" name="coupon" placeholder={t('Enter Coupon Code Here')} />
                              <div className="input-group-append">
                                <span className="input-group-text coupon-apply" id="basic-addon2" onClick={applyCoupon}>{t('Apply')}</span>
                              </div>
                            </div>
                          </div>
                        </div>
                      )
                    )}

                    {!isFree && (
                      <div className="order_payment_box">
                        <h3>{t('Payment Method')}</h3>
                        <div className="form_group">
                          <select id="payment-gateway" className="selected-payment-gateway" value={selectedMethod} onChange={changeMethod}>
                            <option value="" selected disabled>{t('Choose an option')}</option>
                            {(page.payment_methods || []).map((name) => (
                              <option key={name} value={name}>{t(name)}</option>
                            ))}
                          </select>
                          {err('payment_method')}
                        </div>
                      </div>
                    )}
                  </div>

                  {selectedMethod === 'Stripe' && (
                    <React.Fragment>
                      <div id="stripe-element" style={{ marginTop: 70 }} className="mb-2" ref={stripeRef} />
                      <div id="stripe-errors" className="pb-2" role="alert">{stripeError}</div>
                    </React.Fragment>
                  )}

                  {selectedMethod === 'Authorize.net' && (
                    <div className="row gateway-details py-3" id="tab-anet">
                      <div className="col-lg-6">
                        <div className="form_group mb-3">
                          <input className="form_control" type="text" id="anetCardNumber" placeholder={t('Card Number')} />
                        </div>
                      </div>
                      <div className="col-lg-6 mb-3">
                        <div className="form_group">
                          <input className="form_control" type="text" id="anetExpMonth" placeholder={t('Expire Month')} />
                        </div>
                      </div>
                      <div className="col-lg-6">
                        <div className="form_group">
                          <input className="form_control" type="text" id="anetExpYear" placeholder={t('Expire Year')} />
                        </div>
                      </div>
                      <div className="col-lg-6">
                        <div className="form_group">
                          <input className="form_control" type="text" id="anetCardCode" placeholder={t('Card Code')} />
                        </div>
                      </div>
                      {anetErrors.length > 0 && (
                        <ul id="anetErrors">
                          {anetErrors.map((e2, i) => <li className="text-danger" key={i}>{e2}</li>)}
                        </ul>
                      )}
                    </div>
                  )}

                  <div>
                    <div id="instructions">
                      {instructions && (
                        <React.Fragment>
                          <div className="gateway-desc" dangerouslySetInnerHTML={{ __html: instructions.instructions || '' }} />
                          {instructions.description != null && (
                            <div className="gateway-desc"><p>{instructions.description}</p></div>
                          )}
                          {instructions.is_receipt === 1 && (
                            <div className="form-element mb-2">
                              <label>{t('Receipt')}<span>*</span></label>
                              <br />
                              <input type="file" name="receipt" className="file-input" required />
                              <p className="mb-0 text-warning">** {t('Receipt image must be')} .jpg / .jpeg / .png</p>
                            </div>
                          )}
                        </React.Fragment>
                      )}
                    </div>
                    {err('receipt')}
                  </div>

                  <div className="text-center">
                    <button id="confirmBtn" className="main-btn" style={{ marginTop: 20, width: '100%' }} type="submit">
                      {t('Confirm')}
                    </button>
                  </div>
                </div>
              </div>
            </div>
          </form>
        </div>
      </section>
    </Layout>
  );
}
