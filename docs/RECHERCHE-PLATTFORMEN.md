# Recherche: weitere Schulplattformen (#9)

Stand Dez. 2026. Ziel: Material auch aus anderen Quellen als Moodle holen. Grundsatz bleibt: jede Quelle ist ein `MaterialSource` hinter dem Trait, nur lesend, Token nur im Schlüsselbund, Host-Check beim Download.

**Was heute schon geht:** Jede Plattform, aus der man Dateien herunterladen kann, lässt sich über `import file <ordner>` bzw. in der App über „Material“ anbinden (Datei oder Ordner, Unterordner inklusive, Abgleich über Änderungsdatum und Hash). Das deckt Teams-Exporte, IServ-Downloads und Nextcloud-Ordner ab, ohne Anmeldung in LearnBro.

## Kandidaten (nur aus Dokumentationsseiten gelesen, nichts davon ausprobiert)

| Plattform | Möglicher Weg | Quelle | Offen |
|---|---|---|---|
| Nextcloud (z. B. Schul-Clouds) | WebDAV: Dateien lesen mit Benutzername und App-Passwort | [Nextcloud-Handbuch: Zugriff über WebDAV](https://docs.nextcloud.com/server/stable/user_manual/de/files/access_webdav.html) | Ein generischer WebDAV-`MaterialSource` würde auch andere Dienste abdecken. Ob die eigene Schule Nextcloud nutzt, ist offen. |
| itslearning | REST-API mit OAuth2 (`restapi/oauth2/token`) | [REST API reference](https://developer.itslearning.com/REST_API_reference_for_applications.html), [Token-Endpunkt](https://www.itslearning.com/restapi/help/Api/POST-restapi-oauth2-token) | Ob Schüler-Konten ohne Schul-Registrierung einer Anwendung Token bekommen, steht in den gelesenen Seiten nicht. Wahrscheinlich nein (wie bei Teams, siehe PR #63). |
| IServ | WebDAV laut Anleitungen einzelner Schulen | [IServ-Dokumentation (PDF)](https://iserv.de/downloads/doc/IServ-Dokumentation.pdf) | Genaue Adresse und Rechte pro Schule verschieden. |
| Microsoft Teams | Microsoft Graph | eigener Plan in PR #63 | braucht App-Registrierung durch die Schule |

## Noch nicht geprüft (aus dem Issue)
Für diese Plattformen fehlt eine Recherche. Bewusst nichts geraten, bis API, Login und Nutzungsbedingungen aus der Dokumentation oder von der Schule bestätigt sind.

| Plattform | Frage an die Schule / Dokumentation |
|---|---|
| WebUntis | Ist eine offizielle API für Schüler-Konten freigegeben? Es geht vor allem um Stundenplan und Vertretung, weniger um Lernmaterial. Wahrscheinlich nur für Termine nützlich. |
| schul.cloud | Gibt es eine öffentliche API? Ist Dateizugriff ohne die App erlaubt? Bis zur Klärung: Dateien exportieren und per Ordner-Import einlesen. |

## Checkliste pro Plattform (vor einer Entscheidung)
- API vorhanden, und für Schüler-Konten nutzbar?
- Login-Verfahren (App-Passwort, OAuth2, nur SSO)?
- Nutzungsbedingungen: automatisierter Zugriff erlaubt? Braucht es die Zustimmung des Schul-Admins?
- Entscheidung: eigener `MaterialSource`, Browser-Agent oder manueller Import. Reihenfolge: erst API, Browser-Agent nur, wenn die Bedingungen es erlauben, sonst Ordner-Import.

## Empfehlung
1. **Generischer WebDAV-Import** zuerst: ein Trait-Implementierer, der nur liest (PROPFIND/GET), Anmeldung mit App-Passwort im Schlüsselbund, Host-Check wie bei Moodle. Deckt Nextcloud und vermutlich IServ ab.
2. itslearning und Teams erst, wenn die Schule Zugang erlaubt; bis dahin der Ordner-Import.
3. Vor jeder neuen Quelle: den Zugang an der echten Instanz bestätigen lassen (wie bei Moodle), nicht nach Dokumentation raten.

## Offen
- Welche Plattformen nutzen Aleks Schule und Freunde tatsächlich (WebUntis, Teams, schul.cloud, weitere)?
- Teams: Zustimmung des Schul-Admins nötig, bis dahin Datei-Import.
- Gibt es dort WebDAV und wie lautet die Adresse?
