# Roadmap — Dashboard web protetta da password

Stato: **Fasi 1–4 implementate e verificate** (2026-12-29). Restano Fase 5
(test completi) e Fase 6 (docs + verifica finale).
Decisioni prese con l'utente il 2026-12-29.

Obiettivo: una pagina raggiungibile dal browser, protetta da password, che mostra
per ogni tabella del database quanti elementi ci sono.

> **Regola ferrea — dashboard spenta senza password:** se `DASHBOARD_PASSWORD`
> è vuota o non impostata, la dashboard **non è attiva**: tutte e tre le route
> rispondono 404, niente form login e niente conteggi. Mai fail open.

## Decisioni già prese

- **HTML server-rendered**, generato dall'agent actix-web. Valutata e scartata
  l'opzione egui/WASM: bundle di alcuni MB, toolchain trunk/wasm32 in build e CI,
  UX password non nativa (canvas, niente autofill). Per 5 conteggi non serve.
- **Login con form + cookie firmato**: campo password, poi cookie HMAC-SHA256
  (HttpOnly, `SameSite=Lax`, `Path=/dashboard`, scadenza 7 giorni). Logout incluso.
- **Password da env `DASHBOARD_PASSWORD`**, separata da `API_KEY`: chi legge i
  conteggi non deve conoscere la chiave che può riscrivere/cancellare i backup
  via `POST /backup/*`. Unset/vuota → dashboard disabilitata (404), mai fail open.
- **Dati**: riuso dei 5 metodi `count_*` dello `Store` (gli stessi di
  `GET /dashboard/stats`). Nessuna logica dati nuova.
- **Contratto wire frozen intatto**: `/dashboard/stats`, `/backup/*` e i loro
  gate (`x-api-key`, `?version=6`) non si toccano. Le nuove route hanno solo
  l'host gate `ALLOWED_HOST`; il version gate è per l'API machine-to-machine.

## Route nuove

| Metodo | Path               | Comportamento                                                        |
| ------ | ------------------ | -------------------------------------------------------------------- |
| GET    | `/dashboard`       | Cookie valido → pagina conteggi; altrimenti → form login (200).      |
| POST   | `/dashboard/login` | Password corretta → 303 su `/dashboard` + cookie; errata → 401 con form + errore. |
| POST   | `/dashboard/logout`| Cookie scaduto + redirect su `/dashboard`.                            |

Con `DASHBOARD_PASSWORD` unset/vuota, tutte e tre rispondono 404.

## Fasi

Ogni fase si chiude sul suo criterio di completamento; si passa alla successiva
solo quando è soddisfatto.

### Fase 1 — Config e dipendenze

- `cargo add hmac@0.12 sha2@0.10` (RustCrypto, per il cookie firmato).
- `Config`: nuovo campo `dashboard_password` da `DASHBOARD_PASSWORD` (default
  vuoto), sullo stile di `api_key`. Aggiornare i letterali `Config { .. }` nei
  test: `src/middleware/api_key.rs`, `version.rs`, `allowed_host.rs`,
  `tests/contract.rs` (macro `spawn!` e `spawn_with_host!`).
- `.env.example`: blocco `DASHBOARD_PASSWORD` con la semantica fail-closed.

**Done quando:** `cargo check` e `cargo test` verdi, comportamento invariato.

### Fase 2 — Cookie di sessione

- Token: `{expiry_unix}.{hex HMAC-SHA256}` con chiave = password e messaggio =
  stringa dell'expiry. Verifica: parse, `expiry > now`, ricalcolo del MAC e
  confronto constant-time dell'intero token (`subtle`, già dipendenza).
  Password vuota → sempre invalido. Il confronto sull'intero token rende
  irrilevante la canonicalizzazione dell'expiry (es. zeri iniziali).
- Cookie `dashboard_session`: HttpOnly, `SameSite=Lax`, `Path=/dashboard`,
  `Max-Age` 7 giorni; logout con `Max-Age=0`.
- Niente flag `Secure`: TLS è terminato dal reverse proxy e il progetto supporta
  http in LAN (vedi README, Security). Scelta da documentare nel codice.
- Funzioni pure con `now` come parametro, per testare la scadenza senza clock.

**Done quando:** test unitari verdi su roundtrip, MAC manomesso, expiry
manomesso, scaduto, password errata, password unset, valore spazzatura.

### Fase 3 — Handler e wiring

- Nuovo `src/handlers/dashboard_ui.rs`: `index`, `login`, `logout`. I conteggi
  chiamano i 5 `count_*`; errore store → `ApiError::Internal` (500), come
  `dashboard::stats`. Form login via `web::Form` (serde già presente).
