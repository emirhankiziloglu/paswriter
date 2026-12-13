import { useEffect, useState } from 'react';
import { Box, GlobalStyles, Typography } from '@mui/material';
import CheckCircleRounded from '@mui/icons-material/CheckCircleRounded';
import WarningRounded from '@mui/icons-material/WarningRounded';
import ErrorRounded from '@mui/icons-material/ErrorRounded';
import InfoRounded from '@mui/icons-material/InfoRounded';
import { on, type Osd } from '../api';
import { shadow } from '../theme';

const ICON = {
  success: <CheckCircleRounded sx={{ color: 'success.main' }} />,
  warning: <WarningRounded sx={{ color: 'warning.main' }} />,
  error: <ErrorRounded sx={{ color: 'error.main' }} />,
  info: <InfoRounded sx={{ color: 'info.main' }} />,
};

/** Small click-through toast window shown after a shortcut fires. */
export default function OsdView() {
  const [msg, setMsg] = useState<Osd | null>(null);
  useEffect(() => on<Osd>('osd', setMsg), []);

  return (
    <>
      <GlobalStyles styles={{ 'html, body, #root': { background: 'transparent !important', height: '100%', overflow: 'hidden' } }} />
      {msg && (
        <Box sx={{ height: '100%', p: '8px', display: 'flex', alignItems: 'flex-end' }}>
          <Box
            sx={(t) => ({
              width: '100%',
              display: 'flex',
              alignItems: 'center',
              gap: 1.5,
              px: 2,
              py: 1.5,
              borderRadius: '14px',
              bgcolor: 'background.paper',
              border: `1px solid ${t.vars!.palette.line.strong}`,
              boxShadow: shadow.menu,
            })}
          >
            {ICON[msg.kind] ?? ICON.info}
            <Box sx={{ minWidth: 0 }}>
              <Typography sx={{ fontWeight: 700, fontSize: 14 }} noWrap>
                {msg.title}
              </Typography>
              <Typography variant="body2" color="text.secondary" noWrap>
                {msg.message}
              </Typography>
            </Box>
          </Box>
        </Box>
      )}
    </>
  );
}
