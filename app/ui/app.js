// Globales Tauri-Objekt (withGlobalTauri), kein Build-Schritt nötig.
const status = document.getElementById("status");
window.__TAURI__.core
  .invoke("app_info")
  .then((info) => { status.textContent = "learnbro-core " + info.core_version; })
  .catch(() => { status.textContent = "Kern nicht erreichbar"; });
