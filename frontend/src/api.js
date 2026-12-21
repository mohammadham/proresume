const BASE = window.__SITEBASE__ || '';


/** Relative "api/front/..." -> request against the Laravel app. */
export function api(path) {
  const p = String(path || '');
  return p.startsWith('/') ? `${BASE}${p}` : `${BASE}/${p}`;
}

/** Route templates like "/registration/step-1/STATUS/ID" (placeholders) -> real paths. */
export function routeUrl(template, params = {}) {
  const p = String(template ?? '');
  const base = p.startsWith('/') ? BASE : BASE + '/';
  if (!p) return base;
  const filled = Object.entries(params).reduce(
    (acc, [k, v]) => acc.split(k).join(encodeURIComponent(String(v))),
    p,
  );
  return p.startsWith('/') ? `${BASE}${filled}` : `${base}${filled}`;
}

/** Absolute URL for assets (images, fonts...) that do not live under the SPA router. */
export function absoluteUrl(path) {
  const p = String(path ?? '');
  if (!p) return p;
  if (/^(https?:|mailto:|tel:|javascript:|#|\/\/)/i.test(p)) return p;
  return p.startsWith('/') ? `${BASE}${p}` : `${BASE}/${p}`;
}

/** Is this a link the SPA router should handle, or let the browser navigate out? */
export function isInternalLink(url) {
  const u = String(url ?? '');
  if (!u || !u.startsWith('/')) return false;
  const prefix = `${BASE}/`;
  const rest = u.startsWith(prefix) ? u.slice(prefix.length) : u.replace(/^\//, '');
  return /^((website-templates|cv-templates|vcards|users|contact|faqs|blogs|pricing|success|login)(\/|$)|blog\/|p\/|registration\/|membership\/)/.test(rest);
}

/** CSRF token for cross-connect POSTs (contact, subscribe, register, coupon).
 *  The SPA shell injects <meta name="csrf-token">; a cookie/localStorage
 *  fallback exists for the rare SPA navigation that straddles a fresh session. */
export const csrfHeader = () => {
  const meta = document.querySelector('meta[name="csrf-token"]');
  if (meta && meta.getAttribute('content')) {
    return { 'X-CSRF-TOKEN': meta.getAttribute('content'), 'X-Requested-With': 'XMLHttpRequest' };
  }
  const ck = getCookie('XSRF-TOKEN');
  const ls = (typeof window !== 'undefined' && window.localStorage) ? window.localStorage.getItem('_token') : null;
  const tok = ck || ls || '';
  return { 'X-CSRF-TOKEN': tok, 'X-Requested-With': 'XMLHttpRequest' };
};

export function getCookie(name) {
  const m = document.cookie.match(new RegExp('(?:^|; )' + name + '=([^;]*)'));
  return m ? decodeURIComponent(String(m[1]).replace(/\+/g, ' ')) : null;
}

