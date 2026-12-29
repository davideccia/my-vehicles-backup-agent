# Brand kit — My Vehicles Backup Agent

Direzione approvata (29/12/2026): **D — M + badge database**. La M-tornante
dell'app My Vehicles, intatta, con un badge database (tile ambra + cilindro ink)
in basso a destra. Nella famiglia del brand padre (`~/www/my_vehicles/brand`):
stessa palette ink/cream/amber, stesso linguaggio strada con tratteggi-foro.

Tutto il lavoro è isolato qui in `brand/`; nessun file dell'app o del servizio è
stato toccato (solo `.dockerignore` esclude `brand/` dal contesto Docker).

## Contenuto

```
brand/
├── brief.md                  brief + assunzioni + mappa parole
├── guidelines.md             linee guida d'uso (clear space, minime, misuse)
├── presentation-spec.json    spec del board
├── presentation.html         board finale (5 slide) — apri nel browser
├── slides/                   slide PNG del board
├── renders/kit/              PNG di verifica dei master (512 px)
├── renders-ref/              render del simbolo padre (riferimento famiglia)
├── tools/                    generatori Python riproducibili + font OFL
└── kit/
    ├── symbol/               master: ink/reversed, small cut, mono + black/white/mono-*
    ├── lockups/              orizzontale + stacked, ink e reversed
    ├── icon/                 app-icon square/rounded + favicon-source (SVG)
    └── web/                  favicon.ico/svg/png 16/32/48, apple-touch, icon-192/512,
                              maskable-512, site.webmanifest, head-snippet.html
```

## Riprodurre / modificare

I master sono generati da script (fonttools nel venv del brand padre):

```bash
cd brand
VENV=~/www/my_vehicles/brand/.venv/bin/python
$VENV tools/build_kit.py     # simboli, lockup, icone app/favicon
python3 ~/.agents/skills/logo-design/scripts/export_variants.py \
    kit/symbol/backup-agent-mono.svg --name backup-agent \
    --mono "#1E2A30" --mono "#F1EEE8" --mono "#F2A93B" --png 512 --out-dir kit/symbol
python3 ~/.agents/skills/logo-design/scripts/export_variants.py \
    kit/icon/favicon-source.svg --name backup-agent --web-icons --out-dir kit/web
```

Il font sorgente è `tools/fonts/SpaceGrotesk-var.ttf` (OFL, copiato dal padre).

## Test eseguiti

- Render ispezionati a 512 px e a 32/16 px: il segno legge; a 16 px si usa lo
  small cut (M + tile ambra), distinto dalla favicon dell'app.
- Badge database verificato come cilindro (lid ellittico + archi), non "panino".
- Contrasto glifo ink su ambra ~7:1; mai cream su ambra (~1.7:1).
- `svg_audit.py` sui master; `preview.html` per scale/fondi/mono.
- Board `presentation.html` con mockup software (README, terminale, app-icon,
  favicon-tab, website, sticker).

## Note e limiti (onestà)

- **Marchio**: nessuna ricerca di anteriorità. Prima del lancio pubblico fare
  una ricerca trademark (banche dati + reverse image search).
- **Font**: Space Grotesk (OFL), outline costruiti, nessun `<text>` vivo nei file finali.
- Il glifo database sparisce sotto ~24 px: è voluto, per quello esiste lo small cut.
- I concept scartati (A/B/C iniziali, badge "panino", lettermark MBA) sono stati
  eliminati dopo l'approvazione della direzione D; i master vivono in `kit/`.
