import React, { useEffect, useRef, useState } from 'react';
import { api, absoluteUrl, routeUrl } from '../api';
import { useBootstrap } from '../store-hooks';
import { Layout } from '../components/Layout';

function CategoryFilterBar({ categories, activeCat, onSelect, isRtl }) {
  if (!categories || categories.length === 0) return null;
  const activeMeta = categories.find((c) => c.slug === activeCat);
  return (
    <div className="pr-cat-bar">
      <div className="pr-cat-pills" role="tablist" aria-label={isRtl ? 'دسته‌بندی قالب‌ها' : 'Template Categories'}>
        <button
          type="button"
          role="tab"
          aria-selected={activeCat === 'all'}
          className={`pr-cat-pill${activeCat === 'all' ? ' is-active' : ''}`}
          onClick={() => onSelect('all')}
        >
          {isRtl ? 'همه دسته‌ها' : 'All Categories'}
        </button>
        {categories.map((cat) => (
          <button
            type="button"
            role="tab"
            aria-selected={activeCat === cat.slug}
            className={`pr-cat-pill${activeCat === cat.slug ? ' is-active' : ''}`}
            key={cat.slug}
            onClick={() => onSelect(cat.slug)}
          >
            {isRtl ? cat.name_fa : cat.name_en}
          </button>
        ))}
      </div>
      {activeMeta && (
        <p className="pr-cat-desc">
          {isRtl ? activeMeta.description_fa : `${activeMeta.name_en} — ${activeMeta.name_fa}`}
        </p>
      )}
    </div>
  );
}

function TemplatePreviewModal({ item, title, isRtl, onClose }) {
  const ref = useRef(null);
  const [viewport, setViewport] = useState('desktop');

  useEffect(() => {
    const dlg = ref.current;
    if (!dlg) return undefined;
    if (item && !dlg.open && dlg.showModal) dlg.showModal();
    if (!item && dlg.open) dlg.close();
    const onCancel = (e) => {
      e.preventDefault();
      onClose();
    };
    dlg.addEventListener('cancel', onCancel);
    return () => dlg.removeEventListener('cancel', onCancel);
  }, [item, onClose]);

  if (!item) return null;
  const href = routeUrl(item.preview_url || '#');

  return (
    <dialog
      ref={ref}
      aria-label={title}
      onClick={(e) => {
        if (e.target === ref.current) onClose();
      }}
      style={{
        width: 'min(1180px, 96vw)',
        height: 'min(86vh, 860px)',
        padding: 0,
        border: '1px solid #cbd5e1',
        borderRadius: 16,
        overflow: 'hidden',
        boxShadow: '0 24px 64px -16px rgba(15,23,42,0.45)',
        background: '#0f172a',
      }}
    >
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 12, padding: '10px 16px', background: '#0f172a', color: '#f8fafc', borderBottom: '1px solid #1e293b', flexWrap: 'wrap' }}>
        <strong style={{ fontSize: 14 }}>{title}</strong>
        <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
          <button type="button" className="pr-btn" style={{ height: 32, paddingInline: 12, fontSize: 12, background: viewport === 'desktop' ? '#0f766e' : '#1e293b', color: '#fff' }} onClick={() => setViewport('desktop')}>
            {isRtl ? 'دسکتاپ' : 'Desktop'}
          </button>
          <button type="button" className="pr-btn" style={{ height: 32, paddingInline: 12, fontSize: 12, background: viewport === 'mobile' ? '#0f766e' : '#1e293b', color: '#fff' }} onClick={() => setViewport('mobile')}>
            {isRtl ? 'موبایل' : 'Mobile'}
          </button>
          <a href={href} target="_blank" rel="noopener noreferrer" className="pr-btn pr-btn-secondary" style={{ height: 32, paddingInline: 12, fontSize: 12 }}>
            {isRtl ? 'باز کردن در تب جدید' : 'Open'}
          </a>
          <button type="button" aria-label={isRtl ? 'بستن' : 'Close'} onClick={onClose} style={{ width: 32, height: 32, borderRadius: 8, border: '1px solid #334155', background: '#1e293b', color: '#fff', cursor: 'pointer', fontSize: 16 }}>
            ×
          </button>
        </div>
      </div>
      <div style={{ height: 'calc(100% - 54px)', background: '#e2e8f0', display: 'flex', alignItems: 'stretch', justifyContent: 'center', padding: viewport === 'mobile' ? 16 : 0 }}>
        <iframe
          title={title}
          src={href}
          style={{
            width: viewport === 'mobile' ? 390 : '100%',
            maxWidth: '100%',
            height: '100%',
            border: viewport === 'mobile' ? '8px solid #0f172a' : 0,
            borderRadius: viewport === 'mobile' ? 24 : 0,
            background: '#fff',
          }}
        />
      </div>
    </dialog>
  );
}

