import React, { useEffect, useState } from 'react';
import { api } from '../api';
import { useBootstrap } from '../store-hooks';
import { Layout } from '../components/Layout';
import { PricingTabs } from './Home';

export function Pricing() {
  const { t } = useBootstrap();
  const [page, setPage] = useState(null);

  useEffect(() => {
    fetch(api('/api/front/pricing'), { credentials: 'same-origin' })
      .then((r) => r.json())
      .then((d) => setPage(d));
  }, []);

  if (!page) {
    return (
      <Layout title="Pricing" breadcrumbTitle="Pricing">
        <section className="pr-section"><div className="pr-container" style={{ minHeight: '50vh' }} /></section>
      </Layout>
    );
  }

  return (
    <Layout title="Pricing" breadcrumbTitle="Pricing">
      <section className="pr-section">
        <div className="pr-container">
          <PricingTabs terms={page.terms} packages={page.packages} t={t} be={page.bex || {}} />
        </div>
      </section>
    </Layout>
  );
}
