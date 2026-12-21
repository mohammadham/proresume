import React, { useEffect, useState } from 'react';
import { api, routeUrl, absoluteUrl } from '../api';
import { themeEnhance } from '../theme';
import { useBootstrap } from '../store-hooks';
import { Layout } from '../components/Layout';
import { BlogEntryMeta } from './Home';

export function Blogs() {
  const { data, t } = useBootstrap();
  const [page, setPage] = useState(null);

  useEffect(() => {
    const params = new URLSearchParams(window.location.search);
    fetch(api(`/api/front/blogs?${params.toString()}`), { credentials: 'same-origin' })
      .then((r) => r.json())
      .then((d) => { setPage(d); setTimeout(themeEnhance, 0); });
  }, []);

  if (!page) return <Layout title="Blog" breadcrumbTitle="Blog"><div style={{ minHeight: '60vh' }} /></Layout>;

  const catId = new URLSearchParams(window.location.search).get('category');

  return (
    <Layout title="Blog" breadcrumbTitle="Blog">
      <section className="saas-blog blog-page pt-120 pb-120">
        <div className="container">
          <div className="row">
            <div className="col-lg-8">
              <div className="row">
                {(page.blogs || []).map((blog) => (
                  <div className="col-lg-12" key={blog.id}>
                    <div className="blog-item">
                      <div className="entry-content pr-4">
                        <BlogEntryMeta blog={blog} t={t} />
                      </div>
                      <a className="post-img d-block" href={blog.url}>
                        <img data-src={absoluteUrl(`assets/front/img/blogs/${blog.main_image}`)} className="img-fluid lazy" alt="" />
                      </a>
                    </div>
                  </div>
                ))}
              </div>
              {page.last_page > 1 && (
                <div>
                  <ul className="pagination">
                    {Array.from({ length: page.last_page }, (_, i) => i + 1).map((n) => (
                      <li className={`page-item${n === page.current_page ? ' active' : ''}`} key={n}>
                        <a
                          className="page-link"
                          href={routeUrl('/blogs') + `?page=${n}${catId ? `&category=${catId}` : ''}`}
                        >
                          {n}
                        </a>
                      </li>
                    ))}
                  </ul>
                </div>
              )}
            </div>
            <div className="col-lg-4">
              <div className="blog-sidebar">
                <div className="blog-box blog-border">
                  <div className="blog-title pl-45">
                    <h4 className="title"><i className="fa fa-list" style={{ marginRight: 10 }} />{t('All Categories')}</h4>
                  </div>
                  <div className="blog-cat-list pl-45 pr-45">
                    <ul>
                      <li className={`single-category${!catId ? ' active' : ''}`}>
                        <a href={routeUrl('/blogs')}>{t('All')}</a>
                      </li>
                      {(page.bcats || []).map((bcat) => (
                        <li className={`single-category${String(catId) === String(bcat.id) ? ' active' : ''}`} key={bcat.id}>
                          <a href={routeUrl('/blogs') + `?category=${bcat.id}`}>{bcat.name}</a>
                        </li>
                      ))}
                    </ul>
                  </div>
                </div>
              </div>
            </div>
          </div>
        </div>
      </section>
    </Layout>
  );
}

export function BlogDetails() {
  const { data, t } = useBootstrap();
  const [page, setPage] = useState(null);
  const pathParts = window.location.pathname.split('/').filter(Boolean);
  const slug = pathParts[pathParts.indexOf('blog') + 1];
  const id = pathParts[pathParts.indexOf('blog') + 2];

  useEffect(() => {
    fetch(api(`/api/front/blogs/${slug}/${id}`), { credentials: 'same-origin' })
      .then((r) => r.json())
      .then((d) => { setPage(d); setTimeout(themeEnhance, 0); });
  }, [id]);

  // disqus comments live only on the blog-details page, exactly like the blade template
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

  if (!page) return <Layout title="Blog Details" breadcrumbTitle="Blog Details"><div style={{ minHeight: '60vh' }} /></Layout>;

  const blog = page.blog;
  const shareUrl = encodeURIComponent(window.location.href);

  return (
    <Layout title="Blog Details" breadcrumbTitle="Blog Details">
      <section className="blog-details-area pt-120 pb-120">
        <div className="container">
          <div className="row justify-content-center">
            <div className="col-lg-8">
              <div className="blog-details-items">
                <div className="blog-thumb">
                  <img className="lazy" data-src={absoluteUrl(`assets/front/img/blogs/${blog.main_image}`)} alt="blog" />
                </div>
                <div className="blog-details-content">
                  <h3 className="title">{blog.title}</h3>
                  <div className="summernote-content">
                    <p dangerouslySetInnerHTML={{ __html: blog.content || '' }} />
                  </div>
                </div>

                <div className="blog-social">
                  <div className="shop-social d-flex align-items-center">
                    <span>{t('Share')} :</span>
                    <ul className="ml-3 d-flex">
                      <li className="p-1"><a href={`https://www.facebook.com/sharer/sharer.php?u=${shareUrl}`}><i className="fab fa-facebook-f" /></a></li>
                      <li className="p-1"><a href={`https://twitter.com/intent/tweet?text=my share text&amp;url=${shareUrl}`}><i className="fab fa-twitter" /></a></li>
                      <li className="p-1"><a href={`http://www.linkedin.com/shareArticle?mini=true&amp;url=${shareUrl}&amp;title=${blog.title}`}><i className="fab fa-linkedin-in" /></a></li>
                    </ul>
                  </div>
                </div>

                <div className="blog-details-comment mt-5">
                  <div className="comment-lists">
                    <div id="disqus_thread" />
                  </div>
                </div>
              </div>
            </div>
            <div className="col-lg-4 col-md-7 col-sm-9">
              <div className="blog-sidebar">
                <div className="blog-box blog-border">
                  <div className="blog-title pl-45">
                    <h4 className="title"><i className="fa fa-list" style={{ marginRight: 10 }} />{t('All Categories')}</h4>
                  </div>
                  <div className="blog-cat-list pl-45 pr-45">
                    <ul>
                      <li className="single-category"><a href={routeUrl('/blogs')}>{t('All')}</a></li>
                      {(page.bcats || []).map((bcat) => (
                        <li className="single-category" key={bcat.id}>
                          <a href={routeUrl('/blogs') + `?category=${bcat.id}`}>{bcat.name}</a>
                        </li>
                      ))}
                    </ul>
                  </div>
                </div>
              </div>
            </div>
          </div>
        </div>
      </section>
    </Layout>
  );
}
