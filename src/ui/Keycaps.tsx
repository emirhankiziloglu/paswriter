import { Box, Typography } from '@mui/material';
import MouseRounded from '@mui/icons-material/MouseRounded';
import type { Trigger } from '../api';
import { triggerParts } from '../lib/keys';

export function Keycap({ children, dense }: { children: React.ReactNode; dense?: boolean }) {
  return (
    <Box
      component="kbd"
      sx={(t) => ({
        display: 'inline-flex',
        alignItems: 'center',
        gap: 0.5,
        px: dense ? 0.75 : 1,
        minHeight: dense ? 22 : 26,
        borderRadius: '7px',
        border: `1px solid ${t.vars!.palette.line.strong}`,
        borderBottomWidth: 2,
        bgcolor: 'background.paper',
        fontFamily: 'inherit',
        fontSize: dense ? 12 : 12.5,
        fontWeight: 600,
        whiteSpace: 'nowrap',
        color: 'text.primary',
      })}
    >
      {children}
    </Box>
  );
}

export default function Keycaps({ trigger, dense, empty = 'Atanmadı' }: { trigger: Trigger | null | undefined; dense?: boolean; empty?: string }) {
  if (!trigger) {
    return (
      <Typography variant="body2" color="text.secondary">
        {empty}
      </Typography>
    );
  }
  const parts = triggerParts(trigger);
  return (
    <Box sx={{ display: 'inline-flex', alignItems: 'center', gap: 0.5, flexWrap: 'wrap' }}>
      {parts.map((p, i) => (
        <Box key={i} sx={{ display: 'inline-flex', alignItems: 'center', gap: 0.5 }}>
          {i > 0 && (
            <Typography component="span" variant="caption" color="text.secondary">
              +
            </Typography>
          )}
          <Keycap dense={dense}>
            {trigger.kind === 'mouse' && i === parts.length - 1 && <MouseRounded sx={{ fontSize: 14 }} />}
            {p}
          </Keycap>
        </Box>
      ))}
    </Box>
  );
}
