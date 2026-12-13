import { useEffect, useState } from 'react';
import { Box, CircularProgress, Tooltip, Typography } from '@mui/material';
import { api, type TotpCode } from '../api';
import { useNotify } from './Notifier';

/** Live TOTP code with a countdown ring; click to copy. */
export default function TotpBadge({ id }: { id: string }) {
  const [code, setCode] = useState<TotpCode | null>(null);
  const notify = useNotify();

  useEffect(() => {
    let alive = true;
    const tick = () =>
      api
        .totp(id)
        .then((c) => alive && setCode(c))
        .catch(() => alive && setCode(null));
    tick();
    const t = setInterval(tick, 1000);
    return () => {
      alive = false;
      clearInterval(t);
    };
  }, [id]);

  if (!code) return <Typography variant="body2" color="error.main">Geçersiz</Typography>;
  const pct = (code.remaining / code.period) * 100;
  return (
    <Tooltip title="Kodu kopyala">
      <Box
        component="button"
        onClick={async () => {
          await api.copyField(id, 'totp');
          notify('Doğrulama kodu kopyalandı');
        }}
        sx={{
          all: 'unset',
          cursor: 'pointer',
          display: 'inline-flex',
          alignItems: 'center',
          gap: 1,
          px: 1,
          py: 0.25,
          borderRadius: '8px',
          '&:hover': { bgcolor: 'background.muted' },
          '&:focus-visible': { outline: '2px solid', outlineColor: 'primary.main' },
        }}
      >
        <Typography className="mono tabular-nums" sx={{ fontWeight: 700, letterSpacing: '0.08em', fontSize: 14 }}>
          {code.code.slice(0, Math.ceil(code.code.length / 2))} {code.code.slice(Math.ceil(code.code.length / 2))}
        </Typography>
        <CircularProgress
          variant="determinate"
          value={pct}
          size={14}
          thickness={6}
          color={code.remaining <= 5 ? 'error' : 'primary'}
        />
      </Box>
    </Tooltip>
  );
}
