# UI-Test ohne Tauri

Rendert die Oberfläche in Chromium mit Mock-Daten (`mock.js`, alles synthetisch)
und speichert Screenshots. Bricht mit Fehler ab, wenn die Konsole Fehler meldet.

```fish
mkdir -p /tmp/shots
set -x NODE_PATH (npm root -g)
node app/ui-tests/shot.mjs /tmp/shots
```
