import { invoke } from "@tauri-apps/api/core";

const buttons = document.querySelectorAll("[data-view]");
const views = document.querySelectorAll(".content");
const title = document.querySelector("#page-title");

buttons.forEach((button) => button.addEventListener("click", () => {
  const selected = button.dataset.view;
  buttons.forEach((item) => {
    const active = item === button;
    item.classList.toggle("active", active);
    if (active) item.setAttribute("aria-current", "page");
    else item.removeAttribute("aria-current");
  });
  views.forEach((view) => view.classList.toggle("hidden", view.id !== `view-${selected}`));
  title.textContent = selected.charAt(0).toUpperCase() + selected.slice(1);
}));

const profileSelect = document.querySelector("#resource-profile");
const refreshButton = document.querySelector("#refresh-resources");
const resourceStatus = document.querySelector("#resource-status");
const estimateButton = document.querySelector("#estimate-workload");
const estimateResult = document.querySelector("#estimate-result");
const storageStatus = document.querySelector("#storage-status");

function formatBytes(bytes) {
  if (!Number.isFinite(bytes) || bytes < 0) return "Unknown";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) { value /= 1024; unit += 1; }
  return `${value.toFixed(unit === 0 ? 0 : 2)} ${units[unit]}`;
}

async function refreshResources() {
  refreshButton.disabled = true;
  resourceStatus.textContent = "Refreshing system resource information…";
  try {
    const status = await invoke("inspect_resources", { profile: profileSelect.value });
    resourceStatus.replaceChildren();
    const lines = [
      [ "Selected profile", status.profile ],
      [ "Hardware recommendation", status.recommendedProfile ],
      [ "Memory available now", formatBytes(status.availableMemoryBytes) ],
      [ "Conservative memory budget", formatBytes(status.safeMemoryBudgetBytes) ],
      [ "Logical processors", String(status.logicalProcessors) ],
      [ "Suggested CPU threads", `${status.suggestedCpuThreads} of ${status.logicalProcessors}` ],
      [ "CPU planning target", `${status.cpuLimitPercent}%` ],
      [ "Memory planning target", `${status.memoryLimitPercent}% of installed RAM` ],
    ];
    for (const [label, value] of lines) {
      const row = document.createElement("div");
      row.className = "hardware-row";
      const name = document.createElement("span");
      name.textContent = label;
      const detail = document.createElement("strong");
      detail.textContent = value;
      row.append(name, detail);
      resourceStatus.append(row);
    }
    const note = document.createElement("p");
    note.className = "muted small-note";
    note.textContent = status.guidance;
    resourceStatus.append(note);
  } catch (error) {
    resourceStatus.textContent = `Resource inspection failed: ${String(error)}`;
  } finally {
    refreshButton.disabled = false;
  }
}

refreshButton?.addEventListener("click", refreshResources);

async function persistSettings() {
  try {
    await invoke("save_app_settings", { settings: { schemaVersion: 1, resourceProfile: profileSelect.value } });
  } catch (error) {
    resourceStatus.textContent = `Could not save settings: ${String(error)}`;
  }
}

profileSelect?.addEventListener("change", async () => {
  await persistSettings();
  await refreshResources();
});

async function loadLocalState() {
  try {
    const settings = await invoke("get_app_settings");
    if (["efficiency", "balanced", "performance"].includes(settings.resourceProfile)) {
      profileSelect.value = settings.resourceProfile;
    }
  } catch (error) {
    resourceStatus.textContent = `Could not load saved settings: ${String(error)}`;
  }
  try {
    const storage = await invoke("inspect_storage");
    storageStatus.replaceChildren();
    const entries = [
      ["Application data", storage.root], ["Settings", storage.settings],
      ["Models", storage.models], ["Datasets", storage.datasets],
      ["Conversations", storage.conversations], ["Checkpoints", storage.checkpoints],
      ["Logs", storage.logs], ["Backups", storage.backups],
    ];
    for (const [label, value] of entries) {
      const row = document.createElement("div");
      row.className = "hardware-row";
      const name = document.createElement("span");
      name.textContent = label;
      const detail = document.createElement("strong");
      detail.textContent = value;
      detail.title = value;
      row.append(name, detail);
      storageStatus.append(row);
    }
    if (storage.warning) {
      const warning = document.createElement("p");
      warning.className = "fit-warning small-note";
      warning.textContent = storage.warning;
      storageStatus.append(warning);
    }
  } catch (error) {
    storageStatus.textContent = `Could not inspect local storage: ${String(error)}`;
  }
}

void loadLocalState();

