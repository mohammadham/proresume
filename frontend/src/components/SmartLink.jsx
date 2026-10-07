import React from 'react';
import { Link, useNavigate } from 'react-router-dom';
import { isInternalLink } from '../api';

/** Renders app routes via React Router, everything else as a normal anchor. */
export function SmartLink({ to, ...props }) {
  const navigate = useNavigate();
  if (!isInternalLink(to)) {
    return <a href={to} {...props} />;
  }
  const prefix = (window.__SITEBASE__ || '') + '/';
  const rest = to.startsWith(prefix) ? to.slice(prefix.length) : to.replace(/^\//, '');
  return <Link to={`/${rest}`} {...props} onClick={() => navigate(0)} />;
}

/** View Profile / template links must open in a new tab like the Blade era. */
export function ExternalLink({ to, ...props }) {
  return <a href={to} target="_blank" rel="noopener noreferrer" {...props} />;
}
