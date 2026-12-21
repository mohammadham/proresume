import React, { useEffect, useState } from 'react';
import { useParams } from 'react-router-dom';
import { api, routeUrl, absoluteUrl, csrfHeader } from '../api';
import { useBootstrap } from '../store-hooks';
import { Layout } from '../components/Layout';
import { Recaptcha } from '../components/Recaptcha';

export function Register() {
  const { data, t } = useBootstrap();
  const [page, setPage] = useState(null);
  const [errors, setErrors] = useState({});
  const [submitting, setSubmitting] = useState(false);

  useEffect(() => {
    const parts = window.location.pathname.split('/').filter(Boolean);
    const i = parts.indexOf('step-1');
    const status = parts[i + 1];
    const id = parts[i + 2];
    fetch(api(`/api/front/register/${status}/${id}`), { credentials: 'same-origin' })
      .then((r) => r.json())
      .then((d) => {
        if (d.redirect) {
          window.location.href = d.redirect;
          return;
        }
        setPage(d);
        document.title = `${(data.bs && data.bs.website_title) || ''} - ${d.package.title}`;
      });
  }, []);

  if (page && !page.registration_open) {
    return (
      <Layout title={page.package.title} breadcrumbTitle={page.package.title}>
        <section className="user-form-section pt-120 pb-120">
          <div className="container">
            <div className="row">
              <div className="col-12 text-center">
                <img src={absoluteUrl(`assets/front/img/${page.deactive_img}`)} className="img-fluid" alt="" />
                <h5 className="mt-50">{page.deactive_text}</h5>
              </div>
            </div>
          </div>
        </section>
      </Layout>
    );
  }

  if (!page) return <Layout><div style={{ minHeight: '60vh' }} /></Layout>;

  const bs = data.bs || {};

  function submit(e) {
    e.preventDefault();
    setSubmitting(true);
    const fd = new FormData(e.target);
    fetch(api('/api/front/register'), { method: 'POST', body: fd, credentials: 'same-origin', headers: csrfHeader() })
      .then(async (r) => {
        const d = await r.json();
        setSubmitting(false);
        if (d.errors) {
          setErrors(d.errors);
        } else if (d.next) {
          window.location.href = d.next;
        }
      })
      .catch(() => {
        setSubmitting(false);
        window.toastr && window.toastr.error(t('Something went wrong'));
      });
  }

  return (
    <Layout title={page.package.title} breadcrumbTitle={page.package.title}>
      <section className="user-form-section pt-120 pb-120">
        <div className="container">
          <div className="row justify-content-center">
            <div className="col-lg-8">
              <div className="user-form">
                <form onSubmit={submit} encType="multipart/form-data">
                  <div className="form_group">
                    <span>{t('Username')} *</span>
                    <input type="text" className="form_control" name="username" placeholder={t('Username')} required />
                    {page.hasSubdomain && (
                      <p className="mb-0">
                        {t('Your subdomain based profile URL will be:')}{' '}
                        <strong className="text-primary">
                          <span id="username">{'{username}'}</span>.{page.website_host}
                        </strong>
                      </p>
                    )}
                    <UsernameAvailability />
                    {errors.username && <p className="text-danger mb-2 mt-2">{errors.username[0]}</p>}
                  </div>
                  <div className="form_group">
                    <span>{t('Email address')} *</span>
                    <input type="email" className="form_control" name="email" placeholder={t('Email address')} required />
                    {errors.email && <p className="text-danger mb-2 mt-2">{errors.email[0]}</p>}
                  </div>
                  <div className="form_group">
                    <span>{t('Password')} *</span>
                    <input type="password" className="form_control" name="password" placeholder={t('Password')} required />
                    {errors.password && <p className="text-danger mb-2 mt-2">{errors.password[0]}</p>}
                  </div>
                  <div className="form_group">
                    <span>{t('Confirm Password')} *</span>
                    <input id="password-confirm" type="password" className="form_control" placeholder={t('Confirm Password')} name="password_confirmation" required autoComplete="new-password" />
                  </div>
                  {page.status && page.id && (
                    <div>
                      <input type="hidden" name="status" value={page.status} />
                      <input type="hidden" name="id" value={page.id} />
                    </div>
                  )}
                  <div className="form_group mt-5">
                    <button type="submit" className="main-btn" disabled={submitting}>{t('continue')}</button>
                  </div>
                </form>
              </div>
            </div>
          </div>
        </div>
      </section>
    </Layout>
  );
}

