# Teams-Import: Plan und offene Fragen

Stand 2026-12-13. Entscheidung: Scrapling (Python-Scraper) wird nicht genutzt, siehe unten.

## Stand der Umsetzung (2026-12-13)
- Test im Graph Explorer mit dem Schulaccount: `GET /me/joinedTeams` gibt 200 mit 3 Teams, nachdem Alek `Team.ReadBasic.All` selbst zugestimmt hat. Nutzer-Zustimmung geht also im Tenant (zumindest für den Graph Explorer).
- Gebaut: `learnbro-core::teams` (`GraphClient`, nur GET, Whitelist `GraphRead`, `TeamsSource`), Quellenart `teams` (Migration 0011), CLI `learnbro teams list` und `learnbro import teams <team-id> --subject X`.
- Anmeldung vorerst über einen Zugriffstoken aus dem Graph Explorer in `LEARNBRO_GRAPH_TOKEN` (fish: `set -x LEARNBRO_GRAPH_TOKEN '<token>'`), gilt etwa eine Stunde, wird nicht gespeichert. Eigene Anmeldung (Device-Code) braucht eine App-Registrierung, das ist ungetestet.
- Nur gegen Mock-Server getestet. **Offen am echten Team:** ob `/groups/{team}/drive/items/root/children` funktioniert und ob dafür `Files.Read.All` im Graph Explorer zugestimmt werden kann.

## Warum kein Scrapling
- Python-Bibliothek, LearnBro ist reines Rust und lokal. Eine Python-Laufzeit plus Browser-Download wäre eine große Zusatzabhängigkeit.
- Die Hürde bei Teams ist Microsoft-Login mit evtl. MFA, kein Anti-Bot-Schutz. Passwörter in einem Scraper widersprechen den Sicherheitsregeln.
- Moodle läuft bereits über die offizielle API.

## Kandidat: Microsoft Graph (nur lesend)
Idee: Anmeldung mit dem eigenen Schulaccount (OAuth, delegierte Rechte, kein Passwort in LearnBro), dann Dateien der Teams lesen. Teams-Dateien liegen in SharePoint/OneDrive, also wären Dateizugriffe über Graph der Weg.

Belegt (https://learn.microsoft.com/graph/permissions-overview):
- Bei delegierten Rechten können Nutzer teils selbst zustimmen, teils nur Admins.
- Ob Nutzer zustimmen dürfen, hängt von den App-Zustimmungsrichtlinien des Schul-Tenants ab.

**Nicht geprüft / offen** (nicht raten, vor dem Bauen klären):
1. Ob der Schul-Tenant Nutzerzustimmung für eigene Apps erlaubt. Kann nur am echten Account getestet oder beim Schul-Admin erfragt werden.
2. Welche genauen Berechtigungsnamen und ob jeweils Admin-Zustimmung nötig ist (Files.Read, Sites.Read.All, Team.ReadBasic.All o. ä.): in https://learn.microsoft.com/graph/permissions-reference je Eintrag `AdminConsentRequired` nachlesen.
3. Welcher Anmeldeweg (Device-Code oder Loopback-Redirect) im Tenant erlaubt ist, und ob eine eigene App-Registrierung nötig ist (jeder Nutzer registriert dann selbst oder wir liefern eine Mehrmandanten-App).
4. Rust-Crate für OAuth (z. B. `oauth2`): Version und API vor Einsatz in der Doku prüfen.
5. Datenschutz/Schulregeln: Darf ein privates Tool mit dem Schulaccount auf Teams zugreifen? Beim Admin nachfragen.

## Vorschlag für die Umsetzung (falls 1 bis 3 positiv)
- Neues `MaterialSource` `TeamsSource` in `learnbro-core`, nur lesende Graph-Endpunkte, feste Whitelist wie bei `MoodleFunction`.
- Token als `Secret<T>`, Refresh-Token im Schlüsselbund, Host-Check nur `graph.microsoft.com` und die SharePoint-Downloadhosts.
- Mock-Server-Tests, keine echten Zugriffe in CI.
- CLI: `learnbro import teams <team> --subject X`.

## Fallback
Wenn der Tenant es verbietet: weiter manueller Import (`import file`), optional später Browser-Fallback (#8).

## Nächster Schritt für Alek
Einen kurzen Test klären: Lässt sich mit dem Schulaccount eine eigene App-Registrierung anlegen bzw. einer fremden App zustimmen? Ergebnis hier eintragen, dann entscheiden wir über den Bau.

## Kanäle als Fächer (2026-12-13)
In Aleks Klassenteam sind die Fächer Kanäle (z.B. „Deutsch - Kommunikation“, Lernfeld 1–9), einige davon in Teams ausgeblendet. `learnbro teams channels <team-id>` listet sie (`GET /teams/{id}/channels`, `Channel.ReadBasic.All`), `learnbro import teams <team-id> --channel "<Name>" --subject X` importiert nur den Dateiordner dieses Kanals samt Unterordnern (`GET /teams/{id}/channels/{id}/filesFolder`, `Files.Read.All`, Doku: https://learn.microsoft.com/graph/api/channel-get-filesfolder).
Grenze: Die Ordner werden über das Team-Laufwerk gelesen. Private oder geteilte Kanäle haben ein eigenes Laufwerk und sind damit ungetestet/vermutlich nicht abgedeckt.
