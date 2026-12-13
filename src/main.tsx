import React from 'react';
import ReactDOM from 'react-dom/client';
import { CssBaseline, ThemeProvider } from '@mui/material';
import { theme } from './theme';
import App from './App';
import Palette from './windows/Palette';
import OsdView from './windows/Osd';

// Block the webview's own shortcuts that make no sense in a desktop app.
window.addEventListener('contextmenu', (e) => {
  const t = e.target as HTMLElement;
  if (!t.closest('input, textarea')) e.preventDefault();
});
window.addEventListener('keydown', (e) => {
  if ((e.ctrlKey && ['p', 'f', 'g', 'j', 'u'].includes(e.key.toLowerCase())) || e.key === 'F5' || e.key === 'F7') e.preventDefault();
});

const view = window.location.hash.replace('#', '');

// Dev-only: `?mock` renders the UI against a fake backend in a normal browser.
if (import.meta.env.DEV && new URLSearchParams(window.location.search).has('mock')) {
  await import('./dev/mock');
}

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    <ThemeProvider theme={theme} defaultMode="system" disableTransitionOnChange>
      <CssBaseline />
      {view === 'palette' ? <Palette /> : view === 'osd' ? <OsdView /> : <App />}
    </ThemeProvider>
  </React.StrictMode>,
);
