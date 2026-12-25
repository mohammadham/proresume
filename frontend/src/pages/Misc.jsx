import React, { useEffect, useState } from 'react';
import DOMPurify from 'dompurify';
import { api, routeUrl, csrfHeader } from '../api';
import { useBootstrap } from '../store-hooks';
import { Layout } from '../components/Layout';
import { UserCard } from './Home';
import { Recaptcha } from '../components/Recaptcha';

export function Contact() {
  const { data, t } = useBootstrap();
  const bs = data.bs || {};
  const [page, setPage] = useState(null);
  const [sending, setSending] = useState(false);

  useEffect(() => {
    fetch(api('/api/front/contact'), { credentials: 'same-origin' })
      .then((r) => r.json())
      .then((d) => setPage(d));
  }, []);

  if (!page) {
    return (
      <Layout title="Contact" breadcrumbTitle="Contact">
        <section className="pr-section"><div className="pr-container" style={{ minHeight: '50vh' }} /></section>
      </Layout>
    );
  }

  function submit(e) {
    e.preventDefault();
    setSending(true);
    const fd = new FormData(e.target);
    fetch(api('/api/front/contact-message'), { method: 'POST', body: fd, credentials: 'same-origin', headers: csrfHeader() })
      .then((r) => r.json())
      .then((d) => {
        setSending(false);
        if (d.errors) {
          const first = Object.values(d.errors)[0];
          window.toastr && window.toastr.error(d.message || (Array.isArray(first) ? first[0] : first));
        } else {
          window.toastr && window.toastr.success(d.message);
          e.target.reset();
        }
      })
      .catch(() => {
        setSending(false);
        window.toastr && window.toastr.error(t('Message could not be sent. Please try again later.'));
      });
  }

  return (
    <Layout title="Contact" breadcrumbTitle="Contact">
      <section className="pr-section">
        <div className="pr-container">
          <div className="pr-contact-grid">
            <div className="pr-card">
              <div className="pr-info-group">
                {(page.addresses || []).length > 0 && (
                  <div className="pr-info-item">
                    <div className="pr-info-icon"><i className="fas fa-map-marker-alt" /></div>
                    <div>
                      <h4>{t('Address')}</h4>
                      {page.addresses.map((address, i) => <p key={i}>{address}</p>)}
                    </div>
                  </div>
                )}
                {(page.phones || []).length > 0 && (
                  <div className="pr-info-item">
                    <div className="pr-info-icon"><i className="fas fa-phone" /></div>
                    <div>
                      <h4>{t('Call Us')}</h4>
                      {page.phones.map((phone, i) => <p key={i}>{phone}</p>)}
                    </div>
                  </div>
                )}
                {(page.mails || []).length > 0 && (
                  <div className="pr-info-item">
                    <div className="pr-info-icon"><i className="fas fa-envelope" /></div>
                    <div>
                      <h4>{t('Email Us')}</h4>
                      {page.mails.map((mail, i) => <p key={i}>{mail}</p>)}
                    </div>
                  </div>
                )}
              </div>
            </div>

            <div className="pr-card">
              {page.contact_text && (
                <h2 style={{ margin: '0 0 22px', fontSize: '1.35rem', fontWeight: 800, color: '#0f172a' }}>
                  {page.contact_text}
                </h2>
              )}
              <form onSubmit={submit} encType="multipart/form-data">
                <div className="pr-form-row-2">
                  <div className="pr-field">
                    <label className="pr-label" htmlFor="c-name">{t('Full Name')}</label>
                    <input id="c-name" type="text" className="pr-input" name="name" placeholder={t('Full Name')} required />
                  </div>
                  <div className="pr-field">
                    <label className="pr-label" htmlFor="c-email">{t('Email Address')}</label>
                    <input id="c-email" type="email" className="pr-input" name="email" placeholder={t('Email Address')} required />
                  </div>
                </div>
                <div className="pr-field">
                  <label className="pr-label" htmlFor="c-subject">{t('Subject')}</label>
                  <input id="c-subject" type="text" className="pr-input" name="subject" placeholder={t('Subject')} required />
                </div>
                <div className="pr-field">
                  <label className="pr-label" htmlFor="c-msg">{t('Message')}</label>
                  <textarea id="c-msg" className="pr-textarea" name="message" placeholder={t('Message')} required />
                </div>
                {Number(bs.is_recaptcha) === 1 && (
                  <div className="pr-field">
                    <Recaptcha siteKey={bs.recaptcha_site_key} />
                  </div>
                )}
                <button className="pr-btn pr-btn-primary pr-btn-lg" disabled={sending}>
                  {sending ? t('Sending...') : t('Submit')}
                </button>
              </form>
            </div>
          </div>
        </div>
      </section>
    </Layout>
  );
}

