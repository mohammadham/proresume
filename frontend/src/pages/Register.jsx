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
        <section className="pr-section">
          <div className="pr-container" style={{ textAlign: 'center' }}>
            {page.deactive_img && <img src={absoluteUrl(`assets/front/img/${page.deactive_img}`)} alt="" style={{ maxWidth: 320, marginBottom: 20 }} />}
            <h3>{page.deactive_text}</h3>
          </div>
        </section>
      </Layout>
    );
  }

  if (!page) {
    return <Layout><section className="pr-section"><div className="pr-container" style={{ minHeight: '50vh' }} /></section></Layout>;
  }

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
      <section className="pr-section">
        <div className="pr-container">
          <div className="pr-auth-wrap is-wide">
            <div className="pr-card">
              <div className="pr-auth-head">
                <h2>{page.package.title}</h2>
                <p>{t('Create your account to continue')}</p>
              </div>
              <form onSubmit={submit} encType="multipart/form-data">
                <div className="pr-field">
                  <label className="pr-label" htmlFor="reg-username">{t('Username')} *</label>
                  <input id="reg-username" type="text" className="pr-input" name="username" placeholder={t('Username')} required />
                  {page.hasSubdomain && (
                    <small style={{ color: '#64748b' }}>
                      {t('Your subdomain based profile URL will be:')}{' '}
                      <strong>{'{username}'}.{page.website_host}</strong>
                    </small>
                  )}
                  <UsernameAvailability />
                  {errors.username && <p className="pr-field-error">{errors.username[0]}</p>}
                </div>
                <div className="pr-field">
                  <label className="pr-label" htmlFor="reg-email">{t('Email address')} *</label>
                  <input id="reg-email" type="email" className="pr-input" name="email" placeholder={t('Email address')} required />
                  {errors.email && <p className="pr-field-error">{errors.email[0]}</p>}
                </div>
                <div className="pr-form-row-2">
                  <div className="pr-field">
                    <label className="pr-label" htmlFor="reg-password">{t('Password')} *</label>
                    <input id="reg-password" type="password" className="pr-input" name="password" placeholder={t('Password')} required />
                    {errors.password && <p className="pr-field-error">{errors.password[0]}</p>}
                  </div>
                  <div className="pr-field">
                    <label className="pr-label" htmlFor="password-confirm">{t('Confirm Password')} *</label>
                    <input id="password-confirm" type="password" className="pr-input" placeholder={t('Confirm Password')} name="password_confirmation" required autoComplete="new-password" />
                  </div>
                </div>
                {page.status && page.id && (
                  <>
                    <input type="hidden" name="status" value={page.status} />
                    <input type="hidden" name="id" value={page.id} />
                  </>
                )}
                <button type="submit" className="pr-btn pr-btn-primary pr-btn-lg" style={{ width: '100%' }} disabled={submitting}>
                  {t('continue')}
                </button>
              </form>
            </div>
          </div>
        </div>
      </section>
    </Layout>
  );
}

function UsernameAvailability() {
  const [message, setMessage] = useState('');

  function check(username) {
    if (!username) { setMessage(''); return; }
    fetch(api(`/api/front/check-username/${encodeURIComponent(username)}`), { credentials: 'same-origin' })
      .then((r) => r.json())
      .then((taken) => setMessage(taken === true ? 'This username is already taken.' : ''));
  }

  useEffect(() => {
    const input = document.querySelector("input[name='username']");
    if (!input) return undefined;
    const handler = () => check(input.value);
    input.addEventListener('change', handler);
    return () => input.removeEventListener('change', handler);
  }, []);

  return message ? <p className="pr-field-error" id="usernameAvailable">{message}</p> : null;
}

