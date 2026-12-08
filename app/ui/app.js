// Nur Anzeige. Alle Daten kommen über Tauri-Befehle aus learnbro-core.
const { invoke } = window.__TAURI__.core;
const $ = (id) => document.getElementById(id);

function showError(e) {
  $("error").textContent = String(e);
  $("error").hidden = false;
}

async function init() {
  try {
    const info = await invoke("app_info");
    $("version").textContent = `v${info.app_version} · Schema ${info.schema_version}`;
    $("datadir").textContent = `Datenordner: ${info.data_dir}`;
    const subjects = await invoke("list_subjects");
    $("empty").hidden = subjects.length > 0;
    for (const s of subjects) {
      const li = document.createElement("li");
      li.textContent = s.name;
      $("subjects").append(li);
    }
  } catch (e) {
    showError(e);
  }
}

init();
