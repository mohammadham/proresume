import React, { useEffect, useState } from 'react';
import { api, routeUrl, absoluteUrl } from '../api';
import { useBootstrap } from '../store-hooks';
import { Layout } from '../components/Layout';
import { PricingTabs } from './Home';

export function Pricing() {
  const { data, t } = useBootstrap();
  const [page, setPage] = useState(null);

  useEffect(() => {
    fetch(api('/api/front/pricing'), { credentials: 'same-origin' })
      .then((r) => r.json())
      .then((d) => setPage(d));
  }, []);

  if (!page) return <Layout title="Pricing" breadcrumbTitle="Pricing"><div style={{ minHeight: '60vh' }} /></Layout>;

  return (
    <Layout title="Pricing" breadcrumbTitle="Pricing">
      <section className="saas-pricing pricing-page pt-110 pb-120">
        <div className="container">
          <PricingTabs terms={page.terms} packages={page.packages} t={t} be={page.bex || {}} />
        </div>
      </section>
    </Layout>
  );
}
