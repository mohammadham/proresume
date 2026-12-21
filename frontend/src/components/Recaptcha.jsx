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
      if (!window.grecaptcha || !window.grecaptcha.render) return;
      try {
        window.grecaptcha.render(ref.current, { sitekey: siteKey });
        ref.current.dataset.rendered = '1';
      } catch (e) {
        /* widget already rendered */
      }
    };
    if (window.grecaptcha && window.grecaptcha.render) {
      render();
    } else {
      window.__recaptchaOnload = render;
      let s = document.querySelector('script[data-recaptcha]');
      if (!s) {
        s = document.createElement('script');
        s.src = 'https://www.google.com/recaptcha/api.js?onload=__recaptchaOnload&render=explicit';
        s.async = true;
        s.defer = true;
        s.dataset.recaptcha = '1';
        document.head.appendChild(s);
      }
      s.addEventListener('load', render);
    }
    return () => { cancelled = true; };
  }, [siteKey]);

  return <div ref={ref} />;
}