function UsernameAvailability() {
  const [message, setMessage] = useState('');
  const debounce = React.useRef(null);

  function check(username) {
    if (!username) { setMessage(''); return; }
    fetch(api(`/api/front/check-username/${encodeURIComponent(username)}`), { credentials: 'same-origin' })
      .then((r) => r.json())
      .then((taken) => setMessage(taken === true ? 'This username is already taken.' : ''));
  }

  return (
    <React.Fragment>
      <p className="text-danger mb-0" id="usernameAvailable">{message}</p>
      <script
        dangerouslySetInnerHTML={{
          __html: `
            (function(){
              var input = document.querySelector("input[name='username']");
              if(!input) return;
              input.addEventListener('change', function(){
                window.__checkUsername && window.__checkUsername(input.value);
              });
            })();
          `,
        }}
      />
      <Watcher onChange={check} />
    </React.Fragment>
  );
}

function Watcher({ onChange }) {
  React.useEffect(() => {
    window.__checkUsername = onChange;
    return () => { delete window.__checkUsername; };
  }, [onChange]);
  return null;
}

export function Login() {
  const { data, t } = useBootstrap();
  const bs = data.bs || {};

  function submit(e) {
    e.preventDefault();
    const fd = new FormData(e.target);
    fetch(routeUrl('/login'), {
      method: 'POST',
      body: fd,
      credentials: 'same-origin',
      headers: csrfHeader(),
    })
      .then(async (r) => ({ ok: r.ok, data: await r.json().catch(() => ({})) }))
      .then(({ ok, data: d }) => {
        if (ok && d && d.ok) {
          window.location.href = d.redirect || routeUrl('/');
          return;
        }
        if (d && (d.message || d.errors)) {
          const first = d.errors ? Object.values(d.errors)[0] : null;
          window.toastr && window.toastr.error(d.message || (Array.isArray(first) ? first[0] : first));
        }
      })
      .catch(() => window.toastr && window.toastr.error(t('Credentials Does not Match')));
  }

  return (
    <Layout title="Login" breadcrumbTitle="Login">
      <section className="user-form-section pt-120 pb-120">
        <div className="container">
          <div className="row justify-content-center">
            <div className="col-lg-8">
              <div className="user-form">
                <div className="title">
                  <h3>{t('login')}</h3>
                </div>
                <form onSubmit={submit} encType="multipart/form-data">
                  <div className="form_group">
                    <span>{t('Email Address')}*</span>
                    <input type="email" name="email" className="form_control" />
                    {data.flash && data.flash.login_err && <p className="text-danger mb-2 mt-2">{data.flash.login_err}</p>}
                  </div>
                  <div className="form_group">
                    <span>{t('Password')} *</span>
                    <input type="password" name="password" className="form_control" />
                  </div>
                  {Number(bs.is_recaptcha) === 1 && (
                    <div className="form_group">
                      <Recaptcha siteKey={bs.recaptcha_site_key} />
                    </div>
                  )}
                  <div className="form_group d-sm-flex justify-content-between">
                    <div>
                      <a href={routeUrl('/password/reset')}>{t('Lost your password')}?</a>
                    </div>
                    <div>
                      <span>
                        {t("Don't have an account?")} <a className="btn-link" href={routeUrl('/pricing')}>{t('Click Here')}</a> {t('to Signup')}
                      </span>
                    </div>
                  </div>
                  <div className="form_group">
                    <button className="main-btn">{t('LOG IN')}</button>
                  </div>
                </form>
              </div>
            </div>
          </div>
        </div>
      </section>
    </Layout>
  );
}

