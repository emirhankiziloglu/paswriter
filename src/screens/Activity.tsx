import { useEffect, useState } from 'react';
import { Button, Card, Table, TableBody, TableCell, TableHead, TableRow, Typography } from '@mui/material';
import { api, on, type Activity } from '../api';
import { PageHeader, StatusBadge } from '../ui/common';
import { useNotify } from '../ui/Notifier';

const KIND = { typed: 'success', aborted: 'warning', failed: 'error', copied: 'neutral' } as const;
const LABEL = { typed: 'Yazıldı', aborted: 'Durduruldu', failed: 'Başarısız', copied: 'Kopyalandı' } as const;

export default function ActivityScreen() {
  const [rows, setRows] = useState<Activity[]>([]);
  const notify = useNotify();

  useEffect(() => {
    api.listActivity().then(setRows);
    return on<Activity>('activity', (a) => setRows((r) => [a, ...r].slice(0, 1000)));
  }, []);

  return (
    <>
      <PageHeader
        title="Etkinlik"
        description="Hangi kısayolun nereye yazdığı kaydedilir. Şifrelerin kendisi asla kaydedilmez."
        actions={
          rows.length > 0 && (
            <Button
              variant="outlined"
              onClick={async () => {
                await api.clearActivity();
                setRows([]);
                notify('Etkinlik geçmişi temizlendi');
              }}
            >
              Geçmişi temizle
            </Button>
          )
        }
      />
      <Card>
        <Table size="small">
          <TableHead>
            <TableRow>
              <TableCell sx={{ width: 150 }}>Zaman</TableCell>
              <TableCell sx={{ width: 120 }}>Sonuç</TableCell>
              <TableCell>Kayıt / kısayol</TableCell>
              <TableCell>Hedef</TableCell>
              <TableCell>Ayrıntı</TableCell>
            </TableRow>
          </TableHead>
          <TableBody>
            {rows.map((a, i) => (
              <TableRow key={`${a.ts}-${i}`}>
                <TableCell className="tabular-nums">
                  <Typography variant="body2">{new Date(a.ts).toLocaleString('tr-TR', { dateStyle: 'short', timeStyle: 'medium' })}</Typography>
                </TableCell>
                <TableCell>
                  <StatusBadge kind={KIND[a.outcome] ?? 'neutral'} label={LABEL[a.outcome] ?? a.outcome} />
                </TableCell>
                <TableCell>
                  <Typography variant="body1" sx={{ fontWeight: 600 }} noWrap>
                    {a.entryTitle || a.bindingName || '—'}
                  </Typography>
                  {a.entryTitle && a.bindingName && (
                    <Typography variant="body2" color="text.secondary" noWrap>
                      {a.bindingName}
                    </Typography>
                  )}
                </TableCell>
                <TableCell>
                  <Typography variant="body1" noWrap>
                    {a.process || '—'}
                  </Typography>
                  <Typography variant="body2" color="text.secondary" noWrap sx={{ maxWidth: 280 }}>
                    {a.windowTitle}
                  </Typography>
                </TableCell>
                <TableCell>
                  <Typography variant="body2" color="text.secondary">
                    {a.detail || '—'}
                  </Typography>
                </TableCell>
              </TableRow>
            ))}
            {rows.length === 0 && (
              <TableRow>
                <TableCell colSpan={5} sx={{ py: 5, textAlign: 'center' }}>
                  <Typography color="text.secondary">Henüz bir kısayol kullanılmadı.</Typography>
                </TableCell>
              </TableRow>
            )}
          </TableBody>
        </Table>
      </Card>
    </>
  );
}
