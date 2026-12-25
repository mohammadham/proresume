import React, { useEffect, useState } from 'react';
import DOMPurify from 'dompurify';
import { api, routeUrl, absoluteUrl } from '../api';
import { useBootstrap } from '../store-hooks';
import { Layout } from '../components/Layout';
import { BlogEntryMeta } from './Home';

export function Blogs() {
  const { t } = useBootstrap();
  const [page, setPage] = useState(null);

  useEffect(() => {
    const params = new URLSearchParams(window.location.search);
    fetch(api(`/api/front/blogs?${params.toString()}`), { credentials: 'same-origin' })
      .then((r) => r.json())
      .then((d) => setPage(d));
  }, []);

  if (!page) {
    return (
      <Layout title="Blog" breadcrumbTitle="Blog">
        <section className="pr-section"><div className="pr-container" style={{ minHeight: '50vh' }} /></section>
      </Layout>
    );
  }

  const catId = new URLSearchParams(window.location.search).get('category');

  return (
    <Layout title="Blog" breadcrumbTitle="Blog">
      <section className="pr-section">
        <div className="pr-container">
          <div className="pr-blog-layout">
            <div>
              {(page.blogs || []).length === 0 ? (
                <div className="pr-empty"><h3>{t('No blog posts found')}</h3></div>
              ) : (
                <div className="pr-blog-stack">
                  {(page.blogs || []).map((blog) => (
                    <article className="pr-blog-card" key={blog.id}>
                      {blog.main_image && (
                        <a className="pr-blog-img" href={blog.url}>
                          <img src={absoluteUrl(`assets/front/img/blogs/${blog.main_image}`)} alt={blog.title} loading="lazy" />
                        </a>
                      )}
                      <BlogEntryMeta blog={blog} t={t} />
                    </article>
                  ))}
                </div>
              )}

              {page.last_page > 1 && (
                <ul className="pr-pagination">
                  {Array.from({ length: page.last_page }, (_, i) => i + 1).map((n) => (
                    <li className={n === page.current_page ? 'is-active' : ''} key={n}>
                      <a href={routeUrl('/blogs') + `?page=${n}${catId ? `&category=${catId}` : ''}`}>{n}</a>
                    </li>
                  ))}
                </ul>
              )}
            </div>

            <aside className="pr-sidebar-card">
              <h4>{t('All Categories')}</h4>
              <ul className="pr-cat-list">
                <li className={!catId ? 'is-active' : ''}>
                  <a href={routeUrl('/blogs')}>{t('All')}</a>
                </li>
                {(page.bcats || []).map((bcat) => (
                  <li className={String(catId) === String(bcat.id) ? 'is-active' : ''} key={bcat.id}>
                    <a href={routeUrl('/blogs') + `?category=${bcat.id}`}>{bcat.name}</a>
                  </li>
                ))}
              </ul>
            </aside>
          </div>
        </div>
      </section>
    </Layout>
  );
}

export function BlogDetails() {
  const { t } = useBootstrap();
  const [page, setPage] = useState(null);
  const pathParts = window.location.pathname.split('/').filter(Boolean);
  const slug = pathParts[pathParts.indexOf('blog') + 1];
  const id = pathParts[pathParts.indexOf('blog') + 2];

  useEffect(() => {
    fetch(api(`/api/front/blogs/${slug}/${id}`), { credentials: 'same-origin' })
      .then((r) => r.json())
      .then((d) => setPage(d));
  }, [id, slug]);

  const disqus = (page && page.disqus) || {};
  const disqusEnabled = Boolean(disqus.enabled && disqus.shortname);
  const disqusShortname = disqus.shortname || '';
  useEffect(() => {
    if (!disqusEnabled) return undefined;
    document.querySelectorAll('script[data-disqus]').forEach((el) => el.remove());
    const s = document.createElement('script');
    s.src = `https://${disqusShortname}.disqus.com/embed.js`;
    s.setAttribute('data-timestamp', String(+new Date()));
    s.dataset.disqus = '1';
    (document.head || document.body).appendChild(s);
    return () => s.remove();
  }, [disqusEnabled, disqusShortname]);

  if (!page) {
    return (
      <Layout title="Blog Details" breadcrumbTitle="Blog Details">
        <section className="pr-section"><div className="pr-container" style={{ minHeight: '50vh' }} /></section>
      </Layout>
    );
  }

  const blog = page.blog;
  const shareUrl = encodeURIComponent(window.location.href);

  return (
    <Layout title={blog.title || 'Blog Details'} breadcrumbTitle="Blog Details">
      <section className="pr-section">
        <div className="pr-container">
          <div className="pr-blog-layout">
            <article className="pr-card">
              {blog.main_image && (
                <img className="pr-article-cover" src={absoluteUrl(`assets/front/img/blogs/${blog.main_image}`)} alt={blog.title} />
              )}
              <h2 style={{ margin: '0 0 18px', fontSize: 'clamp(1.5rem, 2.5vw, 2rem)', fontWeight: 800, color: '#0f172a' }}>
                {blog.title}
              </h2>
              <div className="pr-prose summernote-content" dangerouslySetInnerHTML={{ __html: DOMPurify.sanitize(blog.content || '') }} />

              <div className="pr-share-row">
                <strong style={{ fontSize: '0.9rem' }}>{t('Share')}</strong>
                <a href={`https://www.facebook.com/sharer/sharer.php?u=${shareUrl}`} target="_blank" rel="noopener noreferrer" aria-label="Facebook">
                  <i className="fab fa-facebook-f" />
                </a>
                <a href={`https://twitter.com/intent/tweet?url=${shareUrl}`} target="_blank" rel="noopener noreferrer" aria-label="Twitter">
                  <i className="fab fa-twitter" />
                </a>
                <a href={`https://www.linkedin.com/shareArticle?mini=true&url=${shareUrl}&title=${encodeURIComponent(blog.title || '')}`} target="_blank" rel="noopener noreferrer" aria-label="LinkedIn">
                  <i className="fab fa-linkedin-in" />
                </a>
              </div>

              <div id="disqus_thread" style={{ marginTop: 28 }} />
            </article>

            <aside className="pr-sidebar-card">
              <h4>{t('All Categories')}</h4>
              <ul className="pr-cat-list">
                <li><a href={routeUrl('/blogs')}>{t('All')}</a></li>
                {(page.bcats || []).map((bcat) => (
                  <li key={bcat.id}>
                    <a href={routeUrl('/blogs') + `?category=${bcat.id}`}>{bcat.name}</a>
                  </li>
                ))}
              </ul>
            </aside>
          </div>
        </div>
      </section>
    </Layout>
  );
}
