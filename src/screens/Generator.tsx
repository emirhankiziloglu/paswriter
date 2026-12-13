import { useCallback, useEffect, useState } from 'react';
import { Box, Button, Card, CardContent, Grid, Slider, Stack, TextField, ToggleButton, ToggleButtonGroup, Typography } from '@mui/material';
import AutorenewRounded from '@mui/icons-material/AutorenewRounded';
import ContentCopyRounded from '@mui/icons-material/ContentCopyRounded';
import { api, errText, type GeneratorOptions } from '../api';
import { useNotify } from '../ui/Notifier';
import { PageHeader, Strength, SwitchRow } from '../ui/common';
import type { VaultCtx } from './Shell';

export default function Generator({ ctx }: { ctx: VaultCtx }) {
  const [o, setO] = useState<GeneratorOptions | null>(ctx.settings?.generator ?? null);
  const [out, setOut] = useState<{ value: string; entropyBits: number } | null>(null);
  const notify = useNotify();

  const run = useCallback(async (opts: GeneratorOptions) => setOut(await api.generate(opts)), []);

  useEffect(() => {
    if (o) run(o);
  }, [o, run]);

  if (!o) return null;
  const set = (patch: Partial<GeneratorOptions>) => setO({ ...o, ...patch });

  const saveDefaults = async () => {
    if (!ctx.settings) return;
    try {
      await api.saveSettings({ ...ctx.settings, generator: o });
      await ctx.reload();
      notify('Varsayılan üretici ayarları kaydedildi');
    } catch (e) {
      notify(errText(e), 'error');
    }
  };

  return (
    <>
      <PageHeader title="Şifre üretici" description="İşletim sisteminin güvenli rastgele sayı üreteciyle oluşturulur; hiçbir yere gönderilmez." />
      <Grid container spacing={3}>
        <Grid size={{ xs: 12, md: 7 }}>
          <Card>
            <CardContent>
              <Box
                className="mono selectable"
                sx={{
                  p: 2.5,
                  borderRadius: '12px',
                  bgcolor: 'background.muted',
                  fontSize: 20,
                  fontWeight: 600,
                  wordBreak: 'break-all',
                  minHeight: 72,
                  display: 'flex',
                  alignItems: 'center',
                }}
              >
                {out?.value}
              </Box>
              <Box sx={{ mt: 2 }}>
                <Strength bits={Math.round(out?.entropyBits ?? 0)} />
              </Box>
              <Stack direction="row" spacing={1} sx={{ mt: 2.5 }}>
                <Button
                  variant="contained"
                  startIcon={<ContentCopyRounded />}
                  onClick={async () => {
                    if (!out) return;
                    await api.copyText(out.value);
                    notify('Kopyalandı; pano kısa süre sonra temizlenecek');
                  }}
                >
                  Kopyala
                </Button>
                <Button variant="outlined" startIcon={<AutorenewRounded />} onClick={() => run(o)}>
                  Yeniden üret
                </Button>
              </Stack>
            </CardContent>
          </Card>
        </Grid>
        <Grid size={{ xs: 12, md: 5 }}>
          <Card>
            <CardContent>
              <ToggleButtonGroup
                exclusive
                size="small"
                fullWidth
                value={o.passphrase ? 'phrase' : 'chars'}
                onChange={(_, v) => v && set({ passphrase: v === 'phrase' })}
                sx={{ mb: 2.5 }}
              >
                <ToggleButton value="chars">Karakter</ToggleButton>
                <ToggleButton value="phrase">Kelime dizisi</ToggleButton>
              </ToggleButtonGroup>
              {o.passphrase ? (
                <>
                  <Typography variant="subtitle2">Kelime sayısı: {o.words}</Typography>
                  <Slider min={3} max={12} value={o.words} onChange={(_, v) => set({ words: v as number })} />
                  <TextField label="Ayraç" value={o.separator} onChange={(e) => set({ separator: e.target.value.slice(0, 3) })} sx={{ mt: 1 }} />
                </>
              ) : (
                <>
                  <Typography variant="subtitle2">Uzunluk: {o.length}</Typography>
                  <Slider min={8} max={96} value={o.length} onChange={(_, v) => set({ length: v as number })} />
                  <SwitchRow label="Küçük harf (a-z)" checked={o.lower} onChange={(lower) => set({ lower })} />
                  <SwitchRow label="Büyük harf (A-Z)" checked={o.upper} onChange={(upper) => set({ upper })} />
                  <SwitchRow label="Rakam (0-9)" checked={o.digits} onChange={(digits) => set({ digits })} />
                  <SwitchRow label="Sembol (!@#…)" checked={o.symbols} onChange={(symbols) => set({ symbols })} />
                  <SwitchRow
                    label="Karışan karakterleri çıkar"
                    description="I, l, 1, O, 0 gibi karakterler kullanılmaz."
                    checked={o.excludeAmbiguous}
                    onChange={(excludeAmbiguous) => set({ excludeAmbiguous })}
                  />
                </>
              )}
              <Button variant="text" size="small" onClick={saveDefaults} sx={{ mt: 1 }}>
                Bu ayarları varsayılan yap
              </Button>
            </CardContent>
          </Card>
        </Grid>
      </Grid>
    </>
  );
}
