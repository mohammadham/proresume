import React, { useEffect, useState } from 'react';
import { api, routeUrl, absoluteUrl } from '../api';
import { themeEnhance } from '../theme';
import { rgba } from '../utils';
import { useBootstrap } from '../store-hooks';
import { Layout } from '../components/Layout';
import { SmartLink } from '../components/Header';

export function Home() {
  const { data, t } = useBootstrap();
  const [page, setPage] = useState(null);
  const bs = data.bs || {};

  useEffect(() => {
    fetch(api('/api/front/home'), { credentials: 'same-origin' })
      .then((r) => r.json())
      .then((d) => { setPage(d); setTimeout(themeEnhance, 0); });
  }, []);

  if (!page) return <Layout showBreadcrumb={false}><div style={{ minHeight: '60vh' }} /></Layout>;

  const be = page.be || {};
  const pbs = page.bs || {};

  return (
    <Layout showBreadcrumb={false}>
      {/*====== Start Saas-banner section ======*/}
      <section className="saas-banner">
        <div className="shape">
          <img data-src={absoluteUrl('assets/front/img/shape-1.png')} className="img-fluid img-1 lazy" alt="" />
          <img data-src={absoluteUrl('assets/front/img/shape-2.png')} className="img-fluid img-2 lazy" alt="" />
        </div>
        <div className="container">
          <div className="row align-items-center">
            <div className="col-lg-6">
              <div className="hero-content">
                <span className="span">{be.hero_section_title}</span>
                <h1>{be.hero_section_text}</h1>
                <ul>
                  {be.hero_section_button_url && (
                    <li>
                      <a href={be.hero_section_button_url} className="main-btn">
                        {be.hero_section_button_text}
                        <i className="fal fa-long-arrow-alt-right" />
                      </a>
                    </li>
                  )}
                  {be.hero_section_video_url && (
                    <li>
                      <a href={be.hero_section_video_url} className="video-popup"><i className="fas fa-play" /></a>
                    </li>
                  )}
                </ul>
              </div>
            </div>
            <div className="col-lg-6">
              <div className="hero-img">
                <img data-src={absoluteUrl(`assets/front/img/${be.hero_img}`)} className="img-fluid lazy" alt="" />
              </div>
            </div>
          </div>
        </div>
      </section>
      {/*====== End Saas-banner section ======*/}

      {pbs.intro_section === 1 && (
        <section className="saas-analysis pt-120 pb-80">
          <div className="container">
            <div className="row align-items-center">
              <div className="col-lg-7">
                <div className="choose-img mb-40">
                  <img data-src={absoluteUrl(`assets/front/img/${pbs.intro_main_image}`)} className="img-fluid lazy" alt="" />
                </div>
              </div>
              <div className="col-lg-5">
                <div className="choose-content-box mb-40">
                  <div className="section-title-one section-title-two mb-20">
                    <span className="span">{pbs.intro_title}</span>
                    <h2>{pbs.intro_subtitle}</h2>
                  </div>
                  <p dangerouslySetInnerHTML={{ __html: pbs.intro_text || '' }} />
                </div>
              </div>
            </div>
          </div>
        </section>
      )}

      {pbs.feature_section === 1 && (
        <section className="saas-features pb-80">
          <div className="container">
            <div className="row">
              <div className="col-lg-6">
                <div className="section-title-one section-title-two">
                  {pbs.feature_title && <span className="span">{pbs.feature_title}</span>}
                </div>
              </div>
            </div>
            <div className="row">
              {(page.features || []).map((feature) => (
                <div className="col-lg-4 col-md-6 col-sm-12" key={feature.id}>
                  <div className="features-item mb-40">
                    <i className={feature.icon} />
                    <h4>{feature.title}</h4>
                    <p>{feature.text}</p>
                  </div>
                </div>
              ))}
            </div>
          </div>
        </section>
      )}

      {pbs.process_section === 1 && (
        <section className="saas-project">
          <div className="container">
            <div className="row justify-content-center">
              <div className="col-lg-6">
                <div className="section-title-one text-center mb-55">
                  {pbs.work_process_title && <span className="span">{pbs.work_process_title}</span>}
                  {pbs.work_process_subtitle && <h2>{pbs.work_process_subtitle}</h2>}
                </div>
              </div>
            </div>
            <div className="work-slide">
              {(page.processes || []).map((process, key) => (
                <div className="work-item" key={process.id}>
                  <div className="work-img">
                    <img data-src={absoluteUrl(`assets/front/img/process/${process.image}`)} className="img-fluid lazy" alt="" />
                    <a href="#" className="count">{key < 9 ? `0${key + 1}` : `${key + 1}`}</a>
                  </div>
                  <div className="work-info">
                    <h5>{process.title}</h5>
                  </div>
                </div>
              ))}
            </div>
          </div>
        </section>
      )}

      {pbs.templates_section === 1 && (
        <section className="saas-features pt-120">
          <div className="container">
            <div className="row justify-content-center text-center">
              <div className="col-lg-6">
                <div className="section-title-one mb-55">
                  <span className="span">{pbs.preview_templates_title}</span>
                  <h2>{pbs.preview_templates_subtitle}</h2>
                </div>
              </div>
            </div>
            <div className="row">
              {(page.templates || []).map((template) => (
                <div className="col-lg-4 col-md-6 col-sm-12" key={template.id}>
                  <div className="features-item mb-40 position-relative overflow-hidden template-card">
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

      {pbs.featured_users_section === 1 && (
        <section className="saas-featured-users pt-120 pb-120">
          <div className="container">
            <div className="row">
              <div className="col-lg-6">
                <div className="section-title-one section-title-two mb-50">
                  {pbs.featured_users_title && <span className="span">{pbs.featured_users_title}</span>}
                  {pbs.featured_users_subtitle && <h2>{pbs.featured_users_subtitle}</h2>}
                </div>
              </div>
            </div>
            <div className="user-slide">
              {(page.featured_users || []).map((u) => (
                <UserCard key={u.id} u={u} t={t} />
              ))}
            </div>
          </div>
        </section>
      )}

      {pbs.pricing_section === 1 && (
        <section className="saas-pricing pt-110 pb-120">
          <div className="container">
            <div className="row justify-content-center">
              <div className="col-lg-6">
                <div className="section-title-one text-center mb-50">
                  {pbs.pricing_title && <span className="span">{pbs.pricing_title}</span>}
                  {pbs.pricing_subtitle && <h2>{pbs.pricing_subtitle}</h2>}
                </div>
              </div>
            </div>
            <PricingTabs terms={page.terms} packages={page.packages} t={t} be={be} />
          </div>
        </section>
      )}

      {pbs.testimonial_section === 1 && (
        <section className="saas-testimonial pb-120">
          <div className="container">
            <div className="row">
              <div className="col-lg-6">
                <div className="section-title-one section-title-two mb-50">
                  {pbs.testimonial_title && <span className="span">{pbs.testimonial_title}</span>}
                  {pbs.testimonial_subtitle && <h2>{pbs.testimonial_subtitle}</h2>}
                </div>
              </div>
            </div>
            <div className="testimonial-slide">
              {(page.testimonials || []).map((testimonial) => (
                <div className="testimonial-item" key={testimonial.id}>
                  <div className="thumb">
                    <img
                      className="lazy"
                      data-src={testimonial.image ? absoluteUrl(`assets/front/img/testimonials/${testimonial.image}`) : absoluteUrl('assets/front/img/thumb-1.jpg')}
                      alt=""
                    />
                  </div>
                  <div className="content">
                    <p>{testimonial.comment}</p>
                    <h5>{testimonial.name}</h5>
                    <small>{testimonial.rank}</small>
                  </div>
                </div>
              ))}
            </div>
          </div>
        </section>
      )}

      {pbs.news_section === 1 && (
        <section className="saas-blog pb-80">
          <div className="container">
            <div className="row justify-content-center">
              <div className="col-lg-6">
                <div className="section-title-one text-center mb-50">
                  {pbs.blog_title && <span className="span">{pbs.blog_title}</span>}
                  {pbs.blog_subtitle && <h2>{pbs.blog_subtitle}</h2>}
                </div>
              </div>
            </div>
            <div className="row">
              {(page.blogs || []).map((blog) => (
                <div className="col-lg-6" key={blog.id}>
                  <div className="blog-item mb-40">
                    <BlogEntryMeta blog={blog} t={t} />
                    <a className="post-img d-block" href={blog.url}>
                      <img data-src={absoluteUrl(`assets/front/img/blogs/${blog.main_image}`)} className="img-fluid lazy" alt="" />
                    </a>
                  </div>
                </div>
              ))}
            </div>
          </div>
        </section>
      )}

      {pbs.partners_section === 1 && (
        <section className="saas-sponsor">
          <div className="container">
            <div className="row sponsor-slide">
              {(page.partners || []).map((partner) => (
                <div className="col-lg-3 sponsor-item" key={partner.id}>
                  <a href={partner.url} target="_blank" rel="noopener noreferrer">
                    <img data-src={absoluteUrl(`assets/front/img/partners/${partner.image}`)} className="img-fluid lazy" alt="" />
                  </a>
                </div>
              ))}
            </div>
          </div>
        </section>
      )}
    </Layout>
  );
}

export function BlogEntryMeta({ blog, t }) {
  return (
    <div className="entry-content">
      <div className="entry-meta">
        <ul>
          <li>
            <span>
              <i className="fas fa-user" />
              <a href={routeUrl('/blogs').concat(`?category=${blog.category_id}`)}>{blog.category_name}</a>
            </span>
          </li>
          <li>
            <span>
              <i className="fas fa-calendar-alt" />
              <a href="#">{blog.created_at}</a>
            </span>
          </li>
        </ul>
      </div>
      <h3 className="title"><a href={blog.url}>{blog.title}</a></h3>
      <a href={blog.url} className="read-btn">{t('Read More')}</a>
    </div>
  );
}

export function UserCard({ u, t }) {
  return (
    <div className="user-item">
      <div className="title">
        <img className="lazy" data-src={u.photo} alt="user" />
        <h5>{u.name}</h5>
        <span>{u.username}</span>
      </div>
      <div className="user-button">
        <ul>
          <li>
            <a href={u.url} className="main-btn" target="_blank" rel="noopener noreferrer">
              <i className="fas fa-eye" />{t('View Profile')}
            </a>
          </li>
          {u.can_follow && !u.is_following && (
            <li>
              <a href={u.follow_url} className="main-btn"><i className="fal fa-user-plus" />{t('Follow')}</a>
            </li>
          )}
          {u.can_follow && u.is_following && (
            <li>
              <a href={u.unfollow_url} className="main-btn"><i className="fal fa-user-minus" />{t('Unfollow')}</a>
            </li>
          )}
        </ul>
      </div>
      <div className="social-box">
        <ul className="social-link">
          {(u.socials || []).map((social, i) => (
            <li key={i}><a href={social.url} className="facebook" target="_blank" rel="noopener noreferrer"><i className={social.icon} /></a></li>
          ))}
        </ul>
      </div>
    </div>
  );
}

export function PricingTabs({ terms, packages, t, be, featured }) {
  const [activeTerm, setActiveTerm] = useState(null);
  const effectiveTerms = terms && terms.length ? terms : ['Monthly'];
  const current = activeTerm || effectiveTerms[0];

  const shown = (packages || []).filter((p) => {
    const termKey = (p.term_raw || '').toLowerCase();
    return termKey === current.toLowerCase();
  });

  return (
    <React.Fragment>
      {effectiveTerms.length > 1 && (
        <div className="row justify-content-center">
          <div className="col-lg-4">
            <div className="pricing-tabs text-center">
              <ul className="nav nav-tabs">
                {effectiveTerms.map((term) => (
                  <li className="nav-item mr-1" key={term}>
                    <a
                      className={`nav-link${current === term ? ' active' : ''}`}
                      href="#"
                      onClick={(e) => { e.preventDefault(); setActiveTerm(term); }}
                    >
                      {t(term)}
                    </a>
                  </li>
                ))}
              </ul>
            </div>
          </div>
        </div>
      )}
      <div className="pricing-wrapper tab-content">
        <div className="tab-pane show active fade">
          <div className="row no-gutters">
            {shown.map((pkg) => (
              <div className="col-lg-4 col-md-6 col-sm-12" key={pkg.id}>
                <div className="pricing-item">
                  <div className="title">
                    <h3>{pkg.title}</h3>
                    <h2 className="price">
                      {pkg.price != null && be.base_currency_symbol_position === 'left' ? be.base_currency_symbol : ''}
                      {pkg.price == null ? t('Free') : pkg.price}
                      {pkg.price != null && be.base_currency_symbol_position === 'right' ? be.base_currency_symbol : ''}
                      <span className="month">/ {pkg.term}</span>
                    </h2>
                  </div>
                  <div className="pricing-body">
                    <ul className="list">
                      {pkg.items.map((item, i) => (
                        <li className={item.checked ? 'checked' : 'unchecked'} key={i}>
                          {t(item.key)}
                          {item.note === 'unlimited' ? ` ${t('unlimited')}` : item.note}
                        </li>
                      ))}
                    </ul>
                  </div>
                  <div className="pricing-button">
                    {pkg.trial && (
                      <a href={pkg.trial_url} className="main-btn">{t('Trial')}</a>
                    )}
                    {pkg.price == null
                      ? <a href={pkg.url} className="main-btn">{t('Signup')}</a>
                      : <a href={pkg.url} className="main-btn">{t('Purchase')}</a>}
                  </div>
                </div>
              </div>
            ))}
          </div>
        </div>
      </div>
    </React.Fragment>
  );
}
