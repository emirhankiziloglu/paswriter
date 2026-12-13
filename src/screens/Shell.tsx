import { useCallback, useEffect, useState } from 'react';
import {
  Box,
  Button,
  Chip,
  IconButton,
  List,
  ListItemButton,
  ListItemText,
  Tooltip,
  Typography,
  useColorScheme,
} from '@mui/material';
import KeyRounded from '@mui/icons-material/KeyRounded';
import KeyboardRounded from '@mui/icons-material/KeyboardRounded';
import PasswordRounded from '@mui/icons-material/PasswordRounded';
import HistoryRounded from '@mui/icons-material/HistoryRounded';
import SettingsRounded from '@mui/icons-material/SettingsRounded';
import ShieldRounded from '@mui/icons-material/ShieldRounded';
import LockRounded from '@mui/icons-material/LockRounded';
import PauseRounded from '@mui/icons-material/PauseRounded';
import PlayArrowRounded from '@mui/icons-material/PlayArrowRounded';
import DarkModeRounded from '@mui/icons-material/DarkModeRounded';
import LightModeRounded from '@mui/icons-material/LightModeRounded';
import { api, on, type Binding, type EntryView, type Settings, type Status } from '../api';
import { useNotify } from '../ui/Notifier';
import Entries from './Entries';
import Bindings from './Bindings';
import Generator from './Generator';
import ActivityScreen from './Activity';
import SettingsScreen from './Settings';
import Health from './Health';
import Keycaps from '../ui/Keycaps';

type Page = 'entries' | 'bindings' | 'health' | 'generator' | 'activity' | 'settings';

const NAV: { id: Page; label: string; icon: React.ReactNode }[] = [
  { id: 'entries', label: 'Kayıtlar', icon: <KeyRounded fontSize="small" /> },
  { id: 'bindings', label: 'Kısayollar', icon: <KeyboardRounded fontSize="small" /> },
  { id: 'health', label: 'Güvenlik raporu', icon: <ShieldRounded fontSize="small" /> },
  { id: 'generator', label: 'Şifre üretici', icon: <PasswordRounded fontSize="small" /> },
  { id: 'activity', label: 'Etkinlik', icon: <HistoryRounded fontSize="small" /> },
  { id: 'settings', label: 'Ayarlar', icon: <SettingsRounded fontSize="small" /> },
];

export interface VaultCtx {
  entries: EntryView[];
  bindings: Binding[];
  settings: Settings | null;
  reload: () => Promise<void>;
  go: (p: Page) => void;
}

