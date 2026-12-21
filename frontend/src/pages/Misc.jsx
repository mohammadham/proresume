import React, { useEffect, useState } from 'react';
import { api, routeUrl, absoluteUrl, csrfHeader } from '../api';
import { themeEnhance } from '../theme';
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

  if (!page) return <Layout title="Contact" breadcrumbTitle="Contact"><div style={{ minHeight: '60vh' }} /></Layout>;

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
      <section className="contacts-section pt-120 pb-120">
        <div className="container">
          <div className="row">
            <div className="col-lg-5">
              <div className="contact-information">
                <div className="info-box">
                  <ul className="info-box-list">
                    <li>
                      <div className="contact-info-title mb-3">
                        <i className="fas fa-map-marker-alt" />
                        {t('Address')} :
                      </div>
                      {(page.addresses || []).map((address, i) => (
                        <p key={i}><i className="fas fa-map-pin" /> {address}</p>
                      ))}
                    </li>
                    <li>
                      <div className="contact-info-title mb-3">
                        <i className="fas fa-phone" />
                        {t('Call Us')} :
                      </div>
                      {(page.phones || []).map((phone, i) => (
                        <p key={i}><i className="fas fa-mobile-alt" /> {phone}</p>
                      ))}
                    </li>
                    <li>
                      <div className="contact-info-title mb-3">
                        <i className="fas fa-envelope" />
                        {t('Email Us')} :
                      </div>
                      {(page.mails || []).map((mail, i) => (
                        <p key={i}><i className="fas fa-paper-plane" /> {mail}</p>
                      ))}
                    </li>
                  </ul>
                </div>
              </div>
            </div>
            <div className="col-lg-7">
              <div className="contact-form">
                <h3 className="mb-4">{page.contact_text}</h3>
                <form onSubmit={submit} encType="multipart/form-data">
                  <div className="row">
                    <div className="col-lg-6">
                      <div className="form_group mb-5">
                        <input type="text" className="form_control" placeholder={t('Full Name')} name="name" required />
                      </div>
                    </div>
                    <div className="col-lg-6">
                      <div className="form_group mb-5">
                        <input type="email" className="form_control" placeholder={t('Email Address')} name="email" required />
                      </div>
                    </div>
                    <div className="col-lg-12">
                      <div className="form_group mb-5">
                        <input type="text" className="form_control" placeholder={t('Subject')} name="subject" required />
                      </div>
                    </div>
                    <div className="col-lg-12">
                      <div className="form_group mb-5">
                        <textarea className="form_control" placeholder={t('Message')} name="message" required />
                      </div>
                    </div>
                    {Number(bs.is_recaptcha) === 1 && (
                      <div className="col-lg-12">
                        <div className="form_group">
                          <Recaptcha siteKey={bs.recaptcha_site_key} />
                        </div>
                      </div>
                    )}
                    <div className="col-lg-12">
                      <div className="form_group">
                        <button className="main-btn" disabled={sending}>{t('Submit')}</button>
                      </div>
                    </div>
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

export function Faqs() {
  const { t } = useBootstrap();
  const [page, setPage] = useState(null);
  const [openKey, setOpenKey] = useState(0);

  useEffect(() => {
    fetch(api('/api/front/faqs'), { credentials: 'same-origin' })
      .then((r) => r.json())
      .then((d) => setPage(d));
  }, []);

  if (!page) return <Layout title="FAQs" breadcrumbTitle="FAQs"><div style={{ minHeight: '60vh' }} /></Layout>;

  return (
    <Layout title="FAQs" breadcrumbTitle="FAQs">
      <section className="faqs-section pt-120 pb-80">
        <div className="container">
          <div className="row">
            <div className="col-lg-2" />
            <div className="col-lg-8">
              <div className="faq-wrapper mb-40">
                <div className="accordion" id="accordionExample">
                  {(page.faqs || []).map((faq, key) => (
                    <div className="card" key={key}>
                      <a
                        className="collapsed card-header"
                        id={`heading${key}`}
                        href="#"
                        onClick={(e) => { e.preventDefault(); setOpenKey(openKey === key ? -1 : key); }}
                        aria-expanded={openKey === key ? 'true' : 'false'}
                        aria-controls={`collapse${key}`}
                      >
                        {faq.question}
                        <span className="toggle_btn" />
                      </a>
                      <div
                        id={`collapse${key}`}
                        className={`collapse${openKey === key ? ' show' : ''}`}
                        data-parent="#accordionExample"
                      >
                        <div className="card-body">
                          <p>{faq.answer}</p>
                        </div>
                      </div>
                    </div>
                  ))}
                </div>
              </div>
            </div>
            <div className="col-lg-2" />
          </div>
        </div>
      </section>
    </Layout>
  );
}

