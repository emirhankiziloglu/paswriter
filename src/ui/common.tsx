import { useState, type ReactNode } from 'react';
import {
  Box,
  FormControlLabel,
  IconButton,
  InputAdornment,
  LinearProgress,
  Stack,
  Switch,
  TextField,
  Tooltip,
  Typography,
  type TextFieldProps,
} from '@mui/material';
import VisibilityRounded from '@mui/icons-material/VisibilityRounded';
import VisibilityOffRounded from '@mui/icons-material/VisibilityOffRounded';

export function PageHeader({ title, description, actions }: { title: string; description?: string; actions?: ReactNode }) {
  return (
    <Box sx={{ display: 'flex', alignItems: 'flex-end', gap: 2, mb: 3, flexWrap: 'wrap' }}>
      <Box sx={{ flex: 1, minWidth: 240 }}>
        <Typography variant="h4" component="h1">
          {title}
        </Typography>
        {description && (
          <Typography variant="body1" color="text.secondary" sx={{ mt: 0.5 }}>
            {description}
          </Typography>
        )}
      </Box>
      {actions && <Stack direction="row" spacing={1}>{actions}</Stack>}
    </Box>
  );
}

export function SecretField(props: TextFieldProps & { onReveal?: () => Promise<void> | void }) {
  const { onReveal, slotProps, ...rest } = props;
  const [show, setShow] = useState(false);
  const toggle = async () => {
    if (!show && onReveal) await onReveal();
    setShow((s) => !s);
  };
  return (
    <TextField
      {...rest}
      type={show ? 'text' : 'password'}
      slotProps={{
        ...slotProps,
        // Keep the label up so "stored" placeholders stay visible on empty fields.
        inputLabel: { ...(rest.placeholder ? { shrink: true } : {}), ...(slotProps?.inputLabel as object) },
        htmlInput: { spellCheck: false, autoComplete: 'off', className: 'mono', ...(slotProps?.htmlInput as object) },
        input: {
          endAdornment: (
            <InputAdornment position="end">
              <Tooltip title={show ? 'Gizle' : 'Göster'}>
                <IconButton size="small" edge="end" aria-label={show ? 'Gizle' : 'Göster'} onClick={toggle}>
                  {show ? <VisibilityOffRounded fontSize="small" /> : <VisibilityRounded fontSize="small" />}
                </IconButton>
              </Tooltip>
            </InputAdornment>
          ),
          ...(slotProps?.input as object),
        },
      }}
    />
  );
}

/** Rough strength estimate: character pool size × length, with penalties for repeats. */
export function estimateBits(pw: string): number {
  if (!pw) return 0;
  let pool = 0;
  if (/[a-zçğıöşü]/.test(pw)) pool += 26;
  if (/[A-ZÇĞİÖŞÜ]/.test(pw)) pool += 26;
  if (/\d/.test(pw)) pool += 10;
  if (/[^A-Za-z0-9çğıöşüÇĞİÖŞÜ]/.test(pw)) pool += 30;
  const unique = new Set(pw).size;
  const effectiveLen = Math.min(pw.length, unique * 2);
  return Math.round(effectiveLen * Math.log2(Math.max(pool, 2)));
}

export function Strength({ value, bits: given }: { value?: string; bits?: number }) {
  const bits = given ?? estimateBits(value ?? '');
  const levels = [
    { max: 40, label: 'Zayıf', color: 'error' as const },
    { max: 64, label: 'Orta', color: 'warning' as const },
    { max: 90, label: 'Güçlü', color: 'success' as const },
    { max: Infinity, label: 'Çok güçlü', color: 'success' as const },
  ];
  const lvl = levels.find((l) => bits < l.max)!;
  return (
    <Box sx={{ display: 'flex', alignItems: 'center', gap: 1.5 }}>
      <LinearProgress
        variant="determinate"
        color={lvl.color}
        value={Math.min(100, (bits / 110) * 100)}
        sx={{ flex: 1, height: 6, borderRadius: 3, bgcolor: 'background.muted' }}
      />
      <Typography variant="caption" color="text.secondary" sx={{ minWidth: 120, textAlign: 'right' }} className="tabular-nums">
        {lvl.label} · ~{bits} bit
      </Typography>
    </Box>
  );
}

export function SwitchRow({
  label,
  description,
  checked,
  onChange,
  disabled,
}: {
  label: string;
  description?: string;
  checked: boolean;
  onChange: (v: boolean) => void;
  disabled?: boolean;
}) {
  return (
    <FormControlLabel
      labelPlacement="start"
      disabled={disabled}
      sx={{ mx: 0, width: '100%', justifyContent: 'space-between', gap: 2, py: 1 }}
      control={<Switch checked={checked} onChange={(e) => onChange(e.target.checked)} />}
      label={
        <Box>
          <Typography variant="body1" sx={{ fontWeight: 600 }}>
            {label}
          </Typography>
          {description && (
            <Typography variant="body2" color="text.secondary">
              {description}
            </Typography>
          )}
        </Box>
      }
    />
  );
}

const STATUS = {
  success: { fg: 'success.main', label: 'Yazıldı' },
  warning: { fg: 'warning.main', label: 'Durduruldu' },
  error: { fg: 'error.main', label: 'Başarısız' },
  neutral: { fg: 'text.secondary', label: '' },
} as const;

export function StatusBadge({ kind, label }: { kind: keyof typeof STATUS; label?: string }) {
  const s = STATUS[kind];
  return (
    <Box
      sx={{
        display: 'inline-flex',
        alignItems: 'center',
        gap: 0.75,
        px: 1,
        height: 24,
        borderRadius: 999,
        bgcolor: 'background.muted',
        fontSize: 12,
        fontWeight: 600,
        color: s.fg,
        whiteSpace: 'nowrap',
      }}
    >
      <Box sx={{ width: 6, height: 6, borderRadius: '50%', bgcolor: s.fg }} />
      {label ?? s.label}
    </Box>
  );
}

export function relTime(ts: number): string {
  if (!ts) return '—';
  const s = Math.round((Date.now() - ts) / 1000);
  if (s < 60) return 'az önce';
  if (s < 3600) return `${Math.floor(s / 60)} dk önce`;
  if (s < 86400) return `${Math.floor(s / 3600)} sa önce`;
  if (s < 86400 * 7) return `${Math.floor(s / 86400)} gün önce`;
  return new Date(ts).toLocaleDateString('tr-TR');
}

export const ENTRY_COLORS = ['', '#2563EB', '#16A34A', '#D97706', '#DC2626', '#9333EA', '#0891B2', '#DB2777', '#52525B'];

export function ColorDot({ color, size = 10 }: { color: string; size?: number }) {
  return (
    <Box
      sx={(t) => ({
        width: size,
        height: size,
        borderRadius: '50%',
        flexShrink: 0,
        bgcolor: color || 'transparent',
        border: color ? 'none' : `1.5px solid ${t.vars!.palette.line.strong}`,
      })}
    />
  );
}