estimateButton?.addEventListener("click", async () => {
  estimateButton.disabled = true;
  estimateResult.textContent = "Calculating a conservative estimate…";
  try {
    const modelSize = Number(document.querySelector("#model-size").value);
    const result = await invoke("estimate_workload", {
      profile: profileSelect.value,
      workload: document.querySelector("#workload-type").value,
      modelSizeGb: modelSize,
    });
    estimateResult.replaceChildren();
    const heading = document.createElement("strong");
    heading.className = result.likelyToFit ? "fit-positive" : "fit-warning";
    heading.textContent = result.likelyToFit ? "Within estimated budget" : "Exceeds estimated budget";
    estimateResult.append(heading);
    const rows = [
      ["Estimated memory", formatBytes(result.estimatedMemoryBytes)],
      ["Safe budget", formatBytes(result.safeMemoryBudgetBytes)],
      ["Available memory now", formatBytes(result.availableMemoryBytes)],
    ];
    for (const [label, value] of rows) {
      const row = document.createElement("div");
      row.className = "hardware-row";
      const name = document.createElement("span");
      name.textContent = label;
      const detail = document.createElement("strong");
      detail.textContent = value;
      row.append(name, detail);
      estimateResult.append(row);
    }
    const assumptions = document.createElement("p");
    assumptions.className = "muted small-note";
    assumptions.textContent = result.assumptions;
    const guidance = document.createElement("p");
    guidance.className = "muted small-note";
    guidance.textContent = result.guidance;
    estimateResult.append(assumptions, guidance);
  } catch (error) {
    estimateResult.textContent = `Could not estimate workload: ${String(error)}`;
  } finally {
    estimateButton.disabled = false;
  }
});


const modelList = document.querySelector("#model-list");
const modelImportButton = document.querySelector("#import-model");
const modelRefreshButton = document.querySelector("#refresh-models");
const modelImportStatus = document.querySelector("#model-import-status");

function renderModelList(models) {
  modelList.replaceChildren();
  if (!models.length) {
    const empty = document.createElement("p");
    empty.className = "muted";
    empty.textContent = "No models imported yet. Import a local GGUF v2/v3 file to begin.";
    modelList.append(empty);
    return;
  }
  for (const model of models) {
    const card = document.createElement("article");
    card.className = "model-card";
    const heading = document.createElement("div");
    heading.className = "model-card-heading";
    const name = document.createElement("h3");
    name.textContent = model.name;
    const badge = document.createElement("span");
    badge.className = "model-badge";
    badge.textContent = model.architecture;
    heading.append(name, badge);
    const details = document.createElement("div");
    details.className = "model-details";
    const values = [
      ["File size", formatBytes(model.fileSizeBytes)],
      ["Parameters", model.parameterCount ? model.parameterCount.toLocaleString() : "Not provided"],
      ["GGUF file type", model.fileType === null ? "Not provided" : String(model.fileType)],
      ["Imported", new Date(Number(model.importedAt)).toLocaleString()],
    ];
    for (const [label, value] of values) {
      const row = document.createElement("div");
      row.className = "hardware-row";
      const key = document.createElement("span");
      key.textContent = label;
      const detail = document.createElement("strong");
      detail.textContent = value;
      row.append(key, detail);
      details.append(row);
    }
    const location = document.createElement("p");
    location.className = "muted small-note model-path";
    location.textContent = model.path;
    location.title = model.path;
    card.append(heading, details, location);
    modelList.append(card);
  }
}

async function refreshModels() {
  modelRefreshButton.disabled = true;
  modelList.textContent = "Reading local model registry…";
  try {
    const models = await invoke("list_models");
    renderModelList(models);
  } catch (error) {
    modelList.textContent = `Could not load local models: ${String(error)}`;
  } finally {
    modelRefreshButton.disabled = false;
  }
}

modelRefreshButton?.addEventListener("click", refreshModels);

modelImportButton?.addEventListener("click", async () => {
  const sourcePath = document.querySelector("#model-source-path").value.trim();
  const displayName = document.querySelector("#model-display-name").value.trim();
  if (!sourcePath) {
    modelImportStatus.textContent = "Enter the full path to a local .gguf file.";
    return;
  }
  modelImportButton.disabled = true;
  modelImportStatus.textContent = "Validating GGUF metadata and copying the model into local storage…";
  try {
    const model = await invoke("import_model", {
      sourcePath,
      displayName: displayName || null,
    });
    modelImportStatus.textContent = `Imported “${model.name}” (${formatBytes(model.fileSizeBytes)}). The source file was left unchanged.`;
    document.querySelector("#model-source-path").value = "";
    document.querySelector("#model-display-name").value = "";
    await refreshModels();
  } catch (error) {
    modelImportStatus.textContent = `Model import failed: ${String(error)}`;
  } finally {
    modelImportButton.disabled = false;
  }
});

void refreshModels();