export default function Shell({ status }: { status: Status }) {
  const [page, setPage] = useState<Page>('entries');
  const [entries, setEntries] = useState<EntryView[]>([]);
  const [bindings, setBindings] = useState<Binding[]>([]);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [issueCount, setIssueCount] = useState(0);
  const { mode, systemMode, setMode } = useColorScheme();
  const notify = useNotify();

  const reload = useCallback(async () => {
    const [e, b, s] = await Promise.all([api.listEntries(), api.listBindings(), api.getSettings()]);
    setEntries(e);
    setBindings(b);
    setSettings(s);
    api
      .passwordHealth()
      .then((h) => setIssueCount(h.filter((x) => x.issues.some((i) => i !== 'old')).length))
      .catch(() => {});
  }, []);

  useEffect(() => {
    reload();
    // Usage counters change when shortcuts fire in the background.
    return on('activity', () => api.listEntries().then(setEntries));
  }, [reload]);

  const ctx: VaultCtx = { entries, bindings, settings, reload, go: setPage };
  const resolved = mode === 'system' ? systemMode : mode;

  return (
    <Box sx={{ display: 'flex', height: '100vh', bgcolor: 'background.frame' }}>
      <Box component="nav" sx={{ width: 232, flexShrink: 0, display: 'flex', flexDirection: 'column', p: 2, pr: 1.5 }}>
        <Box sx={{ display: 'flex', alignItems: 'center', gap: 1.25, px: 1, mb: 3, mt: 0.5 }}>
          <Box
            sx={{
              width: 32,
              height: 32,
              borderRadius: '10px',
              bgcolor: 'primary.main',
              color: 'primary.contrastText',
              display: 'grid',
              placeItems: 'center',
            }}
          >
            <KeyboardRounded sx={{ fontSize: 18 }} />
          </Box>
          <Typography sx={{ fontWeight: 800, fontSize: 16, letterSpacing: '-0.01em' }}>PassWriter</Typography>
        </Box>
        <List disablePadding sx={{ display: 'grid', gap: 0.5 }}>
          {NAV.map((n) => {
            const active = n.id === page;
            return (
              <ListItemButton
                key={n.id}
                selected={active}
                onClick={() => setPage(n.id)}
                sx={(t) => ({
                  py: 0.75,
                  px: 1,
                  gap: 1.25,
                  '&.Mui-selected': { bgcolor: 'background.paper', boxShadow: t.palette.mode === 'light' ? '0 1px 2px rgb(16 24 40 / .06), 0 2px 6px rgb(16 24 40 / .06)' : 'none' },
                  '&.Mui-selected:hover': { bgcolor: 'background.paper' },
                })}
              >
                <Box
                  sx={(t) => ({
                    width: 32,
                    height: 32,
                    borderRadius: '10px',
                    display: 'grid',
                    placeItems: 'center',
                    bgcolor: active ? 'primary.main' : 'background.paper',
                    color: active ? 'primary.contrastText' : 'text.secondary',
                    border: active ? 'none' : `1px solid ${t.vars!.palette.line.main}`,
                  })}
                >
                  {n.icon}
                </Box>
                <ListItemText
                  primary={n.label}
                  slotProps={{ primary: { sx: { fontSize: 14, fontWeight: active ? 600 : 500 } } }}
                />
                {n.id === 'entries' && entries.length > 0 && (
                  <Typography variant="caption" color="text.secondary" className="tabular-nums">
                    {entries.length}
                  </Typography>
                )}
                {n.id === 'health' && issueCount > 0 && (
                  <Typography variant="caption" sx={{ color: 'error.main', fontWeight: 700 }} className="tabular-nums">
                    {issueCount}
                  </Typography>
                )}
                {n.id === 'bindings' && bindings.length > 0 && (
                  <Typography variant="caption" color="text.secondary" className="tabular-nums">
                    {bindings.filter((b) => b.enabled).length}
                  </Typography>
                )}
              </ListItemButton>
            );
          })}
        </List>
        <Box sx={{ flex: 1 }} />
        {settings?.quickPickTrigger && (
          <Box sx={{ px: 1, mb: 2 }}>
            <Typography variant="caption" color="text.secondary" component="div" sx={{ mb: 0.75 }}>
              Hızlı seçim
            </Typography>
            <Keycaps trigger={settings.quickPickTrigger} dense />
          </Box>
        )}
        <Box sx={{ display: 'flex', gap: 0.5, px: 0.5 }}>
          <Tooltip title={resolved === 'dark' ? 'Açık tema' : 'Koyu tema'}>
            <IconButton aria-label="Temayı değiştir" onClick={() => setMode(resolved === 'dark' ? 'light' : 'dark')}>
              {resolved === 'dark' ? <LightModeRounded fontSize="small" /> : <DarkModeRounded fontSize="small" />}
            </IconButton>
          </Tooltip>
          <Box sx={{ flex: 1 }} />
          <Button
            variant="outlined"
            size="small"
            startIcon={<LockRounded fontSize="small" />}
            onClick={() => api.lock()}
          >
            Kilitle
          </Button>
        </Box>
      </Box>

      <Box
        component="main"
        sx={(t) => ({
          flex: 1,
          minWidth: 0,
          m: 1,
          ml: 0,
          borderRadius: '20px',
          bgcolor: 'background.default',
          outline: `1px solid ${t.vars!.palette.line.main}`,
          display: 'flex',
          flexDirection: 'column',
          overflow: 'hidden',
        })}
      >
        <Box sx={{ display: 'flex', alignItems: 'center', gap: 1, px: 4, pt: 2, minHeight: 52 }}>
          <Box sx={{ flex: 1 }} />
          {!status.hooksOk && (
            <Chip
              color="error"
              variant="outlined"
              size="small"
              label="Kısayol dinleyicisi çalışmıyor — yeniden başlat"
              onClick={async () => {
                const ok = await api.checkHooks();
                notify(ok ? 'Kısayol dinleyicisi yeniden başlatıldı' : 'Dinleyici başlatılamadı', ok ? 'success' : 'error');
              }}
            />
          )}
          <Button
            size="small"
            variant={status.paused ? 'contained' : 'outlined'}
            color={status.paused ? 'warning' : 'primary'}
            startIcon={status.paused ? <PlayArrowRounded /> : <PauseRounded />}
            onClick={() => api.setPaused(!status.paused)}
          >
            {status.paused ? 'Kısayollar duraklatıldı — sürdür' : 'Duraklat'}
          </Button>
        </Box>
        <Box sx={{ flex: 1, overflow: 'auto', px: 4, pb: 4, pt: 1 }}>
          {page === 'entries' && <Entries ctx={ctx} />}
          {page === 'bindings' && <Bindings ctx={ctx} />}
          {page === 'health' && <Health ctx={ctx} />}
          {page === 'generator' && <Generator ctx={ctx} />}
          {page === 'activity' && <ActivityScreen />}
          {page === 'settings' && <SettingsScreen ctx={ctx} status={status} />}
        </Box>
      </Box>
    </Box>
  );
}