export function DynamicPage() {
  const { data, t } = useBootstrap();
  const [page, setPage] = useState(null);
  const slug = window.location.pathname.split('/').filter(Boolean).pop();

  useEffect(() => {
    fetch(api(`/api/front/pages/${slug}`), { credentials: 'same-origin' })
      .then((r) => r.json())
      .then((d) => setPage(d));
  }, [slug]);

  if (!page) return <Layout breadcrumbTitle="&nbsp;"><div style={{ minHeight: '60vh' }} /></Layout>;

  return (
    <Layout title={page.page.name} breadcrumbTitle={page.page.name}>
      <section className="faqs-section pt-120 pb-80">
        <div className="container">
          <div className="summernote-content">
            <div dangerouslySetInnerHTML={{ __html: page.page.body || '' }} />
          </div>
        </div>
      </section>
    </Layout>
  );
}

export function Users() {
  const { data, t } = useBootstrap();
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
      .then((d) => { setPage(d); setTimeout(themeEnhance, 0); });
  }, []);

  function submit(e) {
    e.preventDefault();
    const params = new URLSearchParams();
    if (search) params.set('search', search);
    if (designation) params.set('designation', designation);
    if (location) params.set('location', location);
    window.location.href = routeUrl('/users') + (params.toString() ? `?${params.toString()}` : '');
  }

  if (!page) return <Layout title="All Profiles" breadcrumbTitle="Profiles"><div style={{ minHeight: '60vh' }} /></Layout>;

  return (
    <Layout title="All Profiles" breadcrumbTitle="Profiles">
      <section className="saas-featured-users pt-120 pb-80">
        <div className="container">
          <div className="search-filter mb-30">
            <form onSubmit={submit}>
              <div className="row align-items-center">
                <div className="col-lg-4">
                  <div className="search-box">
                    <input type="text" className="form_control" placeholder={t('Search by first name, last name, username')} name="search" value={search} onChange={(e) => setSearch(e.target.value)} />
                  </div>
                </div>
                <div className="col-lg-4">
                  <div className="search-box">
                    <input type="text" className="form_control" placeholder={t('Search by designation')} name="designation" value={designation} onChange={(e) => setDesignation(e.target.value)} />
                  </div>
                </div>
                <div className="col-lg-3">
                  <div className="search-box">
                    <input type="text" className="form_control" placeholder={`${t('Search by city')} / ${t('Country')}`} name="location" value={location} onChange={(e) => setLocation(e.target.value)} />
                  </div>
                </div>
                <div className="col-lg-1">
                  <div className="search-box">
                    <button type="submit" className="main-btn">{t('Submit')}</button>
                  </div>
                </div>
              </div>
            </form>
          </div>
          <div className="row">
            {(page.users || []).length === 0 ? (
              <div className="bg-light text-center py-5 d-block w-100">
                <h3>{t('NO PROFILE FOUND')}</h3>
              </div>
            ) : (
              (page.users || []).map((u) => (
                <div className="col-lg-4 col-md-6 col-sm-12" key={u.id}>
                  <UserCard u={u} t={t} />
                </div>
              ))
            )}
          </div>
          {page.last_page > 1 && (
            <div className="row">
              <div className="col-lg-12">
                <div className="saas-pagination text-center d-flex justify-content-center">
                  <ul className="pagination">
                    {Array.from({ length: page.last_page }, (_, i) => i + 1).map((n) => (
                      <li className={`page-item${n === page.current_page ? ' active' : ''}`} key={n}>
                        <a
                          className="page-link"
                          href={routeUrl('/users') + `?page=${n}${search ? `&search=${encodeURIComponent(search)}` : ''}${designation ? `&designation=${encodeURIComponent(designation)}` : ''}${location ? `&location=${encodeURIComponent(location)}` : ''}`}
                        >
                          {n}
                        </a>
                      </li>
                    ))}
                  </ul>
                </div>
              </div>
            </div>
          )}
        </div>
      </section>
    </Layout>
  );
}
