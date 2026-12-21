import React, { useEffect, useState } from 'react';
import { api, routeUrl, absoluteUrl } from '../api';
import { useBootstrap } from '../store-hooks';
import { Layout } from '../components/Layout';
import { SmartLink } from '../components/Header';

export function Home() {
  const { data, t } = useBootstrap();
  const [page, setPage] = useState(null);

  useEffect(() => {
    fetch(api('/api/front/home'), { credentials: 'same-origin' })
      .then((r) => r.json())
      .then((d) => setPage(d));
  }, []);

  if (!page) {
    return (
      <Layout showBreadcrumb={false}>
        <section className="pr-hero">
          <div className="pr-container">
            <div style={{ minHeight: '52vh', display: 'flex', alignItems: 'center', color: '#64748b' }}>
              {t('Loading...')}
            </div>
          </div>
        </section>
      </Layout>
    );
  }

  const be = page.be || {};
  const pbs = page.bs || {};
  const heroBtnUrl =
    be.hero_section_button_url && !/example\.com/i.test(be.hero_section_button_url)
      ? be.hero_section_button_url
      : routeUrl('/pricing');

  return (
    <Layout showBreadcrumb={false}>
      {/* Hero */}
      <section className="pr-hero">
        <div className="pr-container">
          <div className="pr-hero-grid">
            <div>
              {be.hero_section_title && <span className="pr-eyebrow">{be.hero_section_title}</span>}
              <h1 className="pr-hero-title">{be.hero_section_text || data.bs?.website_title}</h1>
              <p className="pr-hero-lead">
                {data.bs?.footer_text || ''}
              </p>
              <div className="pr-hero-actions">
                <SmartLink to={heroBtnUrl} className="pr-btn pr-btn-primary pr-btn-lg">
                  {be.hero_section_button_text || t('Explore Plans')}
                </SmartLink>
                <SmartLink to={routeUrl('/website-templates')} className="pr-btn pr-btn-secondary pr-btn-lg">
                  {t('Templates')}
                </SmartLink>
                {be.hero_section_video_url && !/example\.com/i.test(be.hero_section_video_url) && (
                  <a href={be.hero_section_video_url} target="_blank" rel="noopener noreferrer" className="pr-btn pr-btn-secondary pr-btn-lg">
                    <i className="fas fa-play" style={{ fontSize: 12 }} />
                    {t('Watch Demo')}
                  </a>
                )}
              </div>
            </div>

            <div className="pr-hero-visual">
              {be.hero_img && (
                <div className="pr-hero-frame">
                  <img src={absoluteUrl(`assets/front/img/${be.hero_img}`)} alt={be.hero_section_title || 'Hero'} />
                </div>
              )}
            </div>
          </div>
        </div>
      </section>

      {/* Intro / About */}
      {pbs.intro_section === 1 && (
        <section className="pr-section pr-section-alt">
          <div className="pr-container">
            <div className="pr-split">
              <div className="pr-split-media">
                {pbs.intro_main_image && (
                  <img src={absoluteUrl(`assets/front/img/${pbs.intro_main_image}`)} alt={pbs.intro_title || ''} loading="lazy" />
                )}
              </div>
              <div className="pr-split-body">
                {pbs.intro_title && <span className="pr-eyebrow">{pbs.intro_title}</span>}
                {pbs.intro_subtitle && <h2>{pbs.intro_subtitle}</h2>}
                <div className="pr-prose" dangerouslySetInnerHTML={{ __html: pbs.intro_text || '' }} />
              </div>
            </div>
          </div>
        </section>
      )}

      {/* Features Bento */}
      {pbs.feature_section === 1 && (page.features || []).length > 0 && (
        <section className="pr-section">
          <div className="pr-container">
            <div className="pr-section-head">
              {pbs.feature_title && <span className="pr-eyebrow">{pbs.feature_title}</span>}
              <h2>{pbs.feature_title || t('Features')}</h2>
            </div>
            <div className="pr-bento">
              {(page.features || []).map((feature) => (
                <article className="pr-bento-card" key={feature.id}>
                  <div className="pr-feature-icon">
                    <i className={feature.icon} />
                  </div>
                  <h3>{feature.title}</h3>
                  <p>{feature.text}</p>
                </article>
              ))}
            </div>
          </div>
        </section>
      )}

      {/* Work Process */}
      {pbs.process_section === 1 && (page.processes || []).length > 0 && (
        <section className="pr-section pr-section-alt">
          <div className="pr-container">
            <div className="pr-section-head is-center">
              {pbs.work_process_title && <span className="pr-eyebrow">{pbs.work_process_title}</span>}
              {pbs.work_process_subtitle && <h2>{pbs.work_process_subtitle}</h2>}
            </div>
            <div className="pr-grid-4">
              {(page.processes || []).map((process, key) => (
                <div className="pr-step-card" key={process.id}>
                  <div className="pr-step-img">
                    <img src={absoluteUrl(`assets/front/img/process/${process.image}`)} alt={process.title} loading="lazy" />
                    <span className="pr-step-num">{key < 9 ? `0${key + 1}` : key + 1}</span>
                  </div>
                  <h4>{process.title}</h4>
                </div>
              ))}
            </div>
          </div>
        </section>
      )}

      {/* Templates */}
      {pbs.templates_section === 1 && (page.templates || []).length > 0 && (
        <section className="pr-section">
          <div className="pr-container">
            <div className="pr-section-head is-center">
              {pbs.preview_templates_title && <span className="pr-eyebrow">{pbs.preview_templates_title}</span>}
              {pbs.preview_templates_subtitle && <h2>{pbs.preview_templates_subtitle}</h2>}
            </div>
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
          </div>
        </section>
      )}

      {/* Featured Users */}
      {pbs.featured_users_section === 1 && (page.featured_users || []).length > 0 && (
        <section className="pr-section pr-section-alt">
          <div className="pr-container">
            <div className="pr-section-head">
              {pbs.featured_users_title && <span className="pr-eyebrow">{pbs.featured_users_title}</span>}
              {pbs.featured_users_subtitle && <h2>{pbs.featured_users_subtitle}</h2>}
            </div>
            <div className="pr-grid-4">
              {(page.featured_users || []).map((u) => (
                <UserCard key={u.id} u={u} t={t} />
              ))}
            </div>
          </div>
        </section>
      )}

      {/* Pricing */}
      {pbs.pricing_section === 1 && (page.packages || []).length > 0 && (
        <section className="pr-section">
          <div className="pr-container">
            <div className="pr-section-head is-center">
              {pbs.pricing_title && <span className="pr-eyebrow">{pbs.pricing_title}</span>}
              {pbs.pricing_subtitle && <h2>{pbs.pricing_subtitle}</h2>}
            </div>
            <PricingTabs terms={page.terms} packages={page.packages} t={t} be={be} />
          </div>
        </section>
      )}

      {/* Testimonials */}
      {pbs.testimonial_section === 1 && (page.testimonials || []).length > 0 && (
        <section className="pr-section pr-section-alt">
          <div className="pr-container">
            <div className="pr-section-head">
              {pbs.testimonial_title && <span className="pr-eyebrow">{pbs.testimonial_title}</span>}
              {pbs.testimonial_subtitle && <h2>{pbs.testimonial_subtitle}</h2>}
            </div>
            <div className="pr-grid-3">
              {(page.testimonials || []).map((testimonial) => (
                <div className="pr-quote-card" key={testimonial.id}>
                  <p>{testimonial.comment}</p>
                  <div className="pr-quote-author">
                    <img
                      src={testimonial.image ? absoluteUrl(`assets/front/img/testimonials/${testimonial.image}`) : absoluteUrl('assets/front/img/thumb-1.jpg')}
                      alt={testimonial.name}
                      loading="lazy"
                    />
                    <div>
                      <h5>{testimonial.name}</h5>
                      <small>{testimonial.rank}</small>
                    </div>
                  </div>
                </div>
              ))}
            </div>
          </div>
        </section>
      )}

      {/* Blogs */}
      {pbs.news_section === 1 && (page.blogs || []).length > 0 && (
        <section className="pr-section">
          <div className="pr-container">
            <div className="pr-section-head is-center">
              {pbs.blog_title && <span className="pr-eyebrow">{pbs.blog_title}</span>}
              {pbs.blog_subtitle && <h2>{pbs.blog_subtitle}</h2>}
            </div>
            <div className="pr-grid-2">
              {(page.blogs || []).map((blog) => (
                <article className="pr-blog-card" key={blog.id}>
                  <a className="pr-blog-img" href={blog.url}>
                    <img src={absoluteUrl(`assets/front/img/blogs/${blog.main_image}`)} alt={blog.title} loading="lazy" />
                  </a>
                  <BlogEntryMeta blog={blog} t={t} />
                </article>
              ))}
            </div>
          </div>
        </section>
      )}

      {/* Partners */}
      {pbs.partners_section === 1 && (page.partners || []).length > 0 && (
        <section className="pr-section pr-section-alt" style={{ paddingBlock: 52 }}>
          <div className="pr-container">
            <div className="pr-partners">
              {(page.partners || []).map((partner) => (
                <a href={partner.url} target="_blank" rel="noopener noreferrer" key={partner.id}>
                  <img src={absoluteUrl(`assets/front/img/partners/${partner.image}`)} alt="" loading="lazy" />
                </a>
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
    <div className="pr-blog-body">
      <div className="pr-blog-meta">
        <a href={routeUrl('/blogs').concat(`?category=${blog.category_id}`)}>{blog.category_name}</a>
        <span>{blog.created_at}</span>
      </div>
      <h3><a href={blog.url}>{blog.title}</a></h3>
      <a href={blog.url} style={{ color: '#0f766e', fontWeight: 600, fontSize: '0.9rem', textDecoration: 'none' }}>
        {t('Read More')}
      </a>
    </div>
  );
}

export function UserCard({ u, t }) {
  return (
    <div className="pr-user-card">
      <img className="pr-user-avatar" src={u.photo} alt={u.name} loading="lazy" />
      <div>
        <h4>{u.name}</h4>
        <div className="pr-user-handle">@{u.username}</div>
      </div>
      <div className="pr-user-actions">
        <a href={u.url} className="pr-btn pr-btn-primary" style={{ height: 34, paddingInline: 14, fontSize: '0.82rem' }} target="_blank" rel="noopener noreferrer">
          {t('View Profile')}
        </a>
        {u.can_follow && !u.is_following && (
          <a href={u.follow_url} className="pr-btn pr-btn-secondary" style={{ height: 34, paddingInline: 14, fontSize: '0.82rem' }}>
            {t('Follow')}
          </a>
        )}
        {u.can_follow && u.is_following && (
          <a href={u.unfollow_url} className="pr-btn pr-btn-secondary" style={{ height: 34, paddingInline: 14, fontSize: '0.82rem' }}>
            {t('Unfollow')}
          </a>
        )}
      </div>
      {(u.socials || []).length > 0 && (
        <ul className="pr-user-socials">
          {u.socials.map((social, i) => (
            <li key={i}>
              <a href={social.url} target="_blank" rel="noopener noreferrer" aria-label={social.icon || 'social'}>
                <i className={social.icon} />
              </a>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

export function PricingTabs({ terms, packages, t, be }) {
  const [activeTerm, setActiveTerm] = useState(null);
  const effectiveTerms = terms && terms.length ? terms : ['Monthly'];
  const current = activeTerm || effectiveTerms[0];

  const shown = (packages || []).filter((p) => (p.term_raw || '').toLowerCase() === current.toLowerCase());

  return (
    <div>
      {effectiveTerms.length > 1 && (
        <div style={{ textAlign: 'center' }}>
          <div className="pr-term-tabs" role="tablist">
            {effectiveTerms.map((term) => (
              <button
                type="button"
                role="tab"
                aria-selected={current === term}
                className={`pr-term-tab${current === term ? ' is-active' : ''}`}
                key={term}
                onClick={() => setActiveTerm(term)}
              >
                {t(term)}
              </button>
            ))}
          </div>
        </div>
      )}
      <div className="pr-grid-3">
        {shown.map((pkg, idx) => (
          <div className={`pr-plan-card${shown.length === 3 && idx === 1 ? ' is-featured' : ''}`} key={pkg.id}>
            <div>
              <h3 className="pr-plan-title">{pkg.title}</h3>
              <p className="pr-plan-price">
                {pkg.price != null && be.base_currency_symbol_position === 'left' ? be.base_currency_symbol : ''}
                {pkg.price == null ? t('Free') : pkg.price}
                {pkg.price != null && be.base_currency_symbol_position === 'right' ? be.base_currency_symbol : ''}
                <span>/ {pkg.term}</span>
              </p>
            </div>
            <ul className="pr-plan-features">
              {pkg.items.map((item, i) => (
                <li className={item.checked ? '' : 'is-off'} key={i}>
                  <span className={`pr-plan-check ${item.checked ? 'is-on' : 'is-off'}`}>
                    {item.checked ? '✓' : '×'}
                  </span>
                  <span>
                    {t(item.key)}
                    {item.note === 'unlimited' ? ` ${t('unlimited')}` : item.note}
                  </span>
                </li>
              ))}
            </ul>
            <div className="pr-plan-actions">
              {pkg.trial && (
                <a href={pkg.trial_url} className="pr-btn pr-btn-secondary">{t('Trial')}</a>
              )}
              <a href={pkg.url} className="pr-btn pr-btn-primary">
                {pkg.price == null ? t('Signup') : t('Purchase')}
              </a>
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}
