import React from 'react';
import { useLocation } from 'react-router-dom';
import { routeUrl } from '../api';
import { useBootstrap } from '../store-hooks';

export function Success() {
  const { data, t } = useBootstrap();
  const { pathname } = useLocation();
  const user = data.user;
  const isTrial = pathname.includes('/trial/');
  const isOffline = pathname.includes('/offline/');

  const heading = isTrial
    ? t('trial_success') || t('payment_success')
    : isOffline
      ? t('offline_success') || t('payment_success')
      : t('payment_success');
  const message = isTrial
    ? t('trial_success_msg') || t('payment_success_msg')
    : isOffline
      ? t('offline_success_msg') || t('payment_success_msg')
      : user
        ? t('extend_success_msg')
        : t('payment_success_msg');

  return (
    <div className="pr-success-wrap">
      <div className="pr-success-card">
        <div className="pr-success-icon">
          <svg width="30" height="30" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5">
            <path d="M5 13l4 4L19 7" strokeLinecap="round" strokeLinejoin="round" />
          </svg>
        </div>
        <h1 style={{ margin: '0 0 12px', fontSize: '1.6rem', fontWeight: 800, color: '#0f172a' }}>
          {heading}
        </h1>
        <p style={{ margin: '0 0 28px', color: '#475569', lineHeight: 1.7 }}>
          {message}
        </p>
        <div style={{ display: 'flex', gap: 10, justifyContent: 'center', flexWrap: 'wrap' }}>
          {user && (
            <a href={(data.urls && data.urls.dashboard) || routeUrl('/user/dashboard')} className="pr-btn pr-btn-primary pr-btn-lg">
              {t('Dashboard')}
            </a>
          )}
          <a href={routeUrl('/')} className={`pr-btn ${user ? 'pr-btn-secondary' : 'pr-btn-primary'} pr-btn-lg`}>
            {t('Go to Home')}
          </a>
        </div>
      </div>
    </div>
  );
}
