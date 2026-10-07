import React, { createContext, useContext } from 'react';
import { getBootstrap, translate } from './store';

const BootstrapContext = createContext(null);

export function BootstrapProvider({ value, children }) {
  return <BootstrapContext.Provider value={value}>{children}</BootstrapContext.Provider>;
}

/** throws if used before the bootstrap fetch resolved */
export function useBootstrap() {
  const ctx = useContext(BootstrapContext);
  if (!ctx) {
    return { data: getBootstrap() || {}, t: (k) => translate(k) };
  }
  return { data: ctx, t: (k) => translate(k) };
}
