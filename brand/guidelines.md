# Linee guida d'uso — My Vehicles Backup Agent (M + badge database)

## Il segno
La **M-tornante** dell'app My Vehicles, intatta, con un **badge database** in
basso a destra: tile ambra arrotondato + cilindro database ink (lid ellittico +
archi di separazione, terminali tondi). Il badge dice "backup dei dati" senza
ridisegnare il segno padre. Palette e costruzione sono quelle della famiglia
(ink `#1E2A30`, cream `#F1EEE8`, amber `#F2A93B`; tratteggi = fori veri).

## Clear space
Spazio libero attorno al segno = **¼ dell'altezza del simbolo**. Nessun altro
elemento dentro quest'area (il badge fa parte del segno, non è clear space).

## Dimensioni minime
- Simbolo con glifo database: **24 px** / 8 mm.
- Small cut (M piena + tile ambra pieno, senza glifo, `backup-agent-small-*.svg`): **16 px**.
- Lockup orizzontale: altezza minima **24 px**.
- Lockup stacked: altezza minima **48 px**.
- Sotto i 24 px usare solo lo small cut; sotto i 16 px solo tile + M.

## Versioni e fondi approvati
| Fondo | Segno |
|---|---|
| Cream / bianco / chiaro | `backup-agent-ink.svg` (M ink, tile ambra, glifo ink) |
| Ink / scuro / nero | `backup-agent-reversed.svg` (M cream, tile ambra, glifo ink) |
| Tile ambra | M ink + glifo ink (badge tile si fonde: usare solo M) |
| Icona app / favicon | cream M + badge ambra su tile ink (`kit/icon/`, `kit/web/`) |
| Un colore | `backup-agent-black/white/mono-*.svg` = M + tile silhouette (small cut) |

Il glifo database è **sempre ink** sul tile ambra (~7:1). Mai cream su ambra
(~1.7:1): illeggibile. Il glifo è monoline (stroke con terminali tondi): variante
stroke-based documentata; per taglio/ricamo o sotto i 24 px usare lo small cut.

## Tipografia
- Lockup: **Space Grotesk Medium** (peso 500), convertito in tracciati (`kit/lockups/`).
  Font **OFL**, libero per loghi.

## Lockup
- Orizzontale: simbolo + "My Vehicles Backup Agent" su una riga (`lockup-horizontal-*`).
- Stacked: simbolo sopra, nome su due righe centrato (`lockup-stacked-*`).
- Non ricostruire i lockup a mano: usare i file forniti (rapporti bloccati).

## Misuse (da non fare)
- Niente gradienti, ombre, glow, bevel, outline aggiunti.
- Niente colori fuori palette; niente rotazioni o stiramenti.
- Non ridisegnare i tratteggi della M come linee bianche sopra (sono fori).
- Non aggiungere tratteggi allo small cut; non usare lo small cut come segno grande.
- Non mettere il nome per esteso dentro l'icona app / favicon (solo M + badge).
- Non bakedare angoli/ombre nell'icona Play/Apple: li applica store/OS.
- Non usare il glifo cream su tile ambra (contrasto insufficiente).
- Non separare il badge dalla M né riposizionarlo: la composizione è bloccata.

## File principali
Vedi `README.md` per la mappa completa del kit e come riprodurlo.
