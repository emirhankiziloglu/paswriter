import { useCallback, useEffect, useMemo, useState } from 'react';
import {
  Box,
  Button,
  Card,
  LinearProgress,
  Stack,
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableRow,
  ToggleButton,
  ToggleButtonGroup,
  Typography,
} from '@mui/material';
import VerifiedUserRounded from '@mui/icons-material/VerifiedUserRounded';
import { api, type EntryView, type HealthIssue, type HealthItem } from '../api';
import { PageHeader, StatusBadge, relTime } from '../ui/common';
import type { VaultCtx } from './Shell';
import EntrySheet from './EntrySheet';

type Filter = 'issues' | 'weak' | 'reused' | 'old' | 'all';

const ISSUE: Record<HealthIssue, { label: string; kind: 'error' | 'warning' | 'neutral' }> = {
  common: { label: 'Çok yaygın', kind: 'error' },
  weak: { label: 'Zayıf', kind: 'error' },
  empty: { label: 'Şifre yok', kind: 'error' },
  reused: { label: 'Tekrar kullanılıyor', kind: 'warning' },
  old: { label: '1 yıldan eski', kind: 'neutral' },
};

const matches = (h: HealthItem, f: Filter) =>
  f === 'all' ||
  (f === 'issues' && h.issues.length > 0) ||
  (f === 'weak' && h.issues.some((i) => i === 'weak' || i === 'common' || i === 'empty')) ||
  (f === 'reused' && h.issues.includes('reused')) ||
  (f === 'old' && h.issues.includes('old'));

export default function Health({ ctx }: { ctx: VaultCtx }) {
  const [items, setItems] = useState<HealthItem[] | null>(null);
  const [filter, setFilter] = useState<Filter>('issues');
  const [editing, setEditing] = useState<EntryView | null>(null);

  const load = useCallback(() => api.passwordHealth().then(setItems), []);
  // Re-run whenever entries change (after an edit in the sheet).
  useEffect(() => {
    load();
  }, [load, ctx.entries]);

  const counts = useMemo(() => {
    const c = (f: Filter) => items?.filter((h) => matches(h, f)).length ?? 0;
    return { issues: c('issues'), weak: c('weak'), reused: c('reused'), old: c('old'), all: items?.length ?? 0 };
  }, [items]);

  const rows = useMemo(
    () =>
      (items ?? [])
        .filter((h) => matches(h, filter))
        .sort((a, b) => b.issues.length - a.issues.length || a.bits - b.bits),
    [items, filter],
  );

  if (!items) return null;

  return (
    <>
      <PageHeader
        title="Güvenlik raporu"
        description="Şifreleriniz bu bilgisayarda incelenir; hiçbir yere gönderilmez."
      />

      {counts.all > 0 && counts.issues === 0 ? (
        <Card sx={{ p: 5, textAlign: 'center' }}>
          <VerifiedUserRounded sx={{ fontSize: 32, color: 'success.main', mb: 1 }} />
          <Typography variant="h6">Tüm şifreler sağlıklı</Typography>
          <Typography variant="body1" color="text.secondary" sx={{ mt: 0.5 }}>
            Zayıf, yaygın, tekrar kullanılan veya bir yıldan eski şifre yok.
          </Typography>
        </Card>
      ) : (
        <Card>
          <Box sx={{ p: 2 }}>
            <ToggleButtonGroup exclusive size="small" value={filter} onChange={(_, v) => v && setFilter(v)}>
              <ToggleButton value="issues">Sorunlu ({counts.issues})</ToggleButton>
              <ToggleButton value="weak">Zayıf / yaygın ({counts.weak})</ToggleButton>
              <ToggleButton value="reused">Tekrar kullanılan ({counts.reused})</ToggleButton>
              <ToggleButton value="old">Eski ({counts.old})</ToggleButton>
              <ToggleButton value="all">Tümü ({counts.all})</ToggleButton>
            </ToggleButtonGroup>
          </Box>
          <Table size="small">
            <TableHead>
              <TableRow>
                <TableCell>Kayıt</TableCell>
                <TableCell sx={{ width: 200 }}>Güç</TableCell>
                <TableCell>Sorunlar</TableCell>
                <TableCell align="right" sx={{ whiteSpace: 'nowrap' }}>
                  Son değişiklik
                </TableCell>
                <TableCell align="right" sx={{ width: 100 }} />
              </TableRow>
            </TableHead>
            <TableBody>
              {rows.map((h) => {
                const entry = ctx.entries.find((e) => e.id === h.id);
                const color = h.bits < 50 ? 'error' : h.bits < 70 ? 'warning' : 'success';
                return (
                  <TableRow key={h.id} hover>
                    <TableCell>
                      <Typography variant="body1" sx={{ fontWeight: 600 }} noWrap>
                        {h.title}
                      </Typography>
                      {h.username && (
                        <Typography variant="body2" color="text.secondary" noWrap>
                          {h.username}
                        </Typography>
                      )}
                    </TableCell>
                    <TableCell>
                      <Box sx={{ display: 'flex', alignItems: 'center', gap: 1 }}>
                        <LinearProgress
                          variant="determinate"
                          color={color}
                          value={Math.min(100, (h.bits / 110) * 100)}
                          sx={{ flex: 1, height: 6, borderRadius: 3, bgcolor: 'background.muted' }}
                        />
                        <Typography variant="caption" color="text.secondary" className="tabular-nums" sx={{ width: 48, textAlign: 'right' }}>
                          {h.bits} bit
                        </Typography>
                      </Box>
                    </TableCell>
                    <TableCell>
                      <Stack direction="row" spacing={0.5} sx={{ flexWrap: 'wrap', gap: 0.5 }}>
                        {h.issues.length === 0 && <StatusBadge kind="success" label="Sağlıklı" />}
                        {h.issues.map((i) => (
                          <StatusBadge
                            key={i}
                            kind={ISSUE[i].kind}
                            label={i === 'reused' ? `${h.reusedWith + 1} kayıtta aynı` : ISSUE[i].label}
                          />
                        ))}
                      </Stack>
                    </TableCell>
                    <TableCell align="right">
                      <Typography variant="body2" color="text.secondary">
                        {relTime(h.updated)}
                      </Typography>
                    </TableCell>
                    <TableCell align="right">
                      {h.issues.length > 0 && entry && (
                        <Button size="small" variant="outlined" onClick={() => setEditing(entry)}>
                          Düzelt
                        </Button>
                      )}
                    </TableCell>
                  </TableRow>
                );
              })}
              {rows.length === 0 && (
                <TableRow>
                  <TableCell colSpan={5} sx={{ py: 5, textAlign: 'center' }}>
                    <Typography color="text.secondary">
                      {counts.all === 0 ? 'Henüz kayıt yok.' : 'Bu filtrede kayıt yok.'}
                    </Typography>
                  </TableCell>
                </TableRow>
              )}
            </TableBody>
          </Table>
        </Card>
      )}

      <EntrySheet key={editing?.id ?? 'none'} open={!!editing} entry={editing} ctx={ctx} onClose={() => setEditing(null)} />
    </>
  );
}
