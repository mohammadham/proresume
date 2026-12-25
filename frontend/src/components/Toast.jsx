import React, { useCallback, useEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { useBootstrap } from '../store-hooks';

let nextToastId = 1;
let listener = null;
const pendingQueue = [];

function enqueueToast(type, message, title) {
  const text = String(message ?? '').trim();
  if (!text) return;
  const item = { id: nextToastId++, type, message: text, title: title ? String(title) : '' };
  if (listener) {
    listener(item);
  } else {
    pendingQueue.push(item);
  }
}

export function attachToastrShim() {
  if (typeof window === 'undefined') return;
  window.toastr = {
    success: (msg, title) => enqueueToast('success', msg, title),
    error: (msg, title) => enqueueToast('error', msg, title),
    info: (msg, title) => enqueueToast('info', msg, title),
    warning: (msg, title) => enqueueToast('warning', msg, title),
  };
}

// Install immediately so bootstrap flash notifications never miss the shim.
attachToastrShim();

function ToastIcon({ type }) {
  if (type === 'success') {
    return (
      <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.4" aria-hidden="true">
        <circle cx="12" cy="12" r="9" />
        <path d="M8.5 12.5l2.5 2.5 4.5-5" strokeLinecap="round" strokeLinejoin="round" />
      </svg>
    );
  }
  if (type === 'error') {
    return (
      <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.4" aria-hidden="true">
        <circle cx="12" cy="12" r="9" />
        <path d="M15 9l-6 6M9 9l6 6" strokeLinecap="round" />
      </svg>
    );
  }
  if (type === 'warning') {
    return (
      <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" aria-hidden="true">
        <path d="M12 3L2.5 20h19L12 3z" strokeLinejoin="round" />
        <path d="M12 9v5M12 17.2h.01" strokeLinecap="round" />
      </svg>
    );
  }
  return (
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" aria-hidden="true">
      <circle cx="12" cy="12" r="9" />
      <path d="M12 11v5M12 8h.01" strokeLinecap="round" />
    </svg>
  );
}

function ToastItem({ item, onDismiss, closeLabel }) {
  const timerRef = useRef(null);
  const pausedRef = useRef(false);

  const startTimer = useCallback(() => {
    clearTimeout(timerRef.current);
    timerRef.current = setTimeout(() => {
      if (!pausedRef.current) onDismiss(item.id);
    }, 4500);
  }, [item.id, onDismiss]);

  useEffect(() => {
    startTimer();
    return () => clearTimeout(timerRef.current);
  }, [startTimer]);

  return (
    <div
      className={`pr-toast pr-toast-${item.type}`}
      role={item.type === 'error' ? 'alert' : 'status'}
      onMouseEnter={() => { pausedRef.current = true; clearTimeout(timerRef.current); }}
      onMouseLeave={() => { pausedRef.current = false; startTimer(); }}
      onFocus={() => { pausedRef.current = true; clearTimeout(timerRef.current); }}
      onBlur={() => { pausedRef.current = false; startTimer(); }}
    >
      <span className="pr-toast-icon">
        <ToastIcon type={item.type} />
      </span>
      <div className="pr-toast-body">
        {item.title && <strong className="pr-toast-title">{item.title}</strong>}
        <span className="pr-toast-msg">{item.message}</span>
      </div>
      <button
        type="button"
        className="pr-toast-close"
        aria-label={closeLabel}
        onClick={() => onDismiss(item.id)}
      >
        <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" aria-hidden="true">
          <path d="M6 6l12 12M18 6L6 18" strokeLinecap="round" />
        </svg>
      </button>
    </div>
  );
}

export function ToastContainer() {
  const { t } = useBootstrap();
  const [items, setItems] = useState([]);

  const dismiss = useCallback((id) => {
    setItems((prev) => prev.filter((item) => item.id !== id));
  }, []);

  useEffect(() => {
    attachToastrShim();
    listener = (item) => {
      setItems((prev) => [...prev.slice(-4), item]);
    };
    if (pendingQueue.length > 0) {
      const queued = pendingQueue.splice(0, pendingQueue.length);
      setItems((prev) => [...prev, ...queued].slice(-5));
    }
    return () => {
      listener = null;
    };
  }, []);

  if (typeof document === 'undefined') return null;

  return createPortal(
    <div
      className="pr-toast-region"
      role="region"
      aria-label={t('Notifications')}
      aria-live="polite"
      aria-relevant="additions text"
    >
      {items.map((item) => (
        <ToastItem
          key={item.id}
          item={item}
          onDismiss={dismiss}
          closeLabel={t('Close')}
        />
      ))}
    </div>,
    document.body,
  );
}

export function ToastProvider({ children }) {
  return (
    <>
      {children}
      <ToastContainer />
    </>
  );
}
