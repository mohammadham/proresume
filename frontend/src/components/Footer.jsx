import React, { useEffect, useState } from 'react';
import DOMPurify from 'dompurify';
import { api, absoluteUrl, csrfHeader, routeUrl, safeHref } from '../api';
import { toast } from '../utils';
import { useBootstrap } from '../store-hooks';

export function SocialIcon({ iconClass = '' }) {
  const c = String(iconClass || '').toLowerCase();
  const common = { width: 16, height: 16, viewBox: '0 0 24 24', 'aria-hidden': true };

  if (c.includes('facebook')) {
    return (
      <svg {...common} fill="currentColor">
        <path d="M13.5 22v-8h2.7l.4-3h-3.1V9.1c0-.9.3-1.5 1.6-1.5h1.6V4.9c-.3 0-1.3-.1-2.4-.1-2.4 0-4 1.4-4 4.1V11H7.6v3h2.7v8h3.2z" />
      </svg>
    );
  }
  if (c.includes('x-twitter')) {
    return (
      <svg {...common} fill="currentColor">
        <path d="M18.2 3H21l-6.1 7 7.2 11h-5.6l-4.4-5.8L7 21H4.2l6.5-7.5L3.8 3h5.7l4 5.3L18.2 3zm-1 16.2h1.6L8.7 4.7H7l10.2 14.5z" />
      </svg>
    );
  }
  if (c.includes('twitter')) {
    return (
      <svg {...common} fill="currentColor">
        <path d="M21.5 6.6a7.7 7.7 0 0 1-2.2.6 3.9 3.9 0 0 0 1.7-2.1 7.7 7.7 0 0 1-2.5.9 3.9 3.9 0 0 0-6.6 3.5A11 11 0 0 1 3.9 5.5a3.9 3.9 0 0 0 1.2 5.2 3.8 3.8 0 0 1-1.8-.5v.1a3.9 3.9 0 0 0 3.1 3.8 4 4 0 0 1-1.8.1 3.9 3.9 0 0 0 3.6 2.7A7.8 7.8 0 0 1 2.5 18.5 11 11 0 0 0 19.5 9c0-.2 0-.3 0-.5a7.8 7.8 0 0 0 2-1.9z" />
      </svg>
    );
  }
  if (c.includes('instagram')) {
    return (
      <svg {...common} fill="none" stroke="currentColor" strokeWidth="2">
        <rect x="3" y="3" width="18" height="18" rx="5" />
        <circle cx="12" cy="12" r="4" />
        <circle cx="17.5" cy="6.5" r="1" fill="currentColor" stroke="none" />
      </svg>
    );
  }
  if (c.includes('linkedin')) {
    return (
      <svg {...common} fill="currentColor">
        <path d="M6.5 8.2a1.8 1.8 0 1 1 0-3.6 1.8 1.8 0 0 1 0 3.6zM5 10h3v10H5V10zm5 0h2.9v1.4h.1c.4-.8 1.4-1.6 2.9-1.6 3.1 0 3.7 2 3.7 4.7V20h-3v-4.9c0-1.2 0-2.7-1.6-2.7s-1.9 1.3-1.9 2.6V20H10V10z" />
      </svg>
    );
  }
  if (c.includes('youtube')) {
    return (
      <svg {...common} fill="currentColor">
        <path d="M21.6 7.2a2.7 2.7 0 0 0-1.9-1.9C18 4.8 12 4.8 12 4.8s-6 0-7.7.5a2.7 2.7 0 0 0-1.9 1.9A28 28 0 0 0 2 12a28 28 0 0 0 .4 4.8 2.7 2.7 0 0 0 1.9 1.9c1.7.5 7.7.5 7.7.5s6 0 7.7-.5a2.7 2.7 0 0 0 1.9-1.9A28 28 0 0 0 22 12a28 28 0 0 0-.4-4.8zM10 15.2V8.8l5.5 3.2-5.5 3.2z" />
      </svg>
    );
  }
  if (c.includes('telegram')) {
    return (
      <svg {...common} fill="currentColor">
        <path d="M20.7 4.4 3.4 11.1c-1.2.5-1.2 1.2-.2 1.5l4.4 1.4 10.3-6.5c.5-.3.9-.1.6.2l-8.3 7.5-.3 4.6c.5 0 .7-.2 1-.5l2.3-2.2 4.7 3.5c.9.5 1.5.2 1.7-.8l3-14.2c.3-1.3-.5-1.8-1.9-1.2z" />
      </svg>
    );
  }
  if (c.includes('whatsapp')) {
    return (
      <svg {...common} fill="currentColor">
        <path d="M12 2a10 10 0 0 0-8.6 15l-1.3 4.9 5-1.3A10 10 0 1 0 12 2zm5.6 14.1c-.2.6-1.4 1.2-1.9 1.3-.5.1-1.1.1-1.8-.1-.4-.1-1-.3-1.7-.6-2.9-1.3-4.8-4.2-5-4.4-.1-.2-1.2-1.6-1.2-3 0-1.5.8-2.2 1-2.5.3-.3.6-.4.8-.4h.6c.2 0 .4-.1.6.5.3.6.8 2 .9 2.2.1.1.1.3 0 .5-.1.2-.2.3-.3.5-.1.2-.3.4-.4.5-.2.2-.3.3-.1.6.2.3.7 1.3 1.6 2 1.1 1 2 1.3 2.3 1.5.3.1.5.1.7-.1.2-.2.7-.9.9-1.2.2-.3.4-.2.7-.1.3.1 1.7.8 2 .9.3.2.5.2.6.4.1.1.1.7-.2 1.3z" />
      </svg>
    );
  }
  if (c.includes('github')) {
    return (
      <svg {...common} fill="currentColor">
        <path d="M12 2C6.5 2 2 6.5 2 12a10 10 0 0 0 6.8 9.5c.5.1.7-.2.7-.5v-1.7c-2.8.6-3.4-1.3-3.4-1.3-.4-1.1-1.1-1.4-1.1-1.4-.9-.6.1-.6.1-.6 1 .1 1.5 1 1.5 1 .9 1.5 2.4 1.1 3 .8.1-.6.3-1.1.6-1.3-2.2-.3-4.6-1.1-4.6-4.9 0-1.1.4-2 1-2.7-.1-.2-.4-1.3.1-2.7 0 0 .8-.3 2.8 1a9.4 9.4 0 0 1 5 0c1.9-1.3 2.8-1 2.8-1 .5 1.4.2 2.5.1 2.7.6.7 1 1.6 1 2.7 0 3.8-2.3 4.6-4.6 4.9.4.3.7.9.7 1.9V21c0 .3.2.6.7.5A10 10 0 0 0 22 12c0-5.5-4.5-10-10-10z" />
      </svg>
    );
  }
  if (c.includes('dribbble')) {
    return (
      <svg {...common} fill="none" stroke="currentColor" strokeWidth="1.9">
        <circle cx="12" cy="12" r="9" />
        <path d="M8.6 3.7c3.2 4.3 5.2 9.4 6.6 16.5M3.5 10.6c5.8 0 11.4-.9 15.7-3.4M5 18.2c3.5-3.9 8.6-5.7 16-4.8" />
      </svg>
    );
  }
  if (c.includes('behance')) {
    return (
      <svg {...common} fill="currentColor">
        <path d="M3 7h5.2c1.9 0 3.1 1 3.1 2.6 0 1-.5 1.8-1.4 2.2 1.2.4 1.9 1.3 1.9 2.6 0 1.8-1.3 2.8-3.4 2.8H3V7zm2.1 4h2.7c.9 0 1.4-.4 1.4-1.1s-.5-1.1-1.4-1.1H5.1V11zm0 4.4h3c1 0 1.6-.4 1.6-1.2 0-.8-.6-1.2-1.6-1.2h-3v2.4zM14.7 8.4h4.8v1.4h-4.8V8.4zm2.4 1.9c2.5 0 4 1.7 4 4.4v.6h-6c.2 1.1 1 1.7 2.2 1.7.9 0 1.5-.3 1.9-.9l1.6 1c-.8 1.1-2 1.7-3.6 1.7-2.6 0-4.3-1.7-4.3-4.3s1.7-4.2 4.2-4.2zm-2 3.5h3.9c-.2-1-.9-1.7-1.9-1.7-1 0-1.8.6-2 1.7z" />
      </svg>
    );
  }
  if (c.includes('pinterest')) {
    return (
      <svg {...common} fill="currentColor">
        <path d="M12.2 3C7.1 3 4 6.5 4 10.3c0 1.8.7 3.4 2.1 4 .2.1.4 0 .4-.2l.3-1.2c0-.1 0-.2-.1-.3-.4-.5-.7-1.2-.7-2 0-2.6 2-4.9 5.2-4.9 2.8 0 4.4 1.7 4.4 4 0 3-1.3 5.5-3.3 5.5-1.1 0-1.9-.9-1.7-2 .3-1.3.9-2.8.9-3.7 0-.9-.5-1.6-1.4-1.6-1.1 0-2 1.2-2 2.7 0 1 .3 1.7.3 1.7l-1.3 5.5c-.4 1.6-.1 3.5 0 3.7 0 .1.2.1.3 0 .1-.2 1.5-1.8 2-3.5l.8-3.1c.4.8 1.6 1.4 2.8 1.4 3.7 0 6.2-3.4 6.2-7.9C19.5 6.1 16.5 3 12.2 3z" />
      </svg>
    );
  }
  if (c.includes('tiktok')) {
    return (
      <svg {...common} fill="currentColor">
        <path d="M15.6 3c.3 2 1.5 3.6 3.4 4.1v2.6a6.4 6.4 0 0 1-3.4-1v6.2a5.3 5.3 0 1 1-4.5-5.2v2.7a2.6 2.6 0 1 0 1.8 2.5V3h2.7z" />
      </svg>
    );
  }
  return (
    <svg {...common} fill="none" stroke="currentColor" strokeWidth="1.9">
      <circle cx="12" cy="12" r="9" />
      <path d="M3 12h18M12 3a13 13 0 0 1 0 18M12 3a13 13 0 0 0 0 18" />
    </svg>
  );
}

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
                        <a href={safeHref(social.url)} target="_blank" rel="noopener noreferrer" aria-label={social.icon || 'social'}>
                          <SocialIcon iconClass={social.icon} />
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
                      <a href={safeHref(ulink.url)}>{ulink.name}</a>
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
                    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" aria-hidden="true">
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
              <div
                className="summernote-content"
                dangerouslySetInnerHTML={{ __html: DOMPurify.sanitize(bs.copyright_text || '') }}
              />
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
  const href = safeHref(wm.url);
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