function CatalogGrid({ catalog, categories, activeCat, isRtl, t, kind }) {
  const [previewItem, setPreviewItem] = useState(null);
  const catMap = {};
  (categories || []).forEach((c) => {
    catMap[c.slug] = c;
  });

  const items = (catalog || []).filter((item) => activeCat === 'all' || item.category === activeCat);
  if (items.length === 0) {
    return (
      <div className="pr-empty">
        <h3>{isRtl ? 'قالبی در این دسته یافت نشد' : t('No templates found')}</h3>
      </div>
    );
  }

  const previewTitle = previewItem
    ? (isRtl ? (previewItem.title_fa || previewItem.title_en) : (previewItem.title_en || previewItem.title_fa))
    : '';

  return (
    <>
      <div className="pr-grid-3">
        {items.map((item) => {
          const cat = catMap[item.category];
          const accent = item.accent_default || '#0f766e';
          const isDark = Boolean(item.is_dark);
          const isTrending = item.category && item.category !== 'general';
          const previewHref = routeUrl(item.preview_url || '#');
          const title = isRtl ? (item.title_fa || item.title_en) : (item.title_en || item.title_fa);
          const sub = isRtl ? item.description_fa : item.title_fa;
          const catLabel = cat ? (isRtl ? cat.name_fa : cat.name_en) : item.category;

          return (
            <a
              className="pr-template-card pr-catalog-card"
              href={previewHref}
              onClick={(e) => {
                if (e.metaKey || e.ctrlKey || e.shiftKey) return;
                e.preventDefault();
                setPreviewItem(item);
              }}
              key={`${kind}-${item.id}`}
            >
              <div
                className={`pr-catalog-preview${isDark ? ' is-dark' : ''}`}
                style={{ '--tpl-accent': accent }}
              >
                <div className="pr-catalog-badges">
                  {catLabel && <span className="pr-catalog-badge">{catLabel}</span>}
                  {isTrending && (
                    <span className="pr-catalog-badge is-rtl-ready">
                      {isRtl ? 'فارسی و راست‌چین' : 'RTL Ready'}
                    </span>
                  )}
                </div>
                {item.preview_img && /\.svg$/i.test(item.preview_img) ? (
                  <img
                    src={absoluteUrl(
                      kind === 'theme'
                        ? `assets/front/img/template-previews/${item.preview_img}`
                        : `assets/front/img/user/prevtemplate/${item.preview_img}`,
                    )}
                    alt={title}
                    loading="lazy"
                    style={{ width: '100%', height: '100%', objectFit: 'cover', display: 'block', borderRadius: 10 }}
                  />
                ) : (
                  <div className="pr-mockup" aria-hidden="true">
                    <div className="pr-mockup-head" style={{ background: accent }}>
                      <span className="pr-mockup-dot" />
                    </div>
                    <div className="pr-mockup-body">
                      <div className="pr-mockup-line is-title" />
                      <div className="pr-mockup-cards">
                        <span />
                        <span />
                        <span />
                      </div>
                    </div>
                  </div>
                )}
              </div>
              <div className="pr-catalog-info">
                <h4>{title}</h4>
                {sub && <p className="pr-catalog-desc">{sub}</p>}
              </div>
              <div className="pr-template-meta">
                <span>{isRtl ? 'پیش‌نمایش زنده' : t('Preview')}</span>
                <span aria-hidden="true">{isRtl ? '←' : '→'}</span>
              </div>
            </a>
          );
        })}
      </div>
      <TemplatePreviewModal
        item={previewItem}
        title={previewTitle}
        isRtl={isRtl}
        onClose={() => setPreviewItem(null)}
      />
    </>
  );
}

