import React from 'react';
import { Link, useNavigate } from 'react-router-dom';
import { routeUrl, isInternalLink, absoluteUrl } from '../api';
import { useBootstrap } from '../store-hooks';

const HOME = () => routeUrl('/');

/** Renders app routes via React Router, everything else as a normal anchor. */
export function SmartLink({ to, ...props }) {
  const navigate = useNavigate();
  if (!isInternalLink(to)) {
    return <a href={to} {...props} />;
  }
  const prefix = (window.__SITEBASE__ || '') + '/';
  const rest = to.startsWith(prefix) ? to.slice(prefix.length) : to.replace(/^\//, '');
  return <Link to={`/${rest}`} {...props} onClick={() => navigate(0)} />;
}

/** View Profile / template links must open in a new tab like the Blade era. */
export function ExternalLink({ to, ...props }) {
  return <a href={to} target="_blank" rel="noopener noreferrer" {...props} />;
}

export function Header() {
  const { data, t } = useBootstrap();
  const bs = data.bs || {};
  const rtl = data.rtl === 1;
  const menus = data.menus || [];
  const user = data.user;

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
    if (/^\d+$/.test(String(link.type))) return routeUrl('/p/SLUG').replace('/SLUG', '');
    return '#';
  }

  const target = (l) => l.target || '_self';

  return (
    <header className="header-area header-area-v1">
      <div className="header-navigation">
        <div className="nav-container d-flex align-items-center justify-content-between">
          <div className="brand_logo">
            <a href={HOME()}>
              <img src={absoluteUrl(`assets/front/img/${bs.logo}`)} className="img-fluid" alt="" />
            </a>
          </div>

          <div className="nav-menu">
            <div className="navbar-close">
              <div className="cross-wrap"><span className="top" /><span className="bottom" /></div>
            </div>
            <div className="mobile-logo">
              <a href={HOME()}>
                <img src={absoluteUrl(`assets/front/img/${bs.logo}`)} className="img-fluid" alt="" />
              </a>
            </div>
            <nav className="main-menu">
              <ul>
                {menus.map((link, i) => (
                  <React.Fragment key={i}>
                    {!link.children ? (
                      <li className="menu-item">
                        <SmartLink to={hrefFor(link)} target={target(link)}>{link.text}</SmartLink>
                      </li>
                    ) : (
                      <li className="menu-item menu-item-has-children">
                        <SmartLink to={hrefFor(link)} target={target(link)}>{link.text}</SmartLink>
                        <ul className="sub-menu">
                          {(link.children || []).map((l2, j) => (
                            <li key={j}>
                              <SmartLink to={hrefFor(l2)} target={target(l2)}>{l2.text}</SmartLink>
                            </li>
                          ))}
                        </ul>
                      </li>
                    )}
                  </React.Fragment>
                ))}
                {!user && (
                  <li className="menu-item d-xl-none d-block">
                    <SmartLink to={routeUrl('/login')}>{t('Login')}</SmartLink>
                  </li>
                )}
                {user && (
                  <li className="menu-item d-xl-none d-block">
                    <SmartLink to={data.urls.dashboard}>{t('Dashboard')}</SmartLink>
                  </li>
                )}
              </ul>
            </nav>
          </div>

          <div className="nav-push-item-container">
            <div className="nav-push-item d-none d-xl-block">
              {!user ? (
                <div className="navbar-btn">
                  <SmartLink to={routeUrl('/login')} className="main-btn">
                    <i className="fal fa-sign-in-alt" />{t('Login')}
                  </SmartLink>
                </div>
              ) : (
                <div className="navbar-btn">
                  <SmartLink to={data.urls.dashboard} className="main-btn">
                    <i className="far fa-user" />{t('Dashboard')}
                  </SmartLink>
                </div>
              )}
            </div>

            <div className="nav-push-item language">
              <div className="navbar-btn">
                <select
                  value={data.lang || ''}
                  onChange={(e) => {
                    if (e.target.value) {
                      window.location.href = routeUrl('/changelanguage/LANG').replace('LANG', e.target.value);
                    }
                  }}
                >
                  {(data.langs || []).map((lang) => (
                    <option key={lang.code} value={lang.code}>
                      {lang.name}
                    </option>
                  ))}
                </select>
              </div>
            </div>

            <div className="navbar-toggler">
              <span /><span /><span />
            </div>
          </div>
        </div>
      </div>
    </header>
  );
}
