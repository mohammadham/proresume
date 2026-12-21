import React, { useEffect, useRef } from 'react';

/** Google reCAPTCHA v2 checkbox. Renders only when the site has captcha on.
 *  The widget creates the hidden g-recaptcha-response field inside the form. */
export function Recaptcha({ siteKey }) {
  const ref = useRef(null);

  useEffect(() => {
    if (!siteKey) return undefined;
    let cancelled = false;
    const render = () => {
      if (cancelled || !ref.current || ref.current.dataset.rendered) return;
      if (!window.grecaptcha || typeof window.grecaptcha.render !== 'function') return;
      try {
        window.grecaptcha.render(ref.current, { sitekey: siteKey });
        ref.current.dataset.rendered = '1';
      } catch (e) {
        /* widget already rendered */
      }
    };
    if (window.grecaptcha && typeof window.grecaptcha.render === 'function') {
      render();
      return () => { cancelled = true; };
    }
    window.__recaptchaOnload = render;
    let script = document.querySelector('script[data-recaptcha]');
    if (!script) {
      script = document.createElement('script');
      script.src = 'https://www.google.com/recaptcha/api.js?onload=__recaptchaOnload&render=explicit';
      script.async = true;
      script.defer = true;
      script.dataset.recaptcha = '1';
      document.head.appendChild(script);
    }
    script.addEventListener('load', render);
    return () => {
      cancelled = true;
      script.removeEventListener('load', render);
    };
  }, [siteKey]);

  return <div ref={ref} />;
}
