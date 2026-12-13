import { useEffect, useMemo, useState } from 'react';
import {
  Box,
  Button,
  Card,
  Chip,
  IconButton,
  InputAdornment,
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableRow,
  TextField,
  Tooltip,
  Typography,
} from '@mui/material';
import AddRounded from '@mui/icons-material/AddRounded';
import SearchRounded from '@mui/icons-material/SearchRounded';
import ContentCopyRounded from '@mui/icons-material/ContentCopyRounded';
import PersonRounded from '@mui/icons-material/PersonRounded';
import StarRounded from '@mui/icons-material/StarRounded';
import KeyRounded from '@mui/icons-material/KeyRounded';
import { api, errText, type EntryView } from '../api';
import { useNotify } from '../ui/Notifier';
import { ColorDot, PageHeader, relTime } from '../ui/common';
import type { VaultCtx } from './Shell';
import EntrySheet from './EntrySheet';
import TotpBadge from '../ui/TotpBadge';

export default function Entries({ ctx }: { ctx: VaultCtx }) {
  const [q, setQ] = useState('');
  const [tag, setTag] = useState<string | null>(null);
  const [editing, setEditing] = useState<EntryView | 'new' | null>(null);
  const notify = useNotify();

  const tags = useMemo(() => [...new Set(ctx.entries.flatMap((e) => e.tags))].sort((a, b) => a.localeCompare(b, 'tr')), [ctx.entries]);

  const rows = useMemo(() => {
    const needle = q.trim().toLocaleLowerCase('tr-TR');
    return ctx.entries
      .filter((e) => !tag || e.tags.includes(tag))
      .filter(
        (e) =>
          !needle ||
          [e.title, e.username, e.url, ...e.tags].some((f) => f.toLocaleLowerCase('tr-TR').includes(needle)),
      )
      .sort((a, b) => Number(b.favorite) - Number(a.favorite) || a.title.localeCompare(b.title, 'tr'));
  }, [ctx.entries, q, tag]);

  // Keep the open sheet in sync after saves.
  useEffect(() => {
    if (editing && editing !== 'new' && !ctx.entries.some((e) => e.id === editing.id)) setEditing(null);
  }, [ctx.entries, editing]);

  const copy = async (e: EntryView, field: 'password' | 'username') => {
    try {
      await api.copyField(e.id, field);
      const secs = ctx.settings?.clipboardClearSeconds ?? 0;
      notify(field === 'password' ? `Şifre kopyalandı${secs ? `, ${secs} sn sonra panodan silinecek` : ''}` : 'Kullanıcı adı kopyalandı');
    } catch (err) {
      notify(errText(err), 'error');
    }
  };

  return (
    <>
      <PageHeader
        title="Kayıtlar"
        description="Şifreleriniz yalnızca bu bilgisayarda, ana şifrenizle şifreli tutulur."
        actions={
          <Button variant="contained" startIcon={<AddRounded />} onClick={() => setEditing('new')}>
            Yeni kayıt
          </Button>
        }
      />

      {ctx.entries.length === 0 ? (
        <Card sx={{ p: 6, textAlign: 'center' }}>
          <KeyRounded sx={{ fontSize: 32, color: 'text.secondary', mb: 1 }} />
          <Typography variant="h6">Henüz kayıt yok</Typography>
          <Typography variant="body1" color="text.secondary" sx={{ mt: 0.5, mb: 2.5, maxWidth: 440, mx: 'auto' }}>
            Bir şifre ekleyin, ardından ona klavye veya mouse kısayolu atayın. Kısayola bastığınızda şifre odaktaki alana yazılır.
          </Typography>
          <Box sx={{ display: 'flex', gap: 1, justifyContent: 'center' }}>
            <Button variant="contained" startIcon={<AddRounded />} onClick={() => setEditing('new')}>
              İlk kaydı ekle
            </Button>
            <Button variant="outlined" onClick={() => ctx.go('settings')}>
              CSV / yedekten içe aktar
            </Button>
          </Box>
        </Card>
      ) : (
        <Card>
          <Box sx={{ display: 'flex', gap: 1.5, p: 2, alignItems: 'center', flexWrap: 'wrap' }}>
            <TextField
              placeholder="Başlık, kullanıcı adı, adres veya etiket ara"
              value={q}
              onChange={(e) => setQ(e.target.value)}
              sx={{ maxWidth: 380 }}
              slotProps={{
                input: {
                  startAdornment: (
                    <InputAdornment position="start">
                      <SearchRounded fontSize="small" />
                    </InputAdornment>
                  ),
                },
              }}
            />
            {tags.map((t) => (
              <Chip
                key={t}
                size="small"
                label={t}
                variant={tag === t ? 'filled' : 'outlined'}
                color={tag === t ? 'primary' : 'default'}
                onClick={() => setTag(tag === t ? null : t)}
              />
            ))}
          </Box>
          <Table size="small">
            <TableHead>
              <TableRow>
                <TableCell>Başlık</TableCell>
                <TableCell>Kullanıcı adı</TableCell>
                <TableCell>TOTP</TableCell>
                <TableCell align="right">Kısayol</TableCell>
                <TableCell align="right">Son kullanım</TableCell>
                <TableCell align="right" sx={{ width: 104 }} />
              </TableRow>
            </TableHead>
            <TableBody>
              {rows.map((e) => (
                <TableRow key={e.id} hover onClick={() => setEditing(e)} sx={{ cursor: 'pointer' }}>
                  <TableCell>
                    <Box sx={{ display: 'flex', alignItems: 'center', gap: 1.25, minWidth: 0 }}>
                      <ColorDot color={e.color} />
                      <Box sx={{ minWidth: 0 }}>
                        <Typography variant="body1" sx={{ fontWeight: 600, display: 'flex', alignItems: 'center', gap: 0.5 }} noWrap>
                          {e.title}
                          {e.favorite && <StarRounded sx={{ fontSize: 16, color: 'warning.main' }} />}
                        </Typography>
                        {e.url && (
                          <Typography variant="body2" color="text.secondary" noWrap sx={{ maxWidth: 280 }}>
                            {e.url}
                          </Typography>
                        )}
                      </Box>
                    </Box>
                  </TableCell>
                  <TableCell>
                    <Typography variant="body1" noWrap sx={{ maxWidth: 220 }}>
                      {e.username || '—'}
                    </Typography>
                  </TableCell>
                  <TableCell onClick={(ev) => ev.stopPropagation()}>{e.hasTotp ? <TotpBadge id={e.id} /> : '—'}</TableCell>
                  <TableCell align="right" className="tabular-nums">
                    {e.bindingCount || '—'}
                  </TableCell>
                  <TableCell align="right">
                    <Typography variant="body2" color="text.secondary">
                      {relTime(e.lastUsed)}
                    </Typography>
                  </TableCell>
                  <TableCell align="right" onClick={(ev) => ev.stopPropagation()} sx={{ whiteSpace: 'nowrap' }}>
                    <Tooltip title="Kullanıcı adını kopyala">
                      <span>
                        <IconButton size="small" aria-label="Kullanıcı adını kopyala" disabled={!e.username} onClick={() => copy(e, 'username')}>
                          <PersonRounded fontSize="small" />
                        </IconButton>
                      </span>
                    </Tooltip>
                    <Tooltip title="Şifreyi kopyala">
                      <span>
                        <IconButton size="small" aria-label="Şifreyi kopyala" disabled={!e.hasPassword} onClick={() => copy(e, 'password')}>
                          <ContentCopyRounded fontSize="small" />
                        </IconButton>
                      </span>
                    </Tooltip>
                  </TableCell>
                </TableRow>
              ))}
              {rows.length === 0 && (
                <TableRow>
                  <TableCell colSpan={6} sx={{ py: 5, textAlign: 'center' }}>
                    <Typography color="text.secondary">Aramanızla eşleşen kayıt yok.</Typography>
                  </TableCell>
                </TableRow>
              )}
            </TableBody>
          </Table>
        </Card>
      )}

      <EntrySheet
        key={editing === 'new' ? 'new' : editing?.id ?? 'none'}
        open={!!editing}
        entry={editing === 'new' ? null : editing}
        ctx={ctx}
        onClose={() => setEditing(null)}
      />
    </>
  );
}
