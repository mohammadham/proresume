let current = null;
let currentTranslations = {};
let currentBase = '';
let currentSeo = null;

export function setBootstrap(data, base) {
  current = data;
  currentTranslations = (data && data.translations) || {};
  currentBase = base;
}

export function getBootstrap() {
  return current;
}

export function setSeo(seo) {
  currentSeo = seo || null;
}

export function getSeo() {
  return currentSeo;
}

export function bt(key) {
  return currentTranslations[key] || key;
}

export function baseUrl() {
  return currentBase;
}

export function translate(key) {
  return currentTranslations[key] || key;
}
