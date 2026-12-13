import { useEffect, useRef, useState } from 'react';
import { Alert, Box, Button, IconButton, Tooltip, Typography } from '@mui/material';
import FiberManualRecordRounded from '@mui/icons-material/FiberManualRecordRounded';
import CloseRounded from '@mui/icons-material/CloseRounded';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { api, type Trigger } from '../api';
import { systemConflict } from '../lib/keys';
import Keycaps from './Keycaps';

interface Props {
  value: Trigger | null;
  onChange: (t: Trigger | null) => void;
  label?: string;
  conflicts?: string[];
}

// Only one field may record at a time: the global hook delivers a single result.
let owner: symbol | null = null;
const ownerChanged = new EventTarget();

/** Shows a trigger and records a new one through the global hooks (keyboard or mouse). */
export default function TriggerField({ value, onChange, label, conflicts = [] }: Props) {
  const [recording, setRecording] = useState(false);
  const onChangeRef = useRef(onChange);
  onChangeRef.current = onChange;
  const me = useRef(Symbol('trigger-field'));
  const unlisten = useRef<UnlistenFn | null>(null);

  const stopLocal = () => {
    unlisten.current?.();
    unlisten.current = null;
    setRecording(false);
  };

  const stop = () => {
    if (owner === me.current) {
      owner = null;
      api.stopRecording();
    }
    stopLocal();
  };

  useEffect(() => {
    // Another field took over recording: this one stops listening.
    const onOwner = () => {
      if (owner !== me.current) stopLocal();
    };
    ownerChanged.addEventListener('change', onOwner);
    return () => {
      ownerChanged.removeEventListener('change', onOwner);
      stop();
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const start = async () => {
    owner = me.current;
    ownerChanged.dispatchEvent(new Event('change'));
    setRecording(true);
    // Listen first, then arm the hook, so a fast keypress cannot be lost.
    const un = await listen<Trigger | null>('record-result', (e) => {
      if (owner !== me.current) return;
      owner = null;
      stopLocal();
      if (e.payload) onChangeRef.current(e.payload);
    });
    if (owner !== me.current) {
      un();
      return;
    }
    unlisten.current = un;
    await api.startRecording();
  };

  const warn = systemConflict(value);

  return (
    <Box>
      {label && (
        <Typography variant="subtitle2" sx={{ mb: 0.75 }}>
          {label}
        </Typography>
      )}
      <Box
        sx={(t) => ({
          display: 'flex',
          alignItems: 'center',
          gap: 1.5,
          minHeight: 48,
          px: 1.5,
          py: 1,
          borderRadius: '10px',
          border: `1px ${recording ? 'dashed' : 'solid'} ${recording ? t.vars!.palette.primary.main : t.vars!.palette.line.main}`,
          bgcolor: recording ? 'background.muted' : 'background.paper',
        })}
      >
        <Box sx={{ flex: 1, minWidth: 0 }}>
          {recording ? (
            <Typography variant="body2" sx={{ fontWeight: 600 }}>
              Tuş kombinasyonuna veya mouse tuşuna basın…{' '}
              <Typography component="span" variant="body2" color="text.secondary">
                (Esc iptal)
              </Typography>
            </Typography>
          ) : (
            <Keycaps trigger={value} />
          )}
        </Box>
        {!recording && value && (
          <Tooltip title="Kısayolu kaldır">
            <IconButton size="small" aria-label="Kısayolu kaldır" onClick={() => onChange(null)}>
              <CloseRounded fontSize="small" />
            </IconButton>
          </Tooltip>
        )}
        <Button
          size="small"
          variant={recording ? 'text' : 'outlined'}
          startIcon={!recording && <FiberManualRecordRounded sx={{ color: 'error.main' }} />}
          onClick={recording ? stop : start}
        >
          {recording ? 'Vazgeç' : value ? 'Değiştir' : 'Kaydet'}
        </Button>
      </Box>
      <Typography variant="caption" color="text.secondary" sx={{ display: 'block', mt: 0.75 }}>
        Klavye (ör. Ctrl+Alt+1), mouse yan tuşları, orta tık, değiştiricili tık veya tekerlek kullanılabilir.
      </Typography>
      {warn && (
        <Alert severity="warning" sx={{ mt: 1 }}>
          {warn}
        </Alert>
      )}
      {conflicts.map((c) => (
        <Alert key={c} severity="error" sx={{ mt: 1 }}>
          {c}
        </Alert>
      ))}
    </Box>
  );
}
