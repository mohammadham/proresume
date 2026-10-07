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
    (acc, [k, v]) => acc.split(k).join(encodeURIComponent(v)),
    p
  );
  return p.startsWith('/') ? `${BASE}${filled}` : `${base}${filled}`;
}

export function absoluteUrl(path) {
  const p = String(path ?? '');
  if (!p) return p;
  if (/^(https?:|mailto:|tel:|javascript:|#|\/\/|data:)/i.test(p)) return p;
  return p.startsWith('/') ? `${BASE}${p}` : `${BASE}/${p}`;
}

/** Same-site app links open via React Router; everything else (user sites,
 *  vcards/cvs, custom menus) navigates normally, exactly like the Blade era. */
export function isInternalLink(url) {
  const u = String(url ?? '');
  if (!u || !u.startsWith('/')) return false;
  const prefix = BASE + '/';
  const rest = u.startsWith(prefix) ? u.slice(prefix.length) : u.replace(/^\//, '');
  return /^((website-templates|cv-templates|vcards|users|contact|faqs|blogs|pricing|success|login)(\/|$)|blog\/|p\/|registration\/)/.test(rest);
}

export function getCookie(name) {
  const m = document.cookie.match(new RegExp('(?:^|; )' + name + '=([^;]*)'));
  return m ? decodeURIComponent(m[1]) : null;
}