export function Templates() {
  const { data, t } = useBootstrap();
  const [page, setPage] = useState(null);
  const [activeCat, setActiveCat] = useState('all');
  const isRtl = data.rtl === 1;

  useEffect(() => {
    fetch(api('/api/front/templates'), { credentials: 'same-origin' })
      .then((r) => r.json())
      .then((d) => setPage(d));
  }, []);

  if (!page) {
    return (
      <Layout title="Templates" breadcrumbTitle="Templates">
        <section className="pr-section"><div className="pr-container" style={{ minHeight: '50vh' }} /></section>
      </Layout>
    );
  }

  const hasCatalog = (page.catalog || []).length > 0;
  const userTemplates = page.templates || [];

  return (
    <Layout title="Templates" breadcrumbTitle="Templates">
      <section className="pr-section">
        <div className="pr-container">
          {hasCatalog && (
            <>
              <div className="pr-section-head">
                <span className="pr-eyebrow">{isRtl ? 'قالب‌های آماده و دسته‌بندی‌شده' : 'Curated Profile Themes'}</span>
                <h2>{isRtl ? 'انتخاب قالب متناسب با کسب‌وکار شما' : 'Browse by Profession & Style'}</h2>
              </div>
              <CategoryFilterBar
                categories={page.categories}
                activeCat={activeCat}
                onSelect={setActiveCat}
                isRtl={isRtl}
              />
              <CatalogGrid
                catalog={page.catalog}
                categories={page.categories}
                activeCat={activeCat}
                isRtl={isRtl}
                t={t}
                kind="theme"
              />
            </>
          )}

          {activeCat === 'all' && userTemplates.length > 0 && (
            <div className="pr-showcase-block">
              <div className="pr-section-head">
                <span className="pr-eyebrow">{isRtl ? 'نمونه‌کارهای فعال' : 'Live User Showcases'}</span>
                <h2>{isRtl ? 'صفحات ساخته‌شده توسط کاربران' : t('Templates')}</h2>
              </div>
              <div className="pr-grid-3">
                {userTemplates.map((template) => (
                  <a className="pr-template-card" href={template.url} target="_blank" rel="noopener noreferrer" key={template.id}>
                    <div className="pr-template-media">
                      <img src={absoluteUrl(`assets/front/img/template-previews/${template.template_img}`)} alt={template.template_name || template.name} loading="lazy" />
                    </div>
                    <div className="pr-template-meta">
                      <h4>{template.template_name || template.name}</h4>
                      <span>{t('Preview')}</span>
                    </div>
                  </a>
                ))}
              </div>
            </div>
          )}

          {!hasCatalog && userTemplates.length === 0 && (
            <div className="pr-empty"><h3>{t('No templates found')}</h3></div>
          )}
        </div>
      </section>
    </Layout>
  );
}

export function CvTemplates() {
  const { data, t } = useBootstrap();
  const [page, setPage] = useState(null);
  const [activeCat, setActiveCat] = useState('all');
  const isRtl = data.rtl === 1;

  useEffect(() => {
    fetch(api('/api/front/cv-templates'), { credentials: 'same-origin' })
      .then((r) => r.json())
      .then((d) => setPage(d));
  }, []);

  if (!page) {
    return (
      <Layout title="CV Templates" breadcrumbTitle="CV Templates">
        <section className="pr-section"><div className="pr-container" style={{ minHeight: '50vh' }} /></section>
      </Layout>
    );
  }

  const hasCatalog = (page.catalog || []).length > 0;
  const userCvs = page.cvs || [];

  return (
    <Layout title="CV Templates" breadcrumbTitle="CV Templates">
      <section className="pr-section">
        <div className="pr-container">
          {hasCatalog && (
            <>
              <div className="pr-section-head">
                <span className="pr-eyebrow">{isRtl ? 'قالب‌های رزومه و CV' : 'Print-Ready CV Templates'}</span>
                <h2>{isRtl ? 'قالب‌های رزومه استاندارد و چاپی A4' : 'Professional Resume & CV Catalog'}</h2>
              </div>
              <CategoryFilterBar
                categories={page.categories}
                activeCat={activeCat}
                onSelect={setActiveCat}
                isRtl={isRtl}
              />
              <CatalogGrid
                catalog={page.catalog}
                categories={page.categories}
                activeCat={activeCat}
                isRtl={isRtl}
                t={t}
                kind="cv"
              />
            </>
          )}

          {activeCat === 'all' && userCvs.length > 0 && (
            <div className="pr-showcase-block">
              <div className="pr-section-head">
                <span className="pr-eyebrow">{isRtl ? 'نمونه‌رزومه‌های فعال' : 'Live CV Showcases'}</span>
                <h2>{isRtl ? 'رزومه‌های ساخته‌شده توسط کاربران' : t('CV Templates')}</h2>
              </div>
              <div className="pr-grid-3">
                {userCvs.map((cv) => (
                  <a className="pr-template-card" href={routeUrl(`/${cv.url}`)} target="_blank" rel="noopener noreferrer" key={cv.id}>
                    <div className="pr-template-media">
                      <img src={absoluteUrl(`assets/front/img/user/prevtemplate/${cv.preview_template_image}`)} alt={cv.preview_template_name || 'CV Template'} loading="lazy" />
                    </div>
                    <div className="pr-template-meta">
                      <h4>{cv.preview_template_name || t('CV Template')}</h4>
                      <span>{t('View Template')}</span>
                    </div>
                  </a>
                ))}
              </div>
            </div>
          )}

          {!hasCatalog && userCvs.length === 0 && (
            <div className="pr-empty"><h3>{t('No templates found')}</h3></div>
          )}
        </div>
      </section>
    </Layout>
  );
}

