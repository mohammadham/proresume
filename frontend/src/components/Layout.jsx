import React, { useEffect } from 'react';
import { useLocation } from 'react-router-dom';
import { absoluteUrl, routeUrl } from '../api';
import { scrollTopSmooth, rgba } from '../utils';
import { useBootstrap } from '../store-hooks';
import { Header } from './Header';
import { Footer } from './Footer';

function DefaultBreadcrumb() {
  return (
    <section className="breadcrumbs-section bg_cover lazy" data-bg={absoluteUrl('assets/front/img/breadcrumb-1.jpg')}>
      <div className="container">
        <div className="row justify-content-center">
          <div className="col-lg-12">
            <div className="breadcrumbs-content text-center">
              <h1>&nbsp;</h1>
              <ul className="breadcrumbs-link">
                <li><a href={routeUrl('/')}>Home</a></li>
                <li className="active">&nbsp;</li>
              </ul>
            </div>
          </div>
        </div>
      </div>
    </section>
  );
}

export function Breadcrumbs({ title, link }) {
  const { data, t } = useBootstrap();
  const bs = data.bs || {};
  return (
    <section className="breadcrumbs-section bg_cover lazy" data-bg={absoluteUrl(`assets/front/img/${bs.breadcrumb || 'breadcrumb-1.jpg'}`)}>
      <div className="container">
        <div className="row justify-content-center">
          <div className="col-lg-12">
            <div className="breadcrumbs-content text-center">
              <h1>{t(title)}</h1>
              <ul className="breadcrumbs-link">
                <li><a href={routeUrl('/')}>{t('Home')}</a></li>
                <li className="active">{t(link || title)}</li>
              </ul>
            </div>
          </div>
        </div>
      </div>
    </section>
  );
}

function CookieConsent() {
  const { data } = useBootstrap();
  const [visible, setVisible] = React.useState(false);
  useEffect(() => {
    setVisible(document.cookie.split('; ').indexOf('laravel_cookie_consent=1') === -1);
  }, []);
  if (!visible) return null;
  const cc = (data.bs && data.bs.cookie_consent) || {};
  return (
    <div className="js-cookie-consent cookie-consent fixed bottom-0 inset-x-0 pb-2">
      <div className="max-w-7xl mx-auto px-6">
        <div className="p-2 rounded-lg bg-yellow-100">
          <div className="flex items-center justify-between flex-wrap">
            <div className="w-0 flex-1 items-center hidden md:inline">
              <p className="ml-3 text-black cookie-consent__message">{cc.message}</p>
            </div>
            <div className="mt-2 flex-shrink-0 w-full sm:mt-0 sm:w-auto">
              <button
                className="js-cookie-consent-agree cookie-consent__agree cursor-pointer flex items-center justify-center px-4 py-2 rounded-md text-sm font-medium text-yellow-800 bg-yellow-400 hover:bg-yellow-300"
                onClick={() => {
                  const date = new Date();
                  date.setTime(date.getTime() + 365 * 24 * 60 * 60 * 1000);
                  document.cookie = `laravel_cookie_consent=1;expires=${date.toUTCString()};path=/`;
                  setVisible(false);
                }}
              >
                {cc.agree}
              </button>
            </div>
          </div>
        </div>
      </div>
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
  const [ready, setReady] = React.useState(false);
  useEffect(() => {
    if (wa.enabled && window.jQuery && window.jQuery.fn.floatingWhatsApp) {
      window.jQuery('#WAButton').floatingWhatsApp({
        phone: wa.number,
        headerTitle: wa.header_title,
        popupMessage: wa.popup_message,
        showPopup: wa.popup === 1,
        buttonImage: `<img src="${absoluteUrl('assets/front/img/whatsapp.svg')}" />`,
        position: 'right',
      });
      setReady(true);
    }
  }, [wa.enabled]);
  return <div id="WAButton" />;
}

function TawkTo() {
  const { data } = useBootstrap();
  const tawk = (data.bs && data.bs.tawkto) || {};
  useEffect(() => {
    if (tawk.enabled && tawk.script) {
      const holder = document.createElement('div');
      holder.innerHTML = tawk.script;
      Array.from(holder.querySelectorAll('script')).forEach((old) => {
        const s = document.createElement('script');
        Array.from(old.attributes).forEach((a) => s.setAttribute(a.name, a.value));
        s.innerHTML = old.innerHTML;
        document.body.appendChild(s);
      });
    }
  }, [tawk.enabled]);
  return null;
}export function Layout({ title, breadcrumbTitle, breadcrumbLink, showBreadcrumb = true, children }) {
  const { data, t } = useBootstrap();
  const location = useLocation();
  const bs = data.bs || {};
  const rtl = data.rtl === 1;
  const isHome = location.pathname === '/' || location.pathname === routeUrl('/');

  useEffect(() => {
    document.documentElement.lang = data.lang || 'en';
    document.documentElement.dir = rtl ? 'rtl' : 'ltr';
    document.title = `${bs.website_title || ''}${title ? ` - ${t(title)}` : ''}`;
  }, [data.lang, rtl, title]);

  useEffect(() => {
    scrollTopSmooth();
  }, [location.pathname]);

  return (
    <React.Fragment>
      <Header />
      {showBreadcrumb && !isHome && (breadcrumbTitle ? <Breadcrumbs title={breadcrumbTitle} link={breadcrumbLink} /> : <DefaultBreadcrumb />)}
      {children}
      <Footer />
      <a
        href="#"
        className="back-to-top"
        onClick={(e) => { e.preventDefault(); scrollTopSmooth(); }}
        style={{ display: 'none' }}
        ref={(el) => {
          if (!el) return;
          const onScroll = () => { el.style.display = window.scrollY > 600 ? 'block' : 'none'; };
          window.addEventListener('scroll', onScroll);
          onScroll();
        }}
      >
        <i className="fas fa-angle-up" />
      </a>
      {bs.cookie_alert_status === 1 && <CookieConsent />}
      <Popups />
      <WhatsAppButton />
      <TawkTo />
    </React.Fragment>
  );
}

export { rgba };
