import React, { createContext, useContext } from 'react';
import { getBootstrap, getSeo, setSeo, translate } from './store';

const BootstrapContext = createContext(null);

export function BootstrapProvider({ value, children }) {
  return <BootstrapContext.Provider value={value}>{children}</BootstrapContext.Provider>;
}

/** Falls back to module-level bootstrap snapshot before provider hydration. */
export function useBootstrap() {
  const ctx = useContext(BootstrapContext);
  if (!ctx) {
    return { data: getBootstrap() || {}, t: (k) => translate(k), setSeo, getSeo };
  }
  return { data: ctx, t: (k) => translate(k), setSeo, getSeo };
}
