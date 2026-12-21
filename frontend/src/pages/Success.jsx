import React from 'react';
import { routeUrl } from '../api';
import { useBootstrap } from '../store-hooks';

export function Success() {
  const { data, t } = useBootstrap();
  const user = data.user;

  return (
    <div className="pr-success-wrap">
      <div className="pr-success-card">
        <div className="pr-success-icon">
          <svg width="30" height="30" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5">
            <path d="M5 13l4 4L19 7" strokeLinecap="round" strokeLinejoin="round" />
          </svg>
        </div>
        <h1 style={{ margin: '0 0 12px', fontSize: '1.6rem', fontWeight: 800, color: '#0f172a' }}>
          {t('payment_success')}
        </h1>
        <p style={{ margin: '0 0 28px', color: '#475569', lineHeight: 1.7 }}>
          {user ? t('extend_success_msg') : t('payment_success_msg')}
        </p>
        <a href={routeUrl('/')} className="pr-btn pr-btn-primary pr-btn-lg">
          {t('Go to Home')}
        </a>
      </div>
    </div>
  );
}
