import DOMPurify from 'dompurify';
import { safeHref } from './api';

export function t(translations, key) {
  return (translations && translations[key]) || key;
}

/** Sanitize untrusted HTML strings before rendering with dangerouslySetInnerHTML. */
export function sanitizeHtml(html) {
  return DOMPurify.sanitize(String(html || ''));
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
  window.scrollTo({ top: 0, behavior: 'smooth' });
}

/** Toastr shim backed by Toast.jsx. */
export const toast = {
  success: (msg) => window.toastr && window.toastr.success(msg),
  error: (msg) => window.toastr && window.toastr.error(msg),
  info: (msg) => window.toastr && window.toastr.info(msg),
  warning: (msg) => window.toastr && window.toastr.warning(msg),
};

/**
 * Normalizes an absolute or app-relative URL against the app base.
 * Blocks javascript:, data:, vbscript:, and protocol-relative // links.
 */
export function resolveUrl(path, base) {
  const p = String(path ?? '').trim();
  if (!p) return '';
  if (/[\u0000-\u001F\u007F]/.test(p) || /^(javascript:|data:|vbscript:|\/\/)/i.test(p)) {
    return '#';
  }
  if (/^(https?:|mailto:|tel:|#)/i.test(p)) {
    return safeHref(p);
  }
  const b = String(base || '').replace(/\/$/, '');
  const resolved = p.startsWith('/') ? `${b}${p}` : `${b}/${p}`;
  return safeHref(resolved);
}
