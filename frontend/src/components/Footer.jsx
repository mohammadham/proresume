import React, { useState } from 'react';
import { api, absoluteUrl, routeUrl } from '../api';const csrfHeader = () => {  const meta = document.querySelector('meta[name="csrf-token"]');  if (meta && meta.getAttribute('content')) {    return { 'X-CSRF-TOKEN': meta.getAttribute('content'), 'X-Requested-With': 'XMLHttpRequest' };  }  const ck = document.cookie.match(new RegExp('(?:^|; )' + 'XSRF-TOKEN' + '=([^;]*)'));  const tok = ck ? decodeURIComponent(String(ck[1]).replace(/\+/g, ' ')) : '';  return { 'X-CSRF-TOKEN': tok, 'X-Requested-With': 'XMLHttpRequest' };};
import { toast } from '../utils';
import { useBootstrap } from '../store-hooks';

export function Footer() {
  const { data, t } = useBootstrap();
  const bs = data.bs || {};
  const [email, setEmail] = useState('');
  const [err, setErr] = useState('');

  function subscribe(e) {
    e.preventDefault();
    const fd = new FormData();
    fd.append('email', email);
    fetch(api('/api/front/subscribe'), { method: 'POST', body: fd, credentials: 'same-origin', headers: csrfHeader() })
      .then((r) => r.json())
      .then((d) => {
        if (d.errors) {
          setErr(d.errors.email && d.errors.email[0]);
        } else {
          toast.success(d.message);
          setEmail('');
          setErr('');
        }
      });
  }

  return (
    <footer className="saas-footer">
      {bs.footer_top === 1 && (
        <div className="footer-widget pt-145 pb-60">
          <div className="container">
            <div className="row">
              <div className="col-lg-4 col-md-6 col-sm-12">
                <div className="widget about-widget">
                  <a href={routeUrl('/')} className="d-inline-block">
                    <img src={absoluteUrl(`assets/front/img/${bs.footer_logo}`)} className="img-fluid" alt="" />
                  </a>
                  <p>{bs.footer_text}</p>
                </div>
              </div>
              <div className="col-lg-4 col-md-6 col-sm-12">
                <div className="widget useful-link-widget">
                  <h4 className="widget-title">{bs.useful_links_title}</h4>
                  <ul className="widget-link">
                    {(data.ulinks || []).map((ulink, i) => (
                      <li key={i}><a href={ulink.url}>{ulink.name}</a></li>
                    ))}
                  </ul>
                </div>
              </div>
              <div className="col-lg-4 col-md-6 col-sm-12">
                <div className="widget newsletter-widget">
                  <h4 className="widget-title">{bs.newsletter_title}</h4>
                  <p>{bs.newsletter_subtitle}</p>
                  <form className="subscribeForm" onSubmit={subscribe}>
                    <div className="form_gorup">
                      <input
                        type="email"
                        className="form_control"
                        placeholder={t('Enter Your Email')}
                        name="email"
                        value={email}
                        onChange={(e) => setEmail(e.target.value)}
                      />
                      <button className="newsletter-btn" type="submit">
                        <i className="fas fa-angle-right" />
                      </button>
                    </div>
                    <p className="text-danger mb-0 err-email" style={{ display: err ? 'block' : 'none' }}>{err}</p>
                  </form>
                  <ul className="social-link">
                    {(data.socials || []).map((social, i) => (
                      <li key={i}>
                        <a href={social.url} className="facebook"><i className={social.icon} /></a>
                      </li>
                    ))}
                  </ul>
                </div>
              </div>
            </div>
          </div>
        </div>
      )}

      {bs.copyright_section === 1 && (
        <div className="copyright-area">
          <div className="container">
            <div className="col-lg-12">
              <div className="copyright-text text-center">
                <p className="copyright summernote-content" dangerouslySetInnerHTML={{ __html: bs.copyright_text || '' }} />
              </div>
            </div>
          </div>
        </div>
      )}

      {bs.watermark && bs.watermark.status === 1 && <WatermarkBadge wm={bs.watermark} />}
      {bs.enamad && bs.enamad.status === 1 && bs.enamad.site_id && <EnamadSeal enamad={bs.enamad} />}
    </footer>
  );
}

function WatermarkBadge({ wm }) {
  const href = wm.url && /^https?:\/\//i.test(wm.url) ? wm.url : '#';
  const imgSrc = absoluteUrl(`assets/front/img/${wm.image}`);
  return (
    <div className="watermark-badge-container" style={{ position: 'fixed', bottom: 20, right: 20, zIndex: 1000, opacity: 0.7, transition: 'opacity 0.3s' }}>
      {wm.image ? (
        <a href={href} target="_blank" rel="noopener noreferrer">
          <img src={imgSrc} alt={wm.text || 'Watermark'} style={{ maxWidth: 120, height: 'auto', borderRadius: 8, boxShadow: '0 4px 12px rgba(0,0,0,0.15)' }} />
        </a>
      ) : wm.text ? (
        <a
          href={href}
          target="_blank"
          rel="noopener noreferrer"
          className="text-badge"
          style={{ display: 'inline-block', padding: '8px 16px', background: 'var(--base-color, #007bff)', color: 'white', borderRadius: 50, fontSize: 13, fontWeight: 600, textDecoration: 'none', boxShadow: '0 4px 12px rgba(0,0,0,0.15)', whiteSpace: 'nowrap' }}
        >
          {wm.text}
        </a>
      ) : null}
    </div>
  );
}

function EnamadSeal({ enamad }) {
  const q = `id=${encodeURIComponent(enamad.site_id)}${enamad.code ? `&Code=${encodeURIComponent(enamad.code)}` : ''}&type=${encodeURIComponent(enamad.logo_type || 'auto')}`;
  return (
    <div className="enamad-footer-seal" style={{ textAlign: 'center', margin: '18px auto 0' }}>
      <a href={`https://trustseal.enamad.ir/verify?${q}`} target="_blank" rel="noopener noreferrer" title="نماد اعتماد الکترونیک" style={{ display: 'inline-block', lineHeight: 0 }}>
        <img src={`https://trustseal.enamad.ir/logo.aspx?${q}`} width={125} height={36} alt="نماد اعتماد الکترونیک" loading="lazy" style={{ borderRadius: 8, boxShadow: '0 4px 12px rgba(0,0,0,0.15)' }} />
      </a>
      <div className="enamad-footer-seal-title" style={{ marginTop: 6, fontSize: 12, opacity: 0.75 }}>نماد اعتماد الکترونیک</div>
    </div>
  );
}