export function Vcards() {
  const { data, t } = useBootstrap();
  const [page, setPage] = useState(null);
  const [activeCat, setActiveCat] = useState('all');
  const isRtl = data.rtl === 1;

  useEffect(() => {
    fetch(api('/api/front/vcards'), { credentials: 'same-origin' })
      .then((r) => r.json())
      .then((d) => setPage(d));
  }, []);

  if (!page) {
    return (
      <Layout title="VCards" breadcrumbTitle="VCards">
        <section className="pr-section"><div className="pr-container" style={{ minHeight: '50vh' }} /></section>
      </Layout>
    );
  }

  const hasCatalog = (page.catalog || []).length > 0;
  const userVcards = page.vcards || [];

  return (
    <Layout title="VCards" breadcrumbTitle="VCards">
      <section className="pr-section">
        <div className="pr-container">
          {hasCatalog && (
            <>
              <div className="pr-section-head">
                <span className="pr-eyebrow">{isRtl ? 'کارت ویزیت دیجیتال و بیولینک' : 'Digital Business Cards'}</span>
                <h2>{isRtl ? 'قالب‌های کارت ویزیت هوشمند و بیولینک' : 'Smart vCard & Bio-Link Catalog'}</h2>
              </div>
              <CategoryFilterBar
                categories={page.categories}
                activeCat={activeCat}
                onSelect={setActiveCat}
                isRtl={isRtl}
              />
              <CatalogGrid
                catalog={page.catalog}
                categories={page.categories}
                activeCat={activeCat}
                isRtl={isRtl}
                t={t}
                kind="vcard"
              />
            </>
          )}

          {activeCat === 'all' && userVcards.length > 0 && (
            <div className="pr-showcase-block">
              <div className="pr-section-head">
                <span className="pr-eyebrow">{isRtl ? 'کارت‌های ویزیت فعال' : 'Live vCard Showcases'}</span>
                <h2>{isRtl ? 'کارت‌های ویزیت کاربران' : t('VCards')}</h2>
              </div>
              <div className="pr-grid-3">
                {userVcards.map((vcard) => (
                  <a className="pr-template-card" href={routeUrl(`/${vcard.url}`)} target="_blank" rel="noopener noreferrer" key={vcard.id}>
                    <div className="pr-template-media">
                      <img src={absoluteUrl(`assets/front/img/user/prevtemplate/${vcard.preview_template_image}`)} alt={vcard.preview_template_name || 'vCard'} loading="lazy" />
                    </div>
                    <div className="pr-template-meta">
                      <h4>{vcard.preview_template_name || t('vCard')}</h4>
                      <span>{t('Preview')}</span>
                    </div>
                  </a>
                ))}
              </div>
            </div>
          )}

          {!hasCatalog && userVcards.length === 0 && (
            <div className="pr-empty"><h3>{t('No vCards found')}</h3></div>
          )}
        </div>
      </section>
    </Layout>
  );
}
