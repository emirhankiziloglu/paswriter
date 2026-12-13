import { useEffect, useState } from 'react';
import { Box, CircularProgress } from '@mui/material';
import { api, on, type Status } from './api';
import { setOemLabels, OEM_VKS } from './lib/keys';
import { NotifierProvider } from './ui/Notifier';
import Auth from './screens/Auth';
import Shell from './screens/Shell';

export default function App() {
  const [status, setStatus] = useState<Status | null>(null);

  useEffect(() => {
    let alive = true;
    // The webview can load before the Rust core finished starting: retry until it answers.
    const load = async (attempt = 0) => {
      try {
        const s = await api.status();
        if (alive) setStatus(s);
        api.keyLabels(OEM_VKS).then(setOemLabels).catch(() => {});
      } catch {
        if (alive && attempt < 100) setTimeout(() => load(attempt + 1), 100);
      }
    };
    load();
    const off = on<Status>('status', setStatus);
    return () => {
      alive = false;
      off();
    };
  }, []);

  if (!status) {
    return (
      <Box sx={{ height: '100vh', display: 'grid', placeItems: 'center' }}>
        <CircularProgress size={28} />
      </Box>
    );
  }

  return (
    <NotifierProvider>
      {status.unlocked ? <Shell status={status} /> : <Auth status={status} />}
    </NotifierProvider>
  );
}
