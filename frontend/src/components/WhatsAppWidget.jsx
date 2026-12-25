import React, { useEffect, useState } from 'react';
import { safeHref } from '../api';
import { useBootstrap } from '../store-hooks';

export function WhatsAppWidget() {
  const { data, t } = useBootstrap();
  const wa = (data.bs && data.bs.whatsapp) || {};
  const [open, setOpen] = useState(Boolean(wa.popup === 1));

  useEffect(() => {
    setOpen(Boolean(wa.popup === 1));
  }, [wa.popup]);

  useEffect(() => {
    if (!open) return undefined;
    const onKey = (e) => {
      if (e.key === 'Escape') setOpen(false);
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [open]);

  if (!wa.enabled || !wa.number) return null;

  const digits = String(wa.number).replace(/[^\d]/g, '');
  if (!digits) return null;
  const chatHref = safeHref(`https://wa.me/${digits}`);
  const title = wa.header_title || 'WhatsApp';

  return (
    <div className="pr-wa-wrap">
      {open && (
        <div
          className="pr-wa-popup"
          role="dialog"
          aria-label={title}
        >
          <div className="pr-wa-popup-head">
            <div className="pr-wa-popup-title">
              <WhatsAppIcon size={20} />
              <span>{title}</span>
            </div>
            <button
              type="button"
              className="pr-wa-close"
              aria-label={t('Close')}
              onClick={() => setOpen(false)}
            >
              <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" aria-hidden="true">
                <path d="M6 6l12 12M18 6L6 18" strokeLinecap="round" />
              </svg>
            </button>
          </div>
          <div className="pr-wa-popup-body">
            {wa.popup_message && <p className="pr-wa-msg">{wa.popup_message}</p>}
            <a
              href={chatHref}
              target="_blank"
              rel="noopener noreferrer"
              className="pr-btn pr-btn-primary pr-wa-start"
            >
              <WhatsAppIcon size={16} />
              <span>{t('Start Chat')}</span>
            </a>
          </div>
        </div>
      )}

      <button
        type="button"
        className="pr-wa-btn"
        aria-label={title}
        aria-expanded={open}
        onClick={() => setOpen((v) => !v)}
      >
        <WhatsAppIcon size={26} />
      </button>
    </div>
  );
}

function WhatsAppIcon({ size = 24 }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
      <path d="M12.04 2C6.51 2 2.02 6.49 2.02 12.02c0 1.77.46 3.5 1.34 5.02L2 22l5.09-1.33a9.97 9.97 0 0 0 4.95 1.3h.01c5.52 0 10.01-4.49 10.01-10.01A9.97 9.97 0 0 0 12.04 2zm5.82 14.17c-.24.68-1.41 1.3-1.95 1.38-.5.08-1.14.11-1.84-.11-.43-.14-.98-.32-1.69-.63-2.98-1.29-4.92-4.3-5.07-4.5-.15-.2-1.21-1.61-1.21-3.07 0-1.46.76-2.18 1.03-2.48.27-.3.59-.38.79-.38h.57c.18 0 .43-.07.67.51.24.59.83 2.05.9 2.2.07.15.12.33.02.53-.1.2-.15.33-.3.5-.15.17-.31.38-.45.51-.15.15-.3.31-.13.61.17.3.77 1.27 1.65 2.05 1.13 1.01 2.08 1.32 2.38 1.47.3.15.48.12.66-.07.18-.2.76-.89.96-1.19.2-.3.4-.25.67-.15.27.1 1.74.82 2.04.97.3.15.5.22.57.34.08.13.08.73-.16 1.41z" />
    </svg>
  );
}