- `src/lib.rs`: `web::scope("/dashboard")` con `.wrap(from_fn(allowed_host))`,
  registrato **dopo** la resource `/dashboard/stats`: il router actix matcha in
  ordine di registrazione e lo scope è un prefisso — registrar-lo prima
  ombreggerebbe l'API JSON esistente. Aggiornare il commento con la tabella route.
- Nessun nuovo middleware: il cookie si valida nell'handler `index` (senza
  cookie valido si serve il form login, che è la UX corretta, non un 401 JSON).

**Done quando:** in `actix_web::test` il flusso login → cookie → conteggi
funziona e `/dashboard/stats` senza chiave resta 401 (suite contract verde).

**Fatto.** L'HTML servito è un placeholder minimale: le funzioni pure
`login_page` / `counts_page` in `src/handlers/dashboard_ui.rs` sono il punto
in cui la Fase 4 interviene, senza toccare la logica degli handler.

### Fase 4 — Design della pagina

- **Caricare la skill `ui-ux-pro-max` prima di disegnare la pagina.**
  Istruzione esplicita dell'utente: vale per chiunque implementi questa fase.
- Brand: famiglia **M-tornante**, kit e linee guida in `brand/README.md`;
  la pagina deve essere coerente col logo già usato nel README.
- HTML con CSS inline, responsive, light/dark via `prefers-color-scheme`.
  Form login: `type="password"`, `autocomplete="current-password"`, autofocus.
  Pagina conteggi: tabella con le 5 tabelle (nomi reali: `vehicles`,
  `vehicle_refuels`, `vehicle_service_types`, `vehicle_services`,
  `vehicle_service_reminders`), refresh e logout. Nessun asset esterno.
- Tutti i valori interpolati sono interi o stringhe statiche: niente input
  utente riflesso nell'HTML (la password non viene mai riecheggiata).

**Done quando:** le due pagine renderizzano correttamente su mobile e desktop,
senza dipendenze esterne, coerenti col brand.

**Fatto.** Verificato con Chrome via Playwright a 320, 390 e 1440 px, in chiaro
e scuro: nessun overflow orizzontale, albero a11y corretto (caption, column/row
header, label del campo password, errore inline con `aria-describedby`),
bottoni ≥ 44 px, `prefers-reduced-motion` rispettato, zero richieste esterne
(logo e favicon sono inline/data-URI). Contrasti misurati: testo ≥ 4.5:1,
bordi input ≥ 3:1 in entrambi i temi; ambra mai come testo su chiaro.
Screenshot in `docs/images/`, pubblicati nella sezione Dashboard del README.

### Fase 5 — Test completi

- Unit (mock `MockStore`/`Counts` già in `src/handlers/backup.rs`):
  password unset o vuota → 404 sulle 3 route; login errato → 401 senza cookie;
  cookie valido → pagina con i conteggi del mock; cookie invalido → form login;
  logout → cookie azzerato; errore store → 500; `/dashboard/stats` ancora
  protetto da chiave (convivenza scope/resource).
- La suite contract (`tests/contract.rs`) resta invariata e verde.

**Done quando:** `cargo test` tutto verde.

**Nota:** i casi elencati sono già coperti dai test in-file di
`src/handlers/dashboard_ui.rs` (12) e `src/session.rs` (24), aggiunti con le
Fasi 2–3. Alla suite contract è stato aggiunto solo il campo
`dashboard_password` nei letterali `Config` delle macro `spawn!`.

### Fase 6 — Docs e verifica finale

- README: sezione Dashboard, riga `DASHBOARD_PASSWORD` in entrambe le tabelle
  env (Configuration e Deployment), bullet in Features.
- `cargo fmt`
- `cargo clippy --all-targets --all-features --locked -- -D warnings`
- `cargo test`
- Commit solo a lavoro completato e verificato (regola dell'utente).

**Done quando:** fmt/clippy/test verdi e commit fatto.

## Fuori scope

- egui/WASM o altra SPA (valutata e scartata, vedi Decisioni).
- Account/multi-utente, registrazione, recupero password: una sola password condivisa.
- TLS nell'agent: resta al reverse proxy (README, Security).
- Rate limiting sul login e auto-refresh della pagina: eventuali evoluzioni future.

## Criterio di accettazione finale

Con `DASHBOARD_PASSWORD` impostata: dal browser si apre `/dashboard`, si inserisce
la password, si vedono i conteggi delle 5 tabelle, il logout torna al form.
Con password errata si resta sul form con errore. Con `DASHBOARD_PASSWORD` unset
**o vuota** la dashboard non è attiva: le route rispondono 404. L'API di backup
esistente si comporta esattamente come prima.