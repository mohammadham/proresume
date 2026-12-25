import React, { useEffect, useState } from 'react';
import { useLocation } from 'react-router-dom';
import { absoluteUrl, routeUrl } from '../api';
import { scrollTopSmooth, rgba } from '../utils';
import { useBootstrap } from '../store-hooks';
import { Header } from './Header';
import { Footer } from './Footer';
import { ToastContainer } from './Toast';
import { WhatsAppWidget } from './WhatsAppWidget';

function DefaultBreadcrumb() {
  return (
    <section className="pr-breadcrumb">
      <div className="pr-container">
        <h1>&nbsp;</h1>
        <ul className="pr-breadcrumb-list">
          <li><a href={routeUrl('/')}>Home</a></li>
        </ul>
      </div>
    </section>
  );
}

export function Breadcrumbs({ title, link }) {
  const { t } = useBootstrap();
  return (
    <section className="pr-breadcrumb">
      <div className="pr-container">
        <h1>{t(title)}</h1>
        <ul className="pr-breadcrumb-list">
          <li><a href={routeUrl('/')}>{t('Home')}</a></li>
          <li className="pr-breadcrumb-sep">/</li>
          <li className="is-active">{t(link || title)}</li>
        </ul>
      </div>
    </section>
  );
}

function CookieConsent() {
  const { data } = useBootstrap();
  const [visible, setVisible] = useState(false);
  useEffect(() => {
    setVisible(document.cookie.split('; ').indexOf('laravel_cookie_consent=1') === -1);
  }, []);
  if (!visible) return null;
  const cc = (data.bs && data.bs.cookie_consent) || {};
  return (
    <div
      role="region"
      aria-label="Cookie consent"
      style={{
        position: 'fixed',
        bottom: 16,
        insetInline: 16,
        zIndex: 1020,
        maxWidth: 720,
        marginInline: 'auto',
        background: '#0f172a',
        color: '#f8fafc',
        borderRadius: 16,
        padding: '14px 18px',
        boxShadow: '0 20px 44px -12px rgba(15,23,42,0.45)',
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'space-between',
        gap: 16,
        flexWrap: 'wrap',
      }}
    >
      <p style={{ margin: 0, fontSize: '0.9rem', lineHeight: 1.5, flex: '1 1 220px' }}>
        {cc.message || 'This site uses cookies to improve your experience.'}
      </p>
      <button
        type="button"
        className="pr-btn pr-btn-primary"
        onClick={() => {
          const date = new Date();
          date.setTime(date.getTime() + 365 * 24 * 60 * 60 * 1000);
          document.cookie = `laravel_cookie_consent=1;expires=${date.toUTCString()};path=/;SameSite=Lax`;
          setVisible(false);
        }}
      >
        {cc.agree || 'Allow cookies'}
      </button>
    </div>
  );
}

function Popups() {
  const { data } = useBootstrap();
  const [openPopup, setOpenPopup] = React.useState(null);

  useEffect(() => {
    let closedPopups = [];
    try { closedPopups = JSON.parse(sessionStorage.getItem('closedPopups') || '[]'); } catch (e) { /* noop */ }
    const first = (data.popups || []).find((p) => closedPopups.indexOf(p.id) === -1);
    if (first) {
      const timer = setTimeout(() => setOpenPopup(first), first.delay || 0);
      return () => clearTimeout(timer);
    }
    return undefined;
  }, [data.popups]);

  if (!openPopup) return null;
  const close = () => {
    let closedPopups = [];
    try { closedPopups = JSON.parse(sessionStorage.getItem('closedPopups') || '[]'); } catch (e) { /* noop */ }
    closedPopups.push(openPopup.id);
    sessionStorage.setItem('closedPopups', JSON.stringify(closedPopups));
    setOpenPopup(null);
  };

  const popup = openPopup;
  const bg = popup.background_image ? absoluteUrl(`assets/front/img/popups/${popup.background_image}`) : null;
  const btn = popup.button_url && popup.button_text
    ? <a href={popup.button_url} className="popup-main-btn" style={{ backgroundColor: `#${popup.button_color}` }}>{popup.button_text}</a>
    : null;
  const timer = popup.end_date
    ? <OfferTimer endDate={popup.end_date} endTime={popup.end_time} />
    : null;

  let body = null;
  if (popup.type === 1) {
    body = <div><img src={absoluteUrl(`assets/front/img/popups/${popup.image}`)} alt="Popup Image" width="100%" /></div>;
  } else if (popup.type === 2) {
    body = (
      <div className="popup-one bg_cover lazy" data-bg={bg}>
        <div className="popup_main-content">
          <h1>{popup.title}</h1>
          <p>{popup.text}</p>
          {btn}
        </div>
      </div>
    );
  } else if (popup.type === 3) {
    body = (
      <div className="popup-two bg_cover lazy" data-bg={bg}>
        <div className="popup_main-content">
          <h1>{popup.title}</h1>
          <p>{popup.text}</p>
          <div className="subscribe-form">
            <form className="subscribeForm" onSubmit={(e) => e.preventDefault()}>
              <div className="form_group">
                <input type="email" className="form_control" placeholder="Email Address" name="email" required />
                <p className="text-white mb-3 err-email" />
              </div>
              <div className="form_group">
                <button type="submit" className="popup-main-btn" style={{ backgroundColor: `#${popup.button_color}` }}>{popup.button_text}</button>
              </div>
            </form>
          </div>
        </div>
      </div>
    );
  } else if (popup.type === 4 || popup.type === 5) {
    body = (
      <div className={popup.type === 4 ? 'popup-three' : 'popup-four'}>
        <div className="popup_main-content">
          <div className="left-bg bg_cover lazy" data-bg={absoluteUrl(`assets/front/img/popups/${popup.image}`)} />
          <div className="right-content">
            <h1>{popup.title}</h1>
            <p>{popup.text}</p>
            {popup.type === 5 && timer}
            {btn}
          </div>
        </div>
      </div>
    );
  } else if (popup.type === 6) {
    body = (
      <div className="popup-five bg_cover lazy" data-bg={bg}>
        <div className="popup_main-content">
          <h1>{popup.title}</h1>
          <h4>{popup.text}</h4>
          {timer}
          {btn}
        </div>
      </div>
    );
  } else if (popup.type === 7) {
    body = (
      <div className="popup-six">
        <div className="popup_main-content">
          <div className="left-bg bg_cover lazy" data-bg={absoluteUrl(`assets/front/img/popups/${popup.image}`)} />
          <div className="right-content bg_cover lazy" data-bg={absoluteUrl('assets/img/popup-7-bg.png')} style={{ backgroundColor: `#${popup.background_color}` }}>
            <h1>{popup.title}</h1>
            <h4>{popup.text}</h4>
            {timer}
            {btn}
          </div>
        </div>
      </div>
    );
  }

  return (
    <div className="mfp-bg mfp-ready" style={{ position: 'fixed', inset: 0, zIndex: 2000, background: 'rgba(11,11,11,0.8)' }} onClick={close}>
      <div className="popup-wrapper" id={`modal-popup${popup.id}`} data-popup_id={popup.id} style={{ position: 'relative', maxWidth: 640, margin: '60px auto', background: '#fff' }} onClick={(e) => e.stopPropagation()}>
        <button type="button" title="Close (Esc)" className="mfp-close" onClick={close} style={{ position: 'absolute', right: 8, top: 4, zIndex: 5, background: 'none', border: 'none', fontSize: 28, lineHeight: 1, cursor: 'pointer' }}>×</button>
        {body}
      </div>
    </div>
  );
}

function OfferTimer({ endDate, endTime }) {
  const [remaining, setRemaining] = React.useState('');
  useEffect(() => {
    const [h, m] = String(endTime || '00:00').split(':');
    const end = new Date(endDate);
    end.setHours(parseInt(h, 10) || 0, parseInt(m, 10) || 0, 0, 0);
    const tick = () => {
      const diff = end - new Date();
      if (diff <= 0) { setRemaining(''); return; }
      const d = Math.floor(diff / 86400000);
      const hh = Math.floor((diff % 86400000) / 3600000);
      const mm = Math.floor((diff % 3600000) / 60000);
      const ss = Math.floor((diff % 60000) / 1000);
      setRemaining(`${d}d ${hh}h ${mm}m ${ss}s`);
    };
    tick();
    const i = setInterval(tick, 1000);
    return () => clearInterval(i);
  }, [endDate, endTime]);
  if (!remaining) return null;
  return <div className="offer-timer">{remaining}</div>;
}

function WhatsAppButton() {
  const { data } = useBootstrap();
  const wa = (data.bs && data.bs.whatsapp) || {};
  if (!wa.enabled || !wa.number) return null;
  return <WhatsAppWidget wa={wa} />;
}

function TawkTo() {
  const { data } = useBootstrap();
  const tawk = (data.bs && data.bs.tawkto) || {};
  useEffect(() => {
    if (!tawk.enabled || !tawk.script) return undefined;
    const match = String(tawk.script).match(/https:\/\/embed\.tawk\.to\/[A-Za-z0-9/_-]+/);
    if (!match) return undefined;
    const s = document.createElement('script');
    s.async = true;
    s.src = match[0];
    s.crossOrigin = 'anonymous';
    document.body.appendChild(s);
    return () => s.remove();
  }, [tawk.enabled, tawk.script]);
  return null;
}

export function Layout({ title, breadcrumbTitle, breadcrumbLink, showBreadcrumb = true, children }) {
  const { data, t } = useBootstrap();
  const location = useLocation();
  const [showTop, setShowTop] = useState(false);
  const bs = data.bs || {};
  const rtl = data.rtl === 1;
  const isHome = location.pathname === '/' || location.pathname === routeUrl('/');

  useEffect(() => {
    document.documentElement.lang = data.lang || 'en';
    document.documentElement.dir = rtl ? 'rtl' : 'ltr';
    document.title = `${bs.website_title || ''}${title ? ` - ${t(title)}` : ''}`;
  }, [data.lang, rtl, title, bs.website_title]);

  useEffect(() => {
    scrollTopSmooth();
  }, [location.pathname]);

  useEffect(() => {
    const onScroll = () => setShowTop(window.scrollY > 600);
    window.addEventListener('scroll', onScroll, { passive: true });
    onScroll();
    return () => window.removeEventListener('scroll', onScroll);
  }, []);

  return (
    <React.Fragment>
      <a href="#main-content" style={{ position: 'absolute', left: -9999 }} className="pr-skip-link">
        Skip to content
      </a>
      <Header />
      {showBreadcrumb && !isHome && (breadcrumbTitle ? <Breadcrumbs title={breadcrumbTitle} link={breadcrumbLink} /> : <DefaultBreadcrumb />)}
      <main id="main-content">
        {children}
      </main>
      <Footer />
      {showTop && (
        <button
          type="button"
          className="back-to-top"
          aria-label="Back to top"
          onClick={() => scrollTopSmooth()}
          style={{ display: 'inline-flex', alignItems: 'center', justifyContent: 'center', border: 0, cursor: 'pointer' }}
        >
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="#fff" strokeWidth="2.4">
            <path d="M6 15l6-6 6 6" strokeLinecap="round" strokeLinejoin="round" />
          </svg>
        </button>
      )}
      {bs.cookie_alert_status === 1 && <CookieConsent />}
      <Popups />
      <WhatsAppButton />
      <TawkTo />
      <ToastContainer />
    </React.Fragment>
  );
}

export { rgba };
