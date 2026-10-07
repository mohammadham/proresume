import React, { useEffect } from 'react';
import { api, routeUrl, absoluteUrl } from '../api';
import { useBootstrap } from '../store-hooks';

export function Success() {
  const { data, t } = useBootstrap();
  const bs = data.bs || {};
  const user = data.user;

  useEffect(() => {
    const links = [
      'assets/front/css/plugin.min.css',
      'assets/front/css/success.css',
    ];
    links.forEach((href) => {
      const l = document.createElement('link');
      l.rel = 'stylesheet';
      l.href = absoluteUrl(href);
      document.head.appendChild(l);
    });
  }, []);

  return (
    <div className="container">
      <div className="row">
        <div className="col-md-6 mx-auto" id="mt">
          <div className="payment">
            <div className="payment_header">
              <div className="check">
                <i className="fa fa-check" aria-hidden="true" />
              </div>
            </div>
            <div className="content">
              {user ? (
                <React.Fragment>
                  <h1>{t('payment_success')}</h1>
                  <p className="paragraph-text">{t('extend_success_msg')}</p>
                  <a href={routeUrl('/login')}>{t('Go to Dashboard')}</a>
                </React.Fragment>
              ) : (
                <React.Fragment>
                  <h1>{t('payment_success')}</h1>
                  <p className="paragraph-text">{t('payment_success_msg')}</p>
                  <a href={routeUrl('/')}>{t('Go to Home')}</a>
                </React.Fragment>
              )}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
