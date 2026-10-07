import React, { useEffect, useState } from 'react';
import { api, routeUrl, absoluteUrl } from '../api';
import { themeEnhance } from '../theme';
import { useBootstrap } from '../store-hooks';
import { Layout } from '../components/Layout';

export function Templates() {
  const { data, t } = useBootstrap();
  const [page, setPage] = useState(null);
  const bs = data.bs || {};

  useEffect(() => {
    fetch(api('/api/front/templates'), { credentials: 'same-origin' })
      .then((r) => r.json())
      .then((d) => { setPage(d); setTimeout(themeEnhance, 0); });
  }, []);

  if (!page) return <Layout title="Templates" breadcrumbTitle="Templates"><div style={{ minHeight: '60vh' }} /></Layout>;

  return (
    <Layout title="Templates" breadcrumbTitle="Templates">
      {page.templates_section === 1 && (
        <section className="saas-features pt-120">
          <style>{`
            .template-overlay {
              position: absolute;
              top: 0; left: 0; right: 0; bottom: 0;
              background: rgba(0, 0, 0, 0.5);
              opacity: 0;
              transition: 0.3s ease;
            }
            .features-item:hover .template-overlay { opacity: 1; }
          `}</style>
          <div className="container">
            <div className="row">
              {(page.templates || []).map((template) => (
                <div className="col-lg-4 col-md-6 col-sm-12" key={template.id}>
                  <div className="features-item mb-40 position-relative overflow-hidden">
                    <a href={template.url} target="_blank" rel="noopener noreferrer">
                      <img src={absoluteUrl(`assets/front/img/template-previews/${template.template_img}`)} alt={template.name} className="w-100 lazy" />
                      <div className="template-overlay d-flex align-items-center justify-content-center">
                        <h5 className="text-white m-0">{template.template_name}</h5>
                      </div>
                    </a>
                  </div>
                </div>
              ))}
            </div>
          </div>
        </section>
      )}
    </Layout>
  );
}

export function CvTemplates() {
  const [page, setPage] = useState(null);

  useEffect(() => {
    fetch(api('/api/front/cv-templates'), { credentials: 'same-origin' })
      .then((r) => r.json())
      .then((d) => setPage(d));
  }, []);

  if (!page) return <Layout title="CV Templates" breadcrumbTitle="CV Templates"><div style={{ minHeight: '60vh' }} /></Layout>;

  return (
    <Layout title="CV Templates" breadcrumbTitle="CV Templates">
      <section className="cv-template-section py-120 pt-80 bg-light">
        <div className="container">
          <div className="row justify-content-center">
            {(page.cvs || []).map((cv) => (
              <div className="col-lg-4 col-md-6 col-sm-12 mb-4" key={cv.id}>
                <div className="cv-card position-relative overflow-hidden rounded-4 shadow-sm border-0">
                  <a href={`//${cv.url}`} target="_blank" rel="noopener noreferrer" className="d-block">
                    <div className="cv-img-wrapper">
                      <img src={absoluteUrl(`assets/front/img/user/prevtemplate/${cv.preview_template_image}`)} alt="CV Template" className="cv-img w-100" />
                    </div>
                    <div className="cv-hover-overlay d-flex align-items-center justify-content-center">
                      <span className="btn btn-primary px-4 py-2">View Template</span>
                    </div>
                  </a>
                </div>
              </div>
            ))}
          </div>
        </div>
      </section>
    </Layout>
  );
}

export function Vcards() {
  const { data, t } = useBootstrap();
  const [page, setPage] = useState(null);

  useEffect(() => {
    fetch(api('/api/front/vcards'), { credentials: 'same-origin' })
      .then((r) => r.json())
      .then((d) => setPage(d));
  }, []);

  if (!page) return <Layout title="VCards" breadcrumbTitle="VCards"><div style={{ minHeight: '60vh' }} /></Layout>;

  return (
    <Layout title="VCards" breadcrumbTitle="VCards">
      <section className="saas-features pt-120">
        <div className="container">
          {(page.vcards || []).length === 0 ? (
            <h4 className="text-center pb-120">{t('No vCards found')}</h4>
          ) : (
            <div className="row">
              {(page.vcards || []).map((vcard) => (
                <div className="col-lg-4 col-md-6 col-sm-12 mb-30" key={vcard.id}>
                  <a className="d-block features-item p-0" href={`/${vcard.url}`} target="_blank" rel="noopener noreferrer">
                    <div className="vcard-thumb">
                      <img src={absoluteUrl(`assets/front/img/user/prevtemplate/${vcard.preview_template_image}`)} alt="vCard Preview" className="img-fluid" />
                    </div>
                  </a>
                  <h4 className="d-flex justify-content-center align-items-center pt-20">
                    <a href={`/${vcard.url}`} target="_blank" rel="noopener noreferrer">{vcard.preview_template_name}</a>
                  </h4>
                </div>
              ))}
            </div>
          )}
        </div>
      </section>
    </Layout>
  );
}
