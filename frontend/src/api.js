const BASE = window.__SITEBASE__ || '';

/** Relative "api/front/..." -> request against the app. */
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

/** Strict URL sanitizer for untrusted hrefs: allows only https:, http:, mailto:, tel:, /, #. */
export function safeHref(url) {
  const raw = String(url ?? '').trim();
  if (!raw || /[\u0000-\u001F\u007F]/.test(raw)) return '#';
  if (raw.startsWith('#')) return raw;
  if (raw.startsWith('/')) {
    if (raw.startsWith('//') || raw.startsWith('/\\')) return '#';
    return raw;
  }
  if (/^https?:\/\//i.test(raw)) {
    try {
      const parsed = new URL(raw);
      if (parsed.protocol === 'http:' || parsed.protocol === 'https:') {
        return raw;
      }
    } catch {
      return '#';
    }
    return '#';
  }
  if (/^mailto:[^\s]+$/i.test(raw) || /^tel:[^\s]+$/i.test(raw)) {
    return raw;
  }
  return '#';
}

/** Absolute URL for assets (images, fonts...) that do not live under the SPA router. */
export function absoluteUrl(path) {
  const p = String(path ?? '').trim();
  if (!p) return p;
  if (/[\u0000-\u001F\u007F]/.test(p) || /^(javascript:|data:|vbscript:)/i.test(p)) return '#';
  if (/^(https?:|mailto:|tel:|#|\/\/)/i.test(p)) return p;
  return p.startsWith('/') ? `${BASE}${p}` : `${BASE}/${p}`;
}

/** Is this a link the SPA router should handle, or let the browser navigate out? */
export function isInternalLink(url) {
  const u = String(url ?? '');
  if (!u || !u.startsWith('/') || u.startsWith('//')) return false;
  const prefix = `${BASE}/`;
  const rest = u.startsWith(prefix) ? u.slice(prefix.length) : u.replace(/^\//, '');
  return /^((website-templates|cv-templates|vcards|users|contact|faqs|blogs|pricing|success|login|forgot)(\/|$)|password\/reset(\/|$)|blog\/|p\/|registration\/|membership\/)/.test(rest);
}

/** CSRF token for cross-connect POSTs (contact, subscribe, register, coupon). */
export const csrfHeader = () => {
  const meta = document.querySelector('meta[name="csrf-token"]');
  if (meta && meta.getAttribute('content')) {
    return { 'X-CSRF-TOKEN': meta.getAttribute('content'), 'X-Requested-With': 'XMLHttpRequest' };
  }
  const tok = getCookie('XSRF-TOKEN') || '';
  return { 'X-CSRF-TOKEN': tok, 'X-Requested-With': 'XMLHttpRequest' };
};

export function getCookie(name) {
  const m = document.cookie.match(new RegExp('(?:^|; )' + name + '=([^;]*)'));
  return m ? decodeURIComponent(String(m[1]).replace(/\+/g, ' ')) : null;
}
