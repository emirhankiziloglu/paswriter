import { useEffect, useState } from 'react';
import { Alert, Box, Button, Card, CardContent, Divider, Stack, Typography } from '@mui/material';
import LockRounded from '@mui/icons-material/LockRounded';
import BoltRounded from '@mui/icons-material/BoltRounded';
import { api, errText, type Status } from '../api';
import { SecretField, Strength } from '../ui/common';

export default function Auth({ status }: { status: Status }) {
  const creating = !status.exists;
  const [pw, setPw] = useState('');
  const [pw2, setPw2] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

  const quick = async () => {
    setBusy(true);
    setError('');
    try {
      await api.unlockQuick();
    } catch (e) {
      setError(errText(e));
    } finally {
      setBusy(false);
    }
  };

  useEffect(() => {
    // Quick unlock is opt-in; try it once automatically when the window opens.
    if (!creating && status.quickUnlock) quick();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError('');
    if (creating) {
      if (pw.length < 8) return setError('Ana şifre en az 8 karakter olmalı.');
      if (pw !== pw2) return setError('Şifreler eşleşmiyor.');
    }
    setBusy(true);
    try {
      if (creating) await api.createVault(pw);
      else await api.unlock(pw);
      setPw('');
      setPw2('');
    } catch (err) {
      setError(errText(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Box sx={{ minHeight: '100vh', display: 'grid', placeItems: 'center', p: 2, bgcolor: 'background.frame' }}>
      <Card sx={{ width: '100%', maxWidth: 440 }}>
        <CardContent sx={{ p: 4 }}>
          <Box
            sx={{
              width: 44,
              height: 44,
              borderRadius: '12px',
              bgcolor: 'primary.main',
              color: 'primary.contrastText',
              display: 'grid',
              placeItems: 'center',
              mb: 2.5,
            }}
          >
            <LockRounded />
          </Box>
          <Typography variant="h5" component="h1">
            {creating ? 'Kasanızı oluşturun' : 'PassWriter kilitli'}
          </Typography>
          <Typography variant="body1" color="text.secondary" sx={{ mt: 0.75, mb: 3 }}>
            {creating
              ? 'Tüm şifreleriniz bu ana şifreyle bu bilgisayarda şifrelenir. Unutursanız kurtarılamaz.'
              : 'Kısayolların çalışması için kasayı açın.'}
          </Typography>
          <form onSubmit={submit}>
            <Stack spacing={2}>
              <SecretField
                label="Ana şifre"
                value={pw}
                onChange={(e) => setPw(e.target.value)}
                autoFocus
                disabled={busy}
              />
              {creating && (
                <>
                  <Strength value={pw} />
                  <SecretField label="Ana şifre (tekrar)" value={pw2} onChange={(e) => setPw2(e.target.value)} disabled={busy} />
                </>
              )}
              {error && <Alert severity="error">{error}</Alert>}
              {status.recoveredFromBackup && <Alert severity="warning">Kasa dosyası bozuktu, son yedekten açıldı.</Alert>}
              <Button type="submit" variant="contained" size="large" disabled={busy || !pw}>
                {busy ? 'Anahtar türetiliyor…' : creating ? 'Kasayı oluştur' : 'Kilidi aç'}
              </Button>
            </Stack>
          </form>
          {!creating && status.quickUnlock && (
            <>
              <Divider sx={{ my: 2.5 }} />
              <Button fullWidth variant="outlined" startIcon={<BoltRounded />} onClick={quick} disabled={busy}>
                Bu Windows hesabıyla hızlı aç
              </Button>
            </>
          )}
          <Typography variant="caption" color="text.secondary" component="p" sx={{ mt: 3 }} className="selectable">
            {status.vaultPath}
          </Typography>
        </CardContent>
      </Card>
    </Box>
  );
}
