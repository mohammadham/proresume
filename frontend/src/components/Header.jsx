import React, { useEffect, useState } from 'react';
import { Link, useLocation } from 'react-router-dom';
import { routeUrl, isInternalLink, absoluteUrl } from '../api';
import { useBootstrap } from '../store-hooks';

const HOME = () => routeUrl('/');

/** Renders app routes via React Router, everything else as a normal anchor. */
export function SmartLink({ to, ...props }) {
  if (!isInternalLink(to)) {
    return <a href={to} {...props} />;
  }
  const prefix = (window.__SITEBASE__ || '') + '/';
  const rest = to.startsWith(prefix) ? to.slice(prefix.length) : to.replace(/^\//, '');
  return <Link to={`/${rest}`} {...props} />;
}

/** View Profile / template links must open in a new tab like the Blade era. */
export function ExternalLink({ to, ...props }) {
  return <a href={to} target="_blank" rel="noopener noreferrer" {...props} />;
}

export function Header() {
  const { data, t } = useBootstrap();
  const location = useLocation();
  const [menuOpen, setMenuOpen] = useState(false);
  const [scrolled, setScrolled] = useState(false);

  const bs = data.bs || {};
  const menus = data.menus || [];
  const user = data.user;

  useEffect(() => {
    const onScroll = () => setScrolled(window.scrollY > 12);
    onScroll();
    window.addEventListener('scroll', onScroll, { passive: true });
    return () => window.removeEventListener('scroll', onScroll);
  }, []);

  useEffect(() => {
    setMenuOpen(false);
  }, [location.pathname]);

  useEffect(() => {
    if (!menuOpen) return undefined;
    const onKey = (e) => {
      if (e.key === 'Escape') setMenuOpen(false);
    };
    const prevOverflow = document.body.style.overflow;
    document.body.style.overflow = 'hidden';
    window.addEventListener('keydown', onKey);
    return () => {
      document.body.style.overflow = prevOverflow;
      window.removeEventListener('keydown', onKey);
    };
  }, [menuOpen]);

  function hrefFor(link) {
    if (link.type === 'home') return HOME();
    if (link.type === 'website_templates') return routeUrl('/website-templates');
    if (link.type === 'cv_templates') return routeUrl('/cv-templates');
    if (link.type === 'vcards') return routeUrl('/vcards');
    if (link.type === 'profiles') return routeUrl('/users');
    if (link.type === 'pricing') return routeUrl('/pricing');
    if (link.type === 'faq') return routeUrl('/faqs');
    if (link.type === 'blogs') return routeUrl('/blogs');
    if (link.type === 'contact') return routeUrl('/contact');
    if (link.type === 'custom') return link.href || '#';
    if (/^\d+$/.test(String(link.type))) return link.slug ? routeUrl(`/p/${link.slug}`) : '#';
    return '#';
  }

  function isActive(href) {
    if (!href || href === '#') return false;
    const cur = location.pathname.replace(/\/+$/, '') || '/';
    try {
      const targetPath = new URL(href, window.location.origin).pathname.replace(/\/+$/, '') || '/';
      return cur === targetPath;
    } catch {
      return false;
    }
  }

  const target = (l) => l.target || '_self';
  const authHref = user ? (data.urls && data.urls.dashboard) || routeUrl('/user/dashboard') : routeUrl('/login');
  const authLabel = user ? t('Dashboard') : t('Login');

  function changeLang(code) {
    if (!code || code === data.lang) return;
    window.location.href = routeUrl('/changelanguage/LANG').replace('LANG', encodeURIComponent(code));
  }

  return (
    <>
      <header className={`pr-header${scrolled ? ' is-scrolled' : ''}`}>
        <div className="pr-header-inner">
          <a href={HOME()} className="pr-brand" aria-label={bs.website_title || 'Home'}>
            {bs.logo ? (
              <img src={absoluteUrl(`assets/front/img/${bs.logo}`)} alt={bs.website_title || 'Logo'} />
            ) : (
              <span className="pr-brand-text">{bs.website_title || 'ProResume'}</span>
            )}
          </a>

          <nav className="pr-nav" aria-label="Primary">
            <ul className="pr-nav-list">
              {menus.map((link, i) => {
                const href = hrefFor(link);
                const hasChildren = Array.isArray(link.children) && link.children.length > 0;
                return (
                  <li className="pr-nav-item" key={i}>
                    <SmartLink
                      to={href}
                      target={target(link)}
                      className={`pr-nav-link${isActive(href) ? ' is-active' : ''}`}
                    >
                      <span>{link.text}</span>
                      {hasChildren && (
                        <svg className="pr-nav-caret" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.8">
                          <path d="M4 6l4 4 4-4" strokeLinecap="round" strokeLinejoin="round" />
                        </svg>
                      )}
                    </SmartLink>
                    {hasChildren && (
                      <ul className="pr-submenu">
                        {link.children.map((l2, j) => (
                          <li key={j}>
                            <SmartLink to={hrefFor(l2)} target={target(l2)}>
                              {l2.text}
                            </SmartLink>
                          </li>
                        ))}
                      </ul>
                    )}
                  </li>
                );
              })}
            </ul>
          </nav>

          <div className="pr-header-actions">
            {(data.langs || []).length > 0 && (
              <label className="pr-lang-wrap" aria-label={t('Language')}>
                <svg className="pr-lang-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8">
                  <circle cx="12" cy="12" r="9" />
                  <path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18" />
                </svg>
                <select
                  className="pr-lang-select"
                  value={data.lang || ''}
                  onChange={(e) => changeLang(e.target.value)}
                >
                  {(data.langs || []).map((lang) => (
                    <option key={lang.code} value={lang.code}>
                      {lang.name}
                    </option>
                  ))}
                </select>
                <svg className="pr-lang-chevron" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="2">
                  <path d="M4 6l4 4 4-4" strokeLinecap="round" strokeLinejoin="round" />
                </svg>
              </label>
            )}

            <SmartLink to={authHref} className="pr-btn pr-btn-primary pr-header-cta-desktop">
              {authLabel}
            </SmartLink>

            <button
              type="button"
              className="pr-burger"
              aria-label="Toggle menu"
              aria-expanded={menuOpen}
              onClick={() => setMenuOpen((v) => !v)}
            >
              <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
                <path d="M4 7h16M4 12h16M4 17h16" strokeLinecap="round" />
              </svg>
            </button>
          </div>
        </div>
      </header>

      <div
        className={`pr-drawer-backdrop${menuOpen ? ' is-open' : ''}`}
        onClick={() => setMenuOpen(false)}
        aria-hidden={!menuOpen}
      />
      <aside className={`pr-drawer${menuOpen ? ' is-open' : ''}`} aria-label="Mobile menu" aria-hidden={!menuOpen}>
        <div className="pr-drawer-head">
          <a href={HOME()} className="pr-brand" onClick={() => setMenuOpen(false)}>
            {bs.logo ? (
              <img src={absoluteUrl(`assets/front/img/${bs.logo}`)} alt={bs.website_title || 'Logo'} />
            ) : (
              <span className="pr-brand-text">{bs.website_title || 'ProResume'}</span>
            )}
          </a>
          <button type="button" className="pr-drawer-close" aria-label="Close menu" onClick={() => setMenuOpen(false)}>
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
              <path d="M6 6l12 12M18 6L6 18" strokeLinecap="round" />
            </svg>
          </button>
        </div>

        <ul className="pr-drawer-nav">
          {menus.map((link, i) => {
            const href = hrefFor(link);
            const hasChildren = Array.isArray(link.children) && link.children.length > 0;
            return (
              <li key={i}>
                <SmartLink
                  to={href}
                  target={target(link)}
                  className={isActive(href) ? 'is-active' : ''}
                  onClick={() => setMenuOpen(false)}
                >
                  {link.text}
                </SmartLink>
                {hasChildren && (
                  <ul className="pr-drawer-sub">
                    {link.children.map((l2, j) => (
                      <li key={j}>
                        <SmartLink to={hrefFor(l2)} target={target(l2)} onClick={() => setMenuOpen(false)}>
                          {l2.text}
                        </SmartLink>
                      </li>
                    ))}
                  </ul>
                )}
              </li>
            );
          })}
        </ul>

        <div className="pr-drawer-foot">
          <SmartLink to={authHref} className="pr-btn pr-btn-primary" onClick={() => setMenuOpen(false)}>
            {authLabel}
          </SmartLink>
        </div>
      </aside>
    </>
  );
}
