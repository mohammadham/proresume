import React, { useEffect, useState } from 'react';
import { api, absoluteUrl, csrfHeader, routeUrl } from '../api';
import { toast } from '../utils';
import { useBootstrap } from '../store-hooks';

export function Footer() {
  const { data, t } = useBootstrap();
  const bs = data.bs || {};
  const [email, setEmail] = useState('');
  const [err, setErr] = useState('');
  const [sending, setSending] = useState(false);

  function subscribe(e) {
    e.preventDefault();
    if (sending) return;
    setSending(true);
    const fd = new FormData();
    fd.append('email', email);
    fetch(api('/api/front/subscribe'), {
      method: 'POST',
      body: fd,
      credentials: 'same-origin',
      headers: csrfHeader(),
    })
      .then((r) => r.json())
      .then((d) => {
        if (d.errors) {
          setErr(d.errors.email && d.errors.email[0]);
        } else {
          toast.success(d.message);
          setEmail('');
          setErr('');
        }
      })
      .catch(() => setErr(t('Something went wrong.')))
      .finally(() => setSending(false));
  }

  return (
    <footer className="pr-footer">
      {bs.footer_top === 1 && (
        <div className="pr-footer-top">
          <div className="pr-container">
            <div className="pr-footer-grid">
              <div>
                <a href={routeUrl('/')} className="pr-footer-logo">
                  {bs.footer_logo ? (
                    <img src={absoluteUrl(`assets/front/img/${bs.footer_logo}`)} alt={bs.website_title || 'Logo'} />
                  ) : (
                    <span className="pr-brand-text" style={{ color: '#fff' }}>{bs.website_title || 'ProResume'}</span>
                  )}
                </a>
                {bs.footer_text && <p className="pr-footer-desc">{bs.footer_text}</p>}
                {(data.socials || []).length > 0 && (
                  <ul className="pr-footer-socials">
                    {(data.socials || []).map((social, i) => (
                      <li key={i}>
                        <a href={social.url} target="_blank" rel="noopener noreferrer" aria-label={social.icon || 'social'}>
                          <i className={social.icon} />
                        </a>
                      </li>
                    ))}
                  </ul>
                )}
              </div>

              <div>
                <h4 className="pr-footer-title">{bs.useful_links_title || t('Useful Links')}</h4>
                <ul className="pr-footer-links">
                  {(data.ulinks || []).map((ulink, i) => (
                    <li key={i}>
                      <a href={ulink.url}>{ulink.name}</a>
                    </li>
                  ))}
                </ul>
              </div>

              <div>
                <h4 className="pr-footer-title">{bs.newsletter_title || t('Newsletter')}</h4>
                {bs.newsletter_subtitle && <p className="pr-footer-desc">{bs.newsletter_subtitle}</p>}
                <form className="pr-newsletter-form" onSubmit={subscribe}>
                  <input
                    type="email"
                    placeholder={t('Enter Your Email')}
                    aria-label={t('Enter Your Email')}
                    name="email"
                    value={email}
                    onChange={(e) => setEmail(e.target.value)}
                    required
                  />
                  <button className="pr-newsletter-btn" type="submit" disabled={sending} aria-label={t('Subscribe')}>
                    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2">
                      <path d="M5 12h14M13 6l6 6-6 6" strokeLinecap="round" strokeLinejoin="round" />
                    </svg>
                  </button>
                </form>
                {err && <p style={{ color: '#fca5a5', fontSize: '0.82rem', margin: '8px 0 0' }}>{err}</p>}
              </div>
            </div>
          </div>
        </div>
      )}

      <div className="pr-footer-bottom">
        <div className="pr-container">
          <div className="pr-footer-bottom-inner">
            {bs.copyright_section === 1 && (
              <div className="summernote-content" dangerouslySetInnerHTML={{ __html: bs.copyright_text || '' }} />
            )}
            {bs.enamad && bs.enamad.status === 1 && bs.enamad.site_id && <EnamadSeal enamad={bs.enamad} />}
          </div>
        </div>
      </div>

      {bs.watermark && bs.watermark.status === 1 && <WatermarkBadge wm={bs.watermark} />}
    </footer>
  );
}

function WatermarkBadge({ wm }) {
  const href = wm.url && /^https?:\/\//i.test(wm.url) ? wm.url : '#';
  const imgSrc = wm.image ? absoluteUrl(`assets/front/img/${wm.image}`) : null;
  return (
    <div style={{ position: 'fixed', bottom: 20, insetInlineEnd: 20, zIndex: 990, opacity: 0.85 }}>
      {imgSrc ? (
        <a href={href} target="_blank" rel="noopener noreferrer">
          <img src={imgSrc} alt={wm.text || 'Watermark'} style={{ maxWidth: 110, height: 'auto', borderRadius: 10, boxShadow: '0 6px 18px rgba(15,23,42,0.18)' }} />
        </a>
      ) : wm.text ? (
        <a
          href={href}
          target="_blank"
          rel="noopener noreferrer"
          style={{
            display: 'inline-block',
            padding: '7px 14px',
            background: '#0f766e',
            color: '#fff',
            borderRadius: 999,
            fontSize: 12,
            fontWeight: 600,
            textDecoration: 'none',
            boxShadow: '0 6px 18px rgba(15,23,42,0.18)',
          }}
        >
          {wm.text}
        </a>
      ) : null}
    </div>
  );
}

function EnamadSeal({ enamad }) {
  const siteId = String(enamad.site_id || '').trim();
  const [status, setStatus] = useState('idle');

  const q = `id=${encodeURIComponent(siteId)}${enamad.code ? `&Code=${encodeURIComponent(enamad.code)}` : ''}`;
  const logoQ = `${q}&type=${encodeURIComponent(enamad.logo_type || 'auto')}`;
  const logoUrl = `https://trustseal.enamad.ir/logo.aspx?${logoQ}`;

  useEffect(() => {
    if (!siteId || siteId === 'RESTORE-CANARY') {
      setStatus('err');
      return undefined;
    }
    let cancelled = false;
    const probe = new Image();
    probe.referrerPolicy = 'origin';
    probe.onload = () => {
      if (!cancelled && probe.naturalWidth > 0) setStatus('ok');
      else if (!cancelled) setStatus('err');
    };
    probe.onerror = () => {
      if (!cancelled) setStatus('err');
    };
    probe.src = logoUrl;
    return () => {
      cancelled = true;
    };
  }, [siteId, logoUrl]);

  if (status !== 'ok') return null;

  return (
    <a
      className="pr-enamad-box"
      href={`https://trustseal.enamad.ir/?${q}`}
      target="_blank"
      rel="noopener noreferrer"
      referrerPolicy="origin"
      title="نماد اعتماد الکترونیک"
    >
      <img
        src={logoUrl}
        alt="نماد اعتماد الکترونیک"
        referrerPolicy="origin"
      />
      <span>نماد اعتماد الکترونیک</span>
    </a>
  );
}
