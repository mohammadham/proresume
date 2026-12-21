import React from 'react';
import ReactDOM from 'react-dom/client';
import { BrowserRouter, Routes, Route, useLocation } from 'react-router-dom';
import './modern.css';
import { api, csrfHeader } from './api';
import { setBootstrap } from './store';
import { BootstrapProvider } from './store-hooks';
import { Home } from './pages/Home';
import { Pricing } from './pages/Pricing';
import { Templates, CvTemplates, Vcards } from './pages/Galleries';
import { Blogs, BlogDetails } from './pages/Blog';
import { Contact, Faqs, DynamicPage, Users } from './pages/Misc';
import { Register, Login, ForgotPassword, ResetPassword } from './pages/Register';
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
      <Route path="/membership/trial/success" element={<Success />} />
      <Route path="/membership/offline/success" element={<Success />} />
      <Route path="/login" element={<Login />} />
      <Route path="/forgot" element={<ForgotPassword />} />
      <Route path="/password/reset" element={<ForgotPassword />} />
      <Route path="/password/reset/:token/email/:email" element={<ResetPassword />} />
      <Route path="*" element={<Home />} />
    </Routes>
  );
}

const siteBase = window.__SITEBASE__ || '';
// react-router's basename must be a path prefix (e.g. "/proresume"), not a full
// URL with an origin — otherwise location pathname stripping fails and every
// <Routes> match returns null, blanking the entire app.
function pathPrefix(base) {
  if (!base) return '/';
  try {
    return new URL(base, window.location.origin).pathname.replace(/\/+$/, '') || '/';
  } catch {
    return '/';
  }
}

fetch(api('/api/front/bootstrap'), { credentials: 'same-origin' })
  .then((r) => r.json())
  .then((d) => {
    setBootstrap(d, siteBase);
    if (d) {
      document.documentElement.lang = d.lang || 'en';
      document.documentElement.dir = d.rtl === 1 ? 'rtl' : 'ltr';
    }
    ReactDOM.createRoot(document.getElementById('root')).render(
      <BootstrapProvider value={d}>
        <BrowserRouter basename={pathPrefix(siteBase)}>
          <AppRoutes />
        </BrowserRouter>
      </BootstrapProvider>
    );
    if (d && d.user) { document.body.dataset.auth = '1'; document.body.classList.add('auth-user'); }
    document.getElementById('root').dataset.appReady = '';

    const FL = d.flash;
    if (FL && (FL.success || FL.error || FL.warning || FL.login_err)) {
      const show = () => {
        if (!window.toastr) return;
        if (FL.success) window.toastr.success(FL.success);
        if (FL.error) window.toastr.error(FL.error);
        if (FL.warning) window.toastr.warning(FL.warning);
      };
      show();
      fetch(api('/api/front/flash-clear'), { method: 'POST', credentials: 'same-origin', headers: csrfHeader() });
    }
  })
  .catch(() => { ReactDOM.createRoot(document.getElementById('root')).render(<h3 style={{textAlign:'center',paddingTop:'30vh'}}>خطا در بارگیری داده‌ها</h3>); });
