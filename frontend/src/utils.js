export function t(translations, key) {
  return (translations && translations[key]) || key;
}

/** `#RRGGBB` -> `{ r, g, b }` (fails safe to the theme default). */
export function hexToRgb(hex) {
  const m = /^#?([0-9a-f]{6})$/i.exec(String(hex || ''));
  if (!m) return { r: 236, g: 41, b: 144 };
  const n = parseInt(m[1], 16);
  return { r: (n >> 16) & 255, g: (n >> 8) & 255, b: n & 255 };
}

/** Mirror of the site's style-base-color.php rgba(var(--base-color-rgb), opacity) usages. */
export function rgba(baseColor, opacity) {
  const { r, g, b } = hexToRgb(baseColor);
  return `rgba(${r}, ${g}, ${b}, ${opacity})`;
}

export function scrollTopSmooth() {
  if (window.jQuery) {
    window.jQuery('html, body').animate({ scrollTop: 0 }, 800);
  } else {
    window.scrollTo({ top: 0, behavior: 'smooth' });
  }
}

/** Toastr shim so components stay identical to the jQuery era. */
export const toast = {
  success: (msg) => window.toastr && window.toastr.success(msg),
  error: (msg) => window.toastr && window.toastr.error(msg),
  warning: (msg) => window.toastr && window.toastr.warning(msg),
};

/**
 * Normalizes an absolute or app-relative URL against the Laravel base
 * (APP_URL may include a subdirectory like /proresume/). External links
 * (http/https/mailto/tel/#/protocol-relative) are returned untouched.
 */
export function resolveUrl(path, base) {
  const p = String(path ?? '');
  if (!p) return p;
  if (/^(https?:|mailto:|tel:|javascript:|#|\/\/|data:)/i.test(p)) return p;
  const b = String(base || '').replace(/\/$/, '');
  return p.startsWith('/') ? `${b}${p}` : `${b}/${p}`;
}