export function Faqs() {
  const { t } = useBootstrap();
  const [page, setPage] = useState(null);
  const [openKey, setOpenKey] = useState(0);

  useEffect(() => {
    fetch(api('/api/front/faqs'), { credentials: 'same-origin' })
      .then((r) => r.json())
      .then((d) => setPage(d));
  }, []);

  if (!page) {
    return (
      <Layout title="FAQs" breadcrumbTitle="FAQs">
        <section className="pr-section"><div className="pr-container" style={{ minHeight: '50vh' }} /></section>
      </Layout>
    );
  }

  return (
    <Layout title="FAQs" breadcrumbTitle="FAQs">
      <section className="pr-section">
        <div className="pr-container">
          {(page.faqs || []).length === 0 ? (
            <div className="pr-empty"><h3>{t('No FAQs found')}</h3></div>
          ) : (
            <div className="pr-faq-list">
              {(page.faqs || []).map((faq, key) => {
                const isOpen = openKey === key;
                return (
                  <div className={`pr-faq-item${isOpen ? ' is-open' : ''}`} key={key}>
                    <button
                      type="button"
                      className="pr-faq-trigger"
                      aria-expanded={isOpen}
                      onClick={() => setOpenKey(isOpen ? -1 : key)}
                    >
                      <span>{faq.question}</span>
                      <svg
                        width="18"
                        height="18"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        strokeWidth="2"
                        style={{ transform: isOpen ? 'rotate(180deg)' : 'none', transition: 'transform 200ms ease', flexShrink: 0 }}
                      >
                        <path d="M6 9l6 6 6-6" strokeLinecap="round" strokeLinejoin="round" />
                      </svg>
                    </button>
                    {isOpen && (
                      <div className="pr-faq-body">
                        <p style={{ margin: 0 }}>{faq.answer}</p>
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </section>
    </Layout>
  );
}

export function DynamicPage() {
  const [page, setPage] = useState(null);
  const slug = window.location.pathname.split('/').filter(Boolean).pop();

  useEffect(() => {
    fetch(api(`/api/front/pages/${slug}`), { credentials: 'same-origin' })
      .then((r) => r.json())
      .then((d) => setPage(d));
  }, [slug]);

  if (!page) {
    return (
      <Layout breadcrumbTitle="&nbsp;">
        <section className="pr-section"><div className="pr-container" style={{ minHeight: '50vh' }} /></section>
      </Layout>
    );
  }

  return (
    <Layout title={page.page.name} breadcrumbTitle={page.page.name}>
      <section className="pr-section">
        <div className="pr-container">
          <div className="pr-card pr-prose summernote-content">
            <div dangerouslySetInnerHTML={{ __html: DOMPurify.sanitize(page.page.body || '') }} />
          </div>
        </div>
      </section>
    </Layout>
  );
}

export function Users() {
  const { t } = useBootstrap();
  const [page, setPage] = useState(null);
  const [search, setSearch] = useState('');
  const [designation, setDesignation] = useState('');
  const [location, setLocation] = useState('');

  useEffect(() => {
    const params = new URLSearchParams(window.location.search);
    setSearch(params.get('search') || '');
    setDesignation(params.get('designation') || '');
    setLocation(params.get('location') || '');
    fetch(api(`/api/front/users?${params.toString()}`), { credentials: 'same-origin' })
      .then((r) => r.json())
      .then((d) => setPage(d));
  }, []);

  function submit(e) {
    e.preventDefault();
    const params = new URLSearchParams();
    if (search) params.set('search', search);
    if (designation) params.set('designation', designation);
    if (location) params.set('location', location);
    window.location.href = routeUrl('/users') + (params.toString() ? `?${params.toString()}` : '');
  }

  if (!page) {
    return (
      <Layout title="All Profiles" breadcrumbTitle="Profiles">
        <section className="pr-section"><div className="pr-container" style={{ minHeight: '50vh' }} /></section>
      </Layout>
    );
  }

  return (
    <Layout title="All Profiles" breadcrumbTitle="Profiles">
      <section className="pr-section">
        <div className="pr-container">
          <form className="pr-search-bar" onSubmit={submit}>
            <input type="text" className="pr-input" placeholder={t('Search by first name, last name, username')} name="search" value={search} onChange={(e) => setSearch(e.target.value)} />
            <input type="text" className="pr-input" placeholder={t('Search by designation')} name="designation" value={designation} onChange={(e) => setDesignation(e.target.value)} />
            <input type="text" className="pr-input" placeholder={`${t('Search by city')} / ${t('Country')}`} name="location" value={location} onChange={(e) => setLocation(e.target.value)} />
            <button type="submit" className="pr-btn pr-btn-primary">{t('Submit')}</button>
          </form>

          {(page.users || []).length === 0 ? (
            <div className="pr-empty"><h3>{t('NO PROFILE FOUND')}</h3></div>
          ) : (
            <div className="pr-grid-3">
              {(page.users || []).map((u) => (
                <UserCard key={u.id} u={u} t={t} />
              ))}
            </div>
          )}

          {page.last_page > 1 && (
            <ul className="pr-pagination">
              {Array.from({ length: page.last_page }, (_, i) => i + 1).map((n) => (
                <li className={n === page.current_page ? 'is-active' : ''} key={n}>
                  <a
                    href={routeUrl('/users') + `?page=${n}${search ? `&search=${encodeURIComponent(search)}` : ''}${designation ? `&designation=${encodeURIComponent(designation)}` : ''}${location ? `&location=${encodeURIComponent(location)}` : ''}`}
                  >
                    {n}
                  </a>
                </li>
              ))}
            </ul>
          )}
        </div>
      </section>
    </Layout>
  );
}