export function ForgotPassword() {
  const { t } = useBootstrap();
  const [email, setEmail] = useState('');
  const [status, setStatus] = useState('');
  const [err, setErr] = useState('');
  const [busy, setBusy] = useState(false);

  function submit(e) {
    e.preventDefault();
    setBusy(true);
    setErr('');
    setStatus('');
    const fd = new FormData();
    fd.append('email', email);
    fetch(routeUrl('/password/email'), {
      method: 'POST',
      body: fd,
      credentials: 'same-origin',
      headers: csrfHeader(),
    })
      .then(async (r) => ({ ok: r.ok, data: await r.json().catch(() => ({})) }))
      .then(({ ok, data: d }) => {
        if (ok && d && d.ok) {
          setStatus(d.message || t('We have emailed your password reset link!'));
          window.toastr && window.toastr.success(d.message || t('We have emailed your password reset link!'));
          return;
        }
        setErr((d && d.message) || t('Something went wrong'));
      })
      .catch(() => setErr(t('Something went wrong')))
      .finally(() => setBusy(false));
  }

  return (
    <Layout title="Reset Password" breadcrumbTitle="Reset Password">
      <section className="user-form-section pt-120 pb-120">
        <div className="container">
          <div className="row justify-content-center">
            <div className="col-lg-8">
              <div className="user-form">
                <div className="title">
                  <h3>{t('Reset Password')}</h3>
                </div>
                {status && <div className="alert alert-success" role="alert">{status}</div>}
                <form onSubmit={submit}>
                  <div className="form_group">
                    <span>{t('Email Address')}*</span>
                    <input type="email" name="email" className="form_control" value={email} onChange={(e) => setEmail(e.target.value)} required />
                    {err && <p className="text-danger mb-2 mt-2">{err}</p>}
                  </div>
                  <div className="form_group">
                    <button className="main-btn" disabled={busy}>{t('Send Password Reset Link')}</button>
                  </div>
                </form>
              </div>
            </div>
          </div>
        </div>
      </section>
    </Layout>
  );
}

export function ResetPassword() {
  const { token, email: routeEmail } = useParams();
  const { t } = useBootstrap();
  const [email, setEmail] = useState(routeEmail ? decodeURIComponent(routeEmail) : '');
  const [password, setPassword] = useState('');
  const [confirmation, setConfirmation] = useState('');
  const [err, setErr] = useState('');
  const [busy, setBusy] = useState(false);

  function submit(e) {
    e.preventDefault();
    setBusy(true);
    setErr('');
    const fd = new FormData();
    fd.append('token', token || '');
    fd.append('email', email);
    fd.append('password', password);
    fd.append('password_confirmation', confirmation);
    fetch(routeUrl('/password/reset'), {
      method: 'POST',
      body: fd,
      credentials: 'same-origin',
      headers: csrfHeader(),
    })
      .then(async (r) => ({ ok: r.ok, data: await r.json().catch(() => ({})) }))
      .then(({ ok, data: d }) => {
        if (ok && d && d.ok) {
          window.location.href = d.redirect || routeUrl('/login');
          return;
        }
        setErr((d && d.message) || t('Something went wrong'));
      })
      .catch(() => setErr(t('Something went wrong')))
      .finally(() => setBusy(false));
  }

  return (
    <Layout title="Reset Password" breadcrumbTitle="Reset Password">
      <section className="user-form-section pt-120 pb-120">
        <div className="container">
          <div className="row justify-content-center">
            <div className="col-lg-8">
              <div className="user-form">
                <div className="title">
                  <h3>{t('Reset Password')}</h3>
                </div>
                <form onSubmit={submit}>
                  <div className="form_group">
                    <span>{t('Email Address')}*</span>
                    <input type="email" name="email" className="form_control" value={email} onChange={(e) => setEmail(e.target.value)} required />
                  </div>
                  <div className="form_group">
                    <span>{t('Password')}*</span>
                    <input type="password" name="password" className="form_control" value={password} onChange={(e) => setPassword(e.target.value)} required />
                  </div>
                  <div className="form_group">
                    <span>{t('Confirm password')}*</span>
                    <input type="password" name="password_confirmation" className="form_control" value={confirmation} onChange={(e) => setConfirmation(e.target.value)} required />
                    {err && <p className="text-danger mb-2 mt-2">{err}</p>}
                  </div>
                  <div className="form_group">
                    <button className="main-btn" disabled={busy}>{t('Reset Password')}</button>
                  </div>
                </form>
              </div>
            </div>
          </div>
        </div>
      </section>
    </Layout>
  );
}
