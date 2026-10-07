import React from 'react';
import ReactDOM from 'react-dom/client';
import { BrowserRouter, Routes, Route, useLocation } from 'react-router-dom';
import { api } from './api';
import { setBootstrap } from './store';
import { BootstrapProvider } from './store-hooks';
import { Home } from './pages/Home';
import { Pricing } from './pages/Pricing';
import { Templates, CvTemplates, Vcards } from './pages/Galleries';
import { Blogs, BlogDetails } from './pages/Blog';
import { Contact, Faqs, DynamicPage, Users } from './pages/Misc';
import { Register, Login } from './pages/Register';
import { Checkout } from './pages/Checkout';
import { Success } from './pages/Success';

function AppRoutes() {
  const location = useLocation();
  return (
    <Routes location={location} key={location.pathname}>
      <Route path="/" element={<Home />} />
      <Route path="/website-templates" element={<Templates />} />
      <Route path="/cv-templates" element={<CvTemplates />} />
      <Route path="/vcards" element={<Vcards />} />
      <Route path="/users" element={<Users />} />
      <Route path="/contact" element={<Contact />} />
      <Route path="/faqs" element={<Faqs />} />
      <Route path="/blogs" element={<Blogs />} />
      <Route path="/blog/:slug/:id" element={<BlogDetails />} />
      <Route path="/pricing" element={<Pricing />} />
      <Route path="/p/:slug" element={<DynamicPage />} />
      <Route path="/registration/step-1/:status/:id" element={<Register />} />
      <Route path="/registration/final-step" element={<Checkout />} />
      <Route path="/success" element={<Success />} />
      <Route path="/login" element={<Login />} />
      <Route path="*" element={<Home />} />
    </Routes>
  );
}

const base = window.__SITEBASE__ || '';

fetch(api('/api/front/bootstrap'), { credentials: 'same-origin' })
  .then((r) => r.json())
  .then((d) => {
    setBootstrap(d, base);

    // session flashes mirror the blade layout's toastr output
    if (d.flash) {
      if (window.toastr) {
        if (d.flash.success) window.toastr.success(d.flash.success);
        if (d.flash.error) window.toastr.error(d.flash.error);
        if (d.flash.warning) window.toastr.warning(d.flash.warning);
      }
      // consume them like a redirect would
      const csrf = (document.querySelector('meta[name="csrf-token"]') || {}).content || '';
      fetch(api('/api/front/flash-clear'), {
        method: 'POST',
        credentials: 'same-origin',
        headers: { 'X-CSRF-TOKEN': csrf, 'X-Requested-With': 'XMLHttpRequest' },
      });
    }

    if (d.user) {
      document.body.dataset.auth = '1';
    }

    const root = ReactDOM.createRoot(document.getElementById('root'));
    root.render(
      <BootstrapProvider value={d}>
        <BrowserRouter>
          <AppRoutes />
        </BrowserRouter>
      </BootstrapProvider>
    );
  });
