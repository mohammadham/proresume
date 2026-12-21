import React, { useEffect, useState } from 'react';
import { api, absoluteUrl } from '../api';
import { useBootstrap } from '../store-hooks';
import { Layout } from '../components/Layout';

export function Templates() {
  const { t } = useBootstrap();
  const [page, setPage] = useState(null);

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

  return (
    <Layout title="Templates" breadcrumbTitle="Templates">
      <section className="pr-section">
        <div className="pr-container">
          {(page.templates || []).length === 0 ? (
            <div className="pr-empty"><h3>{t('No templates found')}</h3></div>
          ) : (
            <div className="pr-grid-3">
              {(page.templates || []).map((template) => (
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
          )}
        </div>
      </section>
    </Layout>
  );
}

export function CvTemplates() {
  const { t } = useBootstrap();
  const [page, setPage] = useState(null);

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

  return (
    <Layout title="CV Templates" breadcrumbTitle="CV Templates">
      <section className="pr-section">
        <div className="pr-container">
          {(page.cvs || []).length === 0 ? (
            <div className="pr-empty"><h3>{t('No templates found')}</h3></div>
          ) : (
            <div className="pr-grid-3">
              {(page.cvs || []).map((cv) => (
                <a className="pr-template-card" href={`//${cv.url}`} target="_blank" rel="noopener noreferrer" key={cv.id}>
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
          )}
        </div>
      </section>
    </Layout>
  );
}

export function Vcards() {
  const { t } = useBootstrap();
  const [page, setPage] = useState(null);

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

  return (
    <Layout title="VCards" breadcrumbTitle="VCards">
      <section className="pr-section">
        <div className="pr-container">
          {(page.vcards || []).length === 0 ? (
            <div className="pr-empty"><h3>{t('No vCards found')}</h3></div>
          ) : (
            <div className="pr-grid-3">
              {(page.vcards || []).map((vcard) => (
                <a className="pr-template-card" href={`/${vcard.url}`} target="_blank" rel="noopener noreferrer" key={vcard.id}>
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
          )}
        </div>
      </section>
    </Layout>
  );
}
