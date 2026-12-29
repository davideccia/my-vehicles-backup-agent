# Promemoria a cadenza temporale — lato server (schema v7)

> **Documento temporaneo.** Va **eliminato** a fine sviluppo della feature
> (dopo il rilascio 0.3.0 e dell'app 1.1.0). Prima di eliminarlo, riportare in
> `AGENTS.md` ciò che resta valido (schema `"7"`, meccanismo `row_check`).

Spec completa e decisioni (15-19): `my_vehicles_app/docs/time-reminders/README.md`.
Branch: `feat/time-reminders`.

## Cosa cambia

- **Wire schema** `"6"` → `"7"` (`src/config.rs`), nessuna compatibilità con la 6.
- **`vehicle_service_reminders`**: `every` (km) diventa nullable; nuovi campi nullable
  `interval_value` (int), `interval_unit` (`DAYS`/`MONTHS`/`YEARS`), `created_at`
  (epoch-day). Tutti `#[serde(default)]`, in output sempre emessi (anche `null`);
  `deny_unknown_fields` resta.
- **Migrazione** `20261229000006_add_interval_to_vehicle_service_reminders.sql`:
  ricostruisce la tabella (SQLite non toglie `NOT NULL` in place), copia le righe v6
  (`every` invariato, sempre km: il "or days" della 000005 era sbagliato), nuove colonne a
  `NULL`, ricrea i 2 indici. Nessun CHECK SQL.
- **Validazione** (`src/validation/specs.rs`): `TableSpec` ha `row_check: Option<RowCheck>`
  (`fn(&Row) -> Option<&'static str>`), eseguito dopo i controlli per campo; il chiamante
  antepone `data[{i}]: `. Solo i promemoria lo usano (`reminder_cadence_check`):
  1. coppia a metà → `"interval_value" and "interval_unit" must be both set or both null`
     (controllata per prima: una coppia incompleta non viene segnalata come cadenza mancante);
  2. nessuna cadenza → `"every" or "interval_value"/"interval_unit" is required`.
  "Presente" = presente e non `null`, come per i campi obbligatori. Nessun controllo sui
  valori (> 0, limiti per unità): li fa l'app.
- **Store** (`src/store/sqlite.rs`): insert a 7 colonne, `IntervalUnit` salvato per nome.
- **Rilascio**: `Cargo.toml` 0.3.0, `build.rs` con `rerun-if-changed=src/store/migrations`
  (copiato anche nel `Dockerfile`), README con istruzioni di aggiornamento.

## Test aggiunti

- `specs.rs`: solo km, solo tempo, entrambi, senza `created_at`, enum non valido, coppia a
  metà (entrambi i lati), priorità coppia > cadenza mancante, nessuna cadenza, ordine
  rispetto ai controlli per campo, indice della riga.
- `sqlite.rs`: round-trip solo km / tutte le unità / km + tempo; **migrazione da righe v6**
  (DB portato alla v6 con le sole migrazioni < 000006 tramite `Migrator::new`, poi la
  000006 reale: `every` preservato, resto `NULL`); indici ricreati.
- `handlers/backup.rs`: 400 per cadenza mancante.
- `tests/contract.rs` (`"7"` in chiaro): round-trip solo km (null in output), solo tempo,
  entrambi, tutte le unità, enum non valido, coppia a metà, nessuna cadenza senza scrittura,
  versione `"6"` rifiutata con 409.

Verificato: `cargo fmt --check`, `cargo clippy --all-targets --all-features --locked -D warnings`,
`cargo test --locked` (271 unit + 52 contract), `docker build` e smoke test del container
(ping v7, POST/GET di un promemoria solo a tempo).

## Da fare prima del rilascio (richiede l'ok dell'utente)

- Commit sul branch, merge su main.
- Release: commit `chore(release): 0.3.0 version` su main (avvia tag, release e immagine GHCR).
- Aggiornare `AGENTS.md` (oggi descrive ancora lo starter actix-web) ed eliminare questo file.