export function Login() {
  const { data, t } = useBootstrap();
  const bs = data.bs || {};
  const [busy, setBusy] = useState(false);

  function submit(e) {
    e.preventDefault();
    setBusy(true);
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
      .catch(() => window.toastr && window.toastr.error(t('Credentials Does not Match')))
      .finally(() => setBusy(false));
  }

  return (
    <Layout title="Login" breadcrumbTitle="Login">
      <section className="pr-section">
        <div className="pr-container">
          <div className="pr-auth-wrap">
            <div className="pr-card">
              <div className="pr-auth-head">
                <h2>{t('Login')}</h2>
              </div>
              <form onSubmit={submit} encType="multipart/form-data">
                <div className="pr-field">
                  <label className="pr-label" htmlFor="login-email">{t('Email Address')} *</label>
                  <input id="login-email" type="email" name="email" className="pr-input" required />
                  {data.flash && data.flash.login_err && <p className="pr-field-error">{data.flash.login_err}</p>}
                </div>
                <div className="pr-field">
                  <label className="pr-label" htmlFor="login-password">{t('Password')} *</label>
                  <input id="login-password" type="password" name="password" className="pr-input" required />
                </div>
                {Number(bs.is_recaptcha) === 1 && (
                  <div className="pr-field">
                    <Recaptcha siteKey={bs.recaptcha_site_key} />
                  </div>
                )}
                <div className="pr-auth-links">
                  <a href={routeUrl('/password/reset')}>
                    {/[?؟]$/.test(t('Lost your password')) ? t('Lost your password') : `${t('Lost your password')}?`}
                  </a>
                  <span>
                    {t("Don't have an account?")} <a href={routeUrl('/pricing')}>{t('Click Here')}</a>
                  </span>
                </div>
                <button className="pr-btn pr-btn-primary pr-btn-lg" style={{ width: '100%' }} disabled={busy}>
                  {t('LOG IN')}
                </button>
              </form>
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
      <section className="pr-section">
        <div className="pr-container">
          <div className="pr-auth-wrap">
            <div className="pr-card">
              <div className="pr-auth-head">
                <h2>{t('Reset Password')}</h2>
              </div>
              {status && <div className="pr-alert-ok" role="alert">{status}</div>}
              <form onSubmit={submit}>
                <div className="pr-field">
                  <label className="pr-label" htmlFor="fp-email">{t('Email Address')} *</label>
                  <input id="fp-email" type="email" name="email" className="pr-input" value={email} onChange={(e) => setEmail(e.target.value)} required />
                  {err && <p className="pr-field-error">{err}</p>}
                </div>
                <button className="pr-btn pr-btn-primary pr-btn-lg" style={{ width: '100%' }} disabled={busy}>
                  {t('Send Password Reset Link')}
                </button>
              </form>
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
      <section className="pr-section">
        <div className="pr-container">
          <div className="pr-auth-wrap">
            <div className="pr-card">
              <div className="pr-auth-head">
                <h2>{t('Reset Password')}</h2>
              </div>
              <form onSubmit={submit}>
                <div className="pr-field">
                  <label className="pr-label" htmlFor="rp-email">{t('Email Address')} *</label>
                  <input id="rp-email" type="email" name="email" className="pr-input" value={email} onChange={(e) => setEmail(e.target.value)} required />
                </div>
                <div className="pr-field">
                  <label className="pr-label" htmlFor="rp-pass">{t('Password')} *</label>
                  <input id="rp-pass" type="password" name="password" className="pr-input" value={password} onChange={(e) => setPassword(e.target.value)} required />
                </div>
                <div className="pr-field">
                  <label className="pr-label" htmlFor="rp-conf">{t('Confirm password')} *</label>
                  <input id="rp-conf" type="password" name="password_confirmation" className="pr-input" value={confirmation} onChange={(e) => setConfirmation(e.target.value)} required />
                  {err && <p className="pr-field-error">{err}</p>}
                </div>
                <button className="pr-btn pr-btn-primary pr-btn-lg" style={{ width: '100%' }} disabled={busy}>
                  {t('Reset Password')}
                </button>
              </form>
            </div>
          </div>
        </div>
      </section>
    </Layout>
  );
}
