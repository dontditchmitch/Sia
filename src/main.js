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
      ["Selected profile", status.profile],
      ["Hardware recommendation", status.recommendedProfile],
      ["Memory available now", formatBytes(status.availableMemoryBytes)],
      ["Conservative memory budget", formatBytes(status.safeMemoryBudgetBytes)],
      ["Logical processors", String(status.logicalProcessors)],
      ["Suggested CPU threads", `${status.suggestedCpuThreads} of ${status.logicalProcessors}`],
      ["CPU planning target", `${status.cpuLimitPercent}%`],
      ["Memory planning target", `${status.memoryLimitPercent}% of installed RAM`],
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
      ["Models", storage.models], ["Datasets", storage.datasets], ["Training plans", storage.training],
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
const chatModelSelect = document.querySelector("#chat-model-select");
const chatAdapterSelect = document.querySelector("#chat-adapter-select");
const loadChatModelButton = document.querySelector("#load-chat-model");
const unloadChatModelButton = document.querySelector("#unload-chat-model");
const chatModelStatus = document.querySelector("#chat-model-status");
const chatTranscript = document.querySelector("#chat-transcript");
const chatForm = document.querySelector("#chat-form");
const chatInput = document.querySelector("#chat-input");
const sendChatButton = document.querySelector("#send-chat-message");
const conversationSelect = document.querySelector("#conversation-select");
const newConversationButton = document.querySelector("#new-conversation");
const conversationNote = document.querySelector("#conversation-note");
const restoreContextToggle = document.querySelector("#restore-context");
const generationTokenLimit = document.querySelector("#generation-token-limit");
let currentConversationId = null;
let currentConversationModelId = null;
let importedModels = [];
let importedAdapters = [];

function addChatMessage(role, content) {
  const message = document.createElement("article");
  message.className = `chat-message ${role}`;
  const label = document.createElement("span");
  label.className = "chat-message-label";
  label.textContent = role === "user" ? "You" : "Sia";
  const body = document.createElement("p");
  body.textContent = content;
  message.append(label, body);
  chatTranscript.append(message);
  chatTranscript.scrollTop = chatTranscript.scrollHeight;
}

function updateChatAvailability(loaded) {
  chatInput.disabled = !loaded;
  sendChatButton.disabled = !loaded;
  unloadChatModelButton.disabled = !loaded;
  loadChatModelButton.disabled = loaded;
  chatModelSelect.disabled = loaded;
  chatAdapterSelect.disabled = loaded;
}

function populateChatModels(models) {
  chatModelSelect.replaceChildren();
  if (!models.length) {
    const option = document.createElement("option");
    option.value = "";
    option.textContent = "No imported models";
    chatModelSelect.append(option);
    loadChatModelButton.disabled = true;
    return;
  }
  for (const model of models) {
    const option = document.createElement("option");
    option.value = model.id;
    option.textContent = `${model.name} · ${model.architecture}`;
    chatModelSelect.append(option);
  }
  loadChatModelButton.disabled = false;
}

function populateChatAdapters(adapters) {
  importedAdapters = adapters;
  chatAdapterSelect.replaceChildren();
  const gguf = document.createElement("option");
  gguf.value = "";
  gguf.textContent = "Use selected GGUF model";
  chatAdapterSelect.append(gguf);
  for (const adapter of adapters) {
    const option = document.createElement("option");
    option.value = adapter.id;
    option.textContent = `${adapter.name} · ${adapter.architecture} · ${adapter.baseModelName}`;
    chatAdapterSelect.append(option);
  }
}

async function refreshTrainedAdapters() {
  try {
    const adapters = await invoke("list_trained_adapters");
    populateChatAdapters(adapters);
  } catch (error) {
    chatModelStatus.textContent = `Could not load trained adapters: ${String(error)}`;
  }
}

function renderModelList(models) {
  importedModels = models;
  populateChatModels(models);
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

loadChatModelButton?.addEventListener("click", async () => {
  const modelId = chatModelSelect.value;
  const adapterId = chatAdapterSelect.value;
  const adapter = adapterId ? importedAdapters.find(item => item.id === adapterId) : null;
  if (adapterId && !adapter) {
    chatModelStatus.textContent = "The selected trained adapter is no longer available. Refresh and select it again.";
    return;
  }
  if (!adapter && !modelId) return;
  loadChatModelButton.disabled = true;
  chatModelStatus.textContent = "Loading model into memory. This may take a while…";
  try {
    if (adapter) {
      if (currentConversationModelId && (currentConversationModelId !== adapter.baseModelId)) {
        throw new Error("The selected conversation belongs to a different base model. Create a new chat or choose a matching conversation.");
      }
      if (!currentConversationId) {
        const conversation = await invoke("create_hf_conversation", {
          baseModelId: adapter.baseModelId,
          adapterId: adapter.id,
        });
        await refreshConversations(conversation.id);
        await renderConversation(conversation);
      }
      const status = await invoke("load_hf_model", {
        baseModelId: adapter.baseModelId,
        adapterId: adapter.id,
        conversationId: currentConversationId,
        restoreContext: restoreContextToggle.checked,
        profile: profileSelect.value,
      });
      chatModelStatus.textContent = `Loaded ${status.modelName} · ${status.architecture} · ${status.backend}`;
      conversationNote.textContent = "Hugging Face base model and trained adapter are bound to this saved conversation.";
      updateChatAvailability(true);
    } else {
      if (currentConversationModelId && currentConversationModelId !== modelId) throw new Error("The selected conversation belongs to a different model. Create a new chat or choose a matching conversation.");
      if (!currentConversationId) {
        const model = importedModels.find(item => item.id === modelId);
        if (!model) throw new Error("The selected model is no longer in the local library.");
        await createConversationForModel(model.id, model.name);
      }
      const status = await invoke("load_model", {
        modelId,
        conversationId: currentConversationId,
        restoreContext: restoreContextToggle.checked,
      });
      const restored = status.restoredTurns ?? 0;
      const omitted = status.omittedTurns ?? 0;
      conversationNote.textContent = restoreContextToggle.checked
        ? `Restored ${restored} recent turns${omitted ? ` · ${omitted} older turns omitted by the context budget` : ""}.`
        : "Context restoration is off. The model starts with a fresh context.";
      chatModelStatus.textContent = `Loaded ${status.modelName} · ${status.architecture} · ${status.backend} · ${status.contextLength} context · ${restored} turns restored`;
      updateChatAvailability(true);
    }
  } catch (error) {
    chatModelStatus.textContent = `Could not load model: ${String(error)}`;
    loadChatModelButton.disabled = false;
  }
});
unloadChatModelButton?.addEventListener("click", async () => {
  unloadChatModelButton.disabled = true;
  try {
    await invoke("unload_model");
    chatModelStatus.textContent = "Model unloaded. Model memory has been released.";
    updateChatAvailability(false);
  } catch (error) {
    chatModelStatus.textContent = `Could not unload model: ${String(error)}`;
    unloadChatModelButton.disabled = false;
  }
});

chatForm?.addEventListener("submit", async (event) => {
  event.preventDefault();
  const message = chatInput.value.trim();
  if (!message || sendChatButton.disabled) return;
  chatInput.value = "";
  chatInput.disabled = true;
  sendChatButton.disabled = true;
  conversationSelect.disabled = true;
  newConversationButton.disabled = true;
  chatModelStatus.textContent = "Generating on the CPU…";
  const pending = document.createElement("p");
  pending.className = "muted chat-pending";
  pending.textContent = "Sia is thinking…";
  chatTranscript.append(pending);
  chatTranscript.scrollTop = chatTranscript.scrollHeight;
  try {
    if (!currentConversationId) throw new Error("Create or select a conversation before sending.");
    const maxNewTokens = Number(generationTokenLimit.value);
    if (!Number.isInteger(maxNewTokens) || maxNewTokens < 16 || maxNewTokens > 2048) {
      throw new Error("Maximum new tokens must be a whole number from 16 to 2,048.");
    }
    const response = await invoke("send_message", { conversationId: currentConversationId, message, maxNewTokens });
    pending.remove();
    addChatMessage("user", message);
    addChatMessage("assistant", response.text || "(The model returned an empty response.)");
    await refreshConversations();
    if (response.promptTokens != null && response.contextLength != null) {
      const usage = `${response.promptTokens.toLocaleString()} / ${response.contextLength.toLocaleString()} context tokens`;
      conversationNote.textContent = response.trimmedTurns
        ? `${usage} · automatically trimmed ${response.trimmedTurns} oldest saved turn${response.trimmedTurns === 1 ? "" : "s"} to fit.`
        : `${usage} · no saved turns trimmed.`;
      chatModelStatus.textContent = "Ready · Hugging Face CPU inference";
    } else {
      chatModelStatus.textContent = "Ready · CPU inference";
    }
  } catch (error) {
    pending.remove();
    chatInput.value = message;
    chatModelStatus.textContent = `Generation failed: ${String(error)}`;
  } finally {
    chatInput.disabled = false;
    sendChatButton.disabled = false;
    conversationSelect.disabled = false;
    newConversationButton.disabled = false;
    chatInput.focus();
  }
});

async function refreshChatStatus() {
  try {
    const status = await invoke("get_model_status");
    if (status.loaded) {
      chatModelStatus.textContent = `Loaded ${status.modelName} · ${status.architecture} · ${status.backend}`;
      updateChatAvailability(true);
    } else {
      updateChatAvailability(false);
    }
  } catch (error) {
    chatModelStatus.textContent = `Could not inspect inference status: ${String(error)}`;
  }
}

async function renderConversation(conversation) {
  currentConversationId = conversation.id;
  currentConversationModelId = conversation.modelId;
  conversationSelect.value = conversation.id;
  chatTranscript.replaceChildren();
  if (!conversation.messages.length) {
    const empty = document.createElement("p");
    empty.className = "muted chat-session-note";
    empty.textContent = "New conversation. Your messages and replies will be saved on this computer.";
    chatTranscript.append(empty);
  } else {
    for (const message of conversation.messages) addChatMessage(message.role, message.content);
  }
  const status = await invoke("get_model_status");
  if (status.loaded) {
    await invoke("unload_model");
    updateChatAvailability(false);
    chatModelStatus.textContent = "Model unloaded to prevent mixing conversation context. Load the selected conversation's model to continue.";
  }
  chatModelSelect.value = conversation.modelId;
  chatAdapterSelect.value = conversation.adapterId || "";
  conversationNote.textContent = "Saved transcript restored. Model context starts fresh when loaded; previous turns are not replayed.";
}

async function refreshConversations(selectId = currentConversationId) {
  try {
    const items = await invoke("list_conversations");
    conversationSelect.replaceChildren();
    const fresh = document.createElement("option");
    fresh.value = "";
    fresh.textContent = "Choose a saved conversation…";
    conversationSelect.append(fresh);
    for (const item of items) {
      const option = document.createElement("option");
      option.value = item.id;
      option.textContent = `${item.title} · ${item.modelName} · ${item.messageCount} messages`;
      conversationSelect.append(option);
    }
    const preferred = selectId && items.some(item => item.id === selectId) ? selectId : items[0]?.id;
    if (preferred) {
      conversationSelect.value = preferred;
      if (preferred !== currentConversationId) {
        const conversation = await invoke("get_conversation", { conversationId: preferred });
        await renderConversation(conversation);
      }
    }
  } catch (error) {
    conversationNote.textContent = `Could not load conversation history: ${String(error)}`;
  }
}

async function createConversationForModel(modelId, modelName) {
  if (!modelId || !modelName) throw new Error("Select an imported model first.");
  const conversation = await invoke("create_conversation", { modelId, modelName });
  await refreshConversations(conversation.id);
  await renderConversation(conversation);
  return conversation;
}

conversationSelect?.addEventListener("change", async () => {
  if (!conversationSelect.value) return;
  conversationSelect.disabled = true;
  try {
    const conversation = await invoke("get_conversation", { conversationId: conversationSelect.value });
    await renderConversation(conversation);
  } catch (error) {
    conversationNote.textContent = `Could not open conversation: ${String(error)}`;
  } finally {
    conversationSelect.disabled = false;
  }
});

newConversationButton?.addEventListener("click", async () => {
  newConversationButton.disabled = true;
  try {
    const adapter = importedAdapters.find(item => item.id === chatAdapterSelect.value);
    const model = importedModels.find(item => item.id === chatModelSelect.value);
    if (!adapter && !model) throw new Error("Select an imported GGUF model or a completed trained adapter first.");
    const status = await invoke("get_model_status");
    if (status.loaded) {
      await invoke("unload_model");
      updateChatAvailability(false);
    }
    if (adapter) {
      const conversation = await invoke("create_hf_conversation", {
        baseModelId: adapter.baseModelId,
        adapterId: adapter.id,
      });
      await refreshConversations(conversation.id);
      await renderConversation(conversation);
    } else {
      await createConversationForModel(model.id, model.name);
    }
    chatModelStatus.textContent = "New conversation ready. Load its model to begin.";
  } catch (error) {
    conversationNote.textContent = `Could not create conversation: ${String(error)}`;
  } finally {
    newConversationButton.disabled = false;
  }
});

void (async () => {
  await refreshModels();
  await refreshTrainedAdapters();
  await refreshConversations();
  await refreshChatStatus();
})();

const datasetPath = document.querySelector("#dataset-source-path");
const previewDatasetButton = document.querySelector("#preview-dataset");
const prepareDatasetButton = document.querySelector("#prepare-dataset");
const datasetPreview = document.querySelector("#dataset-preview");
const datasetList = document.querySelector("#dataset-list");
let datasetPreviewValid = false;
let datasetPreviewPath = "";

function renderDatasetList(items) {
  datasetList.replaceChildren();
  if (!items.length) {
    const empty = document.createElement("p");
    empty.className = "muted";
    empty.textContent = "No prepared datasets yet. Preview a JSON conversation export to begin.";
    datasetList.append(empty);
    return;
  }
  for (const item of items) {
    const card = document.createElement("article");
    card.className = "model-card";
    const heading = document.createElement("div");
    heading.className = "model-card-heading";
    const name = document.createElement("h3");
    name.textContent = item.sourceName;
    const badge = document.createElement("span");
    badge.className = "model-badge";
    badge.textContent = item.conversationCount + " conversations";
    heading.append(name, badge);
    const details = document.createElement("div");
    details.className = "model-details";
    for (const [label, value] of [
      ["Training messages", item.messageCount.toLocaleString()],
      ["Skipped messages", item.skippedMessages.toLocaleString()],
      ["Integrity", item.integrityValid ? "Verified" : "Warning"],
      ["Prepared size", formatBytes(item.preparedBytes)],
      ["Created", new Date(Number(item.createdAt)).toLocaleString()],
    ]) {
      const row = document.createElement("div");
      row.className = "hardware-row";
      const key = document.createElement("span");
      key.textContent = label;
      const detail = document.createElement("strong");
      detail.textContent = value;
      row.append(key, detail);
      details.append(row);
    }
    if (item.integrityMessage) {
      const warning = document.createElement("p");
      warning.className = "fit-warning small-note";
      warning.textContent = item.integrityMessage;
      details.append(warning);
    }
    const paths = document.createElement("p");
    paths.className = "muted small-note model-path";
    paths.textContent = "Prepared: " + item.preparedFile + "\nManifest: " + item.manifestFile;
    card.append(heading, details, paths);
    datasetList.append(card);
  }
}

async function refreshDatasets() {
  datasetList.textContent = "Reading prepared dataset manifests…";
  try {
    renderDatasetList(await invoke("list_datasets"));
  } catch (error) {
    datasetList.textContent = "Could not load prepared datasets: " + String(error);
  }
}

previewDatasetButton?.addEventListener("click", async () => {
  const sourcePath = datasetPath.value.trim();
  datasetPreviewValid = false;
  datasetPreviewPath = "";
  prepareDatasetButton.disabled = true;
  if (!sourcePath) {
    datasetPreview.textContent = "Enter the full path to a local JSON file.";
    return;
  }
  previewDatasetButton.disabled = true;
  datasetPreview.textContent = "Reading and validating the source file…";
  try {
    const result = await invoke("preview_dataset", { sourcePath });
    datasetPreview.replaceChildren();
    const heading = document.createElement("strong");
    heading.className = "fit-positive";
    heading.textContent = "Dataset is valid and ready to prepare";
    datasetPreview.append(heading);
    for (const [label, value] of [
      ["Source", result.sourceName],
      ["Source size", formatBytes(result.sourceBytes)],
      ["Conversations found", result.conversationCount.toLocaleString()],
      ["Usable conversations", result.acceptedConversations.toLocaleString()],
      ["Training messages", result.acceptedMessages.toLocaleString()],
      ["Skipped messages", result.skippedMessages.toLocaleString()],
    ]) {
      const row = document.createElement("div");
      row.className = "hardware-row";
      const key = document.createElement("span");
      key.textContent = label;
      const detail = document.createElement("strong");
      detail.textContent = value;
      row.append(key, detail);
      datasetPreview.append(row);
    }
    for (const warningText of result.warnings) {
      const warning = document.createElement("p");
      warning.className = "fit-warning small-note";
      warning.textContent = warningText;
      datasetPreview.append(warning);
    }
    datasetPreviewValid = true;
    datasetPreviewPath = sourcePath;
    prepareDatasetButton.disabled = false;
  } catch (error) {
    datasetPreview.textContent = "Dataset validation failed: " + String(error);
  } finally {
    previewDatasetButton.disabled = false;
  }
});

prepareDatasetButton?.addEventListener("click", async () => {
  const sourcePath = datasetPath.value.trim();
  if (!datasetPreviewValid || sourcePath !== datasetPreviewPath) {
    datasetPreview.textContent = "Preview the current source path again before preparing it.";
    prepareDatasetButton.disabled = true;
    return;
  }
  prepareDatasetButton.disabled = true;
  previewDatasetButton.disabled = true;
  datasetPreview.textContent = "Preserving the source and publishing prepared JSONL plus its manifest…";
  try {
    const result = await invoke("prepare_dataset", { sourcePath });
    datasetPreview.replaceChildren();
    const heading = document.createElement("strong");
    heading.className = "fit-positive";
    heading.textContent = "Dataset prepared successfully";
    datasetPreview.append(heading);
    const note = document.createElement("p");
    note.className = "muted small-note";
    note.textContent = result.record.conversationCount + " conversations · " + result.record.messageCount + " messages. Original source preserved. No model training occurred.";
    datasetPreview.append(note);
    const paths = document.createElement("p");
    paths.className = "muted small-note model-path";
    paths.textContent = "Prepared: " + result.record.preparedFile + "\nManifest: " + result.record.manifestFile;
    datasetPreview.append(paths);
    for (const warningText of result.warnings) {
      const warning = document.createElement("p");
      warning.className = "fit-warning small-note";
      warning.textContent = warningText;
      datasetPreview.append(warning);
    }
    datasetPreviewValid = false;
    datasetPreviewPath = "";
    await refreshDatasets();
    await refreshTrainingSources();
  } catch (error) {
    datasetPreview.textContent = "Dataset preparation failed: " + String(error);
    prepareDatasetButton.disabled = false;
  } finally {
    previewDatasetButton.disabled = false;
  }
});

document.querySelector("#refresh-datasets")?.addEventListener("click", refreshDatasets);
void refreshDatasets();


const trainingDatasetSelect = document.querySelector("#training-dataset");
const trainingModelSelect = document.querySelector("#training-model");
const trainingSequenceSelect = document.querySelector("#training-sequence");
const createTrainingPlanButton = document.querySelector("#create-training-plan");
const trainingPreflightStatus = document.querySelector("#training-preflight-status");
const trainingPlanList = document.querySelector("#training-plan-list");
let latestTrainingPlanId = "";

function fillTrainingSelect(select, items, emptyLabel, labelFor) {
  const previous = select.value;
  select.replaceChildren();
  const empty = document.createElement("option");
  empty.value = "";
  empty.textContent = emptyLabel;
  select.append(empty);
  for (const item of items) {
    const option = document.createElement("option");
    option.value = item.id;
    option.textContent = labelFor(item);
    select.append(option);
  }
  if (items.some(item => item.id === previous)) select.value = previous;
}

async function refreshTrainingSources() {
  try {
    const [datasets, models] = await Promise.all([
      invoke("list_datasets"),
      invoke("list_training_models"),
    ]);
    const verified = datasets.filter(item => item.integrityValid);
    fillTrainingSelect(
      trainingDatasetSelect,
      verified,
      verified.length ? "Choose a verified dataset" : "No verified datasets",
      item => `${item.sourceName} · ${item.conversationCount} conversations · ${item.messageCount} messages`,
    );
    fillTrainingSelect(
      trainingModelSelect,
      models,
      models.length ? "Choose a registered Hugging Face model" : "No registered training models",
      item => `${item.name} · ${item.architecture} · ${formatBytes(item.fileSizeBytes)}`,
    );
  } catch (error) {
    trainingPreflightStatus.textContent = "Could not load training inputs: " + String(error);
  }
}

function renderTrainingPlans(plans) {
  trainingPlanList.replaceChildren();
  if (!plans.length) {
    const empty = document.createElement("p");
    empty.className = "muted";
    empty.textContent = "No preflight plans saved yet.";
    trainingPlanList.append(empty);
    return;
  }
  for (const plan of plans) {
    const card = document.createElement("article");
    card.className = "model-card";
    const heading = document.createElement("div");
    heading.className = "model-card-heading";
    const name = document.createElement("h3");
    name.textContent = plan.modelName + " · " + plan.datasetName;
    const badge = document.createElement("span");
    badge.className = "model-badge";
    badge.textContent = plan.likelyToFit ? "Preflight ready" : "Resource blocked";
    heading.append(name, badge);
    const rows = [
      ["Status", plan.status.replaceAll("_", " ")],
      ["Dataset", `${plan.datasetConversations.toLocaleString()} conversations · ${plan.datasetMessages.toLocaleString()} messages`],
      ["Configuration", `${plan.config.epochs} epochs · batch ${plan.config.batchSize} · sequence ${plan.config.sequenceLength}`],
      ["Estimated memory", formatBytes(plan.estimatedMemoryBytes)],
      ["Safe budget", formatBytes(plan.safeMemoryBudgetBytes)],
      ["Checkpoint location", plan.checkpointDirectory],
      ["Training progress", plan.executionStarted ? plan.progressPercent + "%" : "Not started · 0%"],
      ["Created", new Date(Number(plan.createdAt)).toLocaleString()],
    ];
    const details = document.createElement("div");
    details.className = "model-details";
    for (const [label, value] of rows) {
      const row = document.createElement("div");
      row.className = "hardware-row";
      const key = document.createElement("span");
      key.textContent = label;
      const detail = document.createElement("strong");
      detail.textContent = value;
      row.append(key, detail);
      details.append(row);
    }
    const steps = document.createElement("ul");
    steps.className = "training-checklist";
    for (const step of plan.completedPreflightSteps) {
      const item = document.createElement("li");
      item.textContent = step;
      steps.append(item);
    }
    const warnings = document.createElement("div");
    warnings.className = "training-warnings";
    for (const warningText of plan.warnings) {
      const warning = document.createElement("p");
      warning.className = "fit-warning small-note";
      warning.textContent = warningText;
      warnings.append(warning);
    }
    card.append(heading, details, steps, warnings);
    trainingPlanList.append(card);
  }
}

async function refreshTrainingPlans() {
  trainingPlanList.textContent = "Reading saved training plans…";
  try {
    renderTrainingPlans(await invoke("list_training_plans"));
  } catch (error) {
    trainingPlanList.textContent = "Could not load training plans: " + String(error);
  }
}

createTrainingPlanButton?.addEventListener("click", async () => {
  const config = {
    datasetId: trainingDatasetSelect.value,
    modelId: trainingModelSelect.value,
    epochs: Number(document.querySelector("#training-epochs").value),
    batchSize: Number(document.querySelector("#training-batch").value),
    sequenceLength: Number(trainingSequenceSelect.value),
    learningRate: Number(document.querySelector("#training-learning-rate").value),
    checkpointEverySteps: 100, // Harpia checkpoints at epoch boundaries; this field is reserved.
  };
  if (!config.datasetId || !config.modelId) {
    trainingPreflightStatus.textContent = "Select both a verified prepared dataset and an imported base model.";
    return;
  }
  createTrainingPlanButton.disabled = true;
  trainingPreflightStatus.textContent = "1/4 · Verifying dataset and model files…";
  try {
    trainingPreflightStatus.textContent = "2/4 · Inspecting current memory budget and training configuration…";
    const plan = await invoke("create_training_plan", {
      profile: profileSelect.value,
      config,
    });
    latestTrainingPlanId = plan.id;
    document.querySelector("#start-training").disabled = !plan.likelyToFit;
    document.querySelector("#training-job-status").textContent = plan.likelyToFit ? "Plan is ready. Start CPU LoRA training when you are ready." : "Training is blocked by the current memory estimate.";
    trainingPreflightStatus.replaceChildren();
    const heading = document.createElement("strong");
    heading.className = plan.likelyToFit ? "fit-positive" : "fit-warning";
    heading.textContent = plan.likelyToFit
      ? "Preflight saved · estimated within current budget"
      : "Preflight saved · resource estimate blocks future training";
    trainingPreflightStatus.append(heading);
    for (const [label, value] of [
      ["Plan ID", plan.id],
      ["Estimated memory", formatBytes(plan.estimatedMemoryBytes)],
      ["Safe budget", formatBytes(plan.safeMemoryBudgetBytes)],
      ["Available memory", formatBytes(plan.availableMemoryBytes)],
      ["Checkpoint directory", plan.checkpointDirectory],
      ["Training progress", "0% · no training has started"],
    ]) {
      const row = document.createElement("div");
      row.className = "hardware-row";
      const key = document.createElement("span");
      key.textContent = label;
      const detail = document.createElement("strong");
      detail.textContent = value;
      row.append(key, detail);
      trainingPreflightStatus.append(row);
    }
    for (const step of plan.completedPreflightSteps) {
      const note = document.createElement("p");
      note.className = "fit-positive small-note";
      note.textContent = "✓ " + step;
      trainingPreflightStatus.append(note);
    }
    for (const warningText of plan.warnings) {
      const warning = document.createElement("p");
      warning.className = "fit-warning small-note";
      warning.textContent = warningText;
      trainingPreflightStatus.append(warning);
    }
    await refreshTrainingPlans();
  } catch (error) {
    trainingPreflightStatus.textContent = "Training preflight failed: " + String(error);
  } finally {
    createTrainingPlanButton.disabled = false;
  }
});


let activeTrainingJobId = "";
let trainingPollTimer = 0;

function renderTrainingJob(job) {
  const target = document.querySelector("#training-job-status");
  target.replaceChildren();
  const heading = document.createElement("strong");
  heading.textContent = `${job.status.toUpperCase()} · ${job.progressPercent}%`;
  target.append(heading);
  for (const [label, value] of [
    ["Epoch", `${job.epoch}/${job.epochs}`],
    ["Step", `${job.step}/${job.totalSteps}`],
    ["Latest loss", job.loss == null ? "—" : Number(job.loss).toFixed(5)],
    ["Adapter output", job.outputDirectory],
    ["Status", job.message],
  ]) {
    const row = document.createElement("div");
    row.className = "hardware-row";
    const key = document.createElement("span");
    key.textContent = label;
    const detail = document.createElement("strong");
    detail.textContent = value;
    row.append(key, detail);
    target.append(row);
  }
  const running = ["queued", "preparing", "running"].includes(job.status);
  document.querySelector("#cancel-training").disabled = !running;
  document.querySelector("#start-training").disabled = running || !latestTrainingPlanId;
  if (!running && trainingPollTimer) {
    window.clearInterval(trainingPollTimer);
    trainingPollTimer = 0;
    void refreshTrainingPlans();
    void refreshTrainedAdapters();
  }
}

async function pollTrainingJob() {
  if (!activeTrainingJobId) return;
  try {
    const job = await invoke("get_training_job", { jobId: activeTrainingJobId });
    renderTrainingJob(job);
  } catch (error) {
    document.querySelector("#training-job-status").textContent = "Could not read training job status: " + String(error);
    if (trainingPollTimer) window.clearInterval(trainingPollTimer);
    trainingPollTimer = 0;
  }
}

document.querySelector("#start-training")?.addEventListener("click", async () => {
  if (!latestTrainingPlanId) {
    document.querySelector("#training-job-status").textContent = "Create a training plan first.";
    return;
  }
  const button = document.querySelector("#start-training");
  button.disabled = true;
  document.querySelector("#training-job-status").textContent = "Starting CPU LoRA training…";
  try {
    const job = await invoke("start_training", { planId: latestTrainingPlanId });
    activeTrainingJobId = job.jobId;
    renderTrainingJob(job);
    if (trainingPollTimer) window.clearInterval(trainingPollTimer);
    trainingPollTimer = window.setInterval(pollTrainingJob, 1000);
    await pollTrainingJob();
  } catch (error) {
    button.disabled = false;
    document.querySelector("#training-job-status").textContent = "Could not start training: " + String(error);
  }
});

document.querySelector("#cancel-training")?.addEventListener("click", async () => {
  if (!activeTrainingJobId) return;
  const button = document.querySelector("#cancel-training");
  button.disabled = true;
  try {
    const job = await invoke("cancel_training", { jobId: activeTrainingJobId });
    renderTrainingJob(job);
  } catch (error) {
    document.querySelector("#training-job-status").textContent = "Could not request cancellation: " + String(error);
  }
});

document.querySelector("#refresh-training-plans")?.addEventListener("click", refreshTrainingPlans);
document.querySelector("#refresh-training-inputs")?.addEventListener("click", refreshTrainingSources);
void refreshTrainingSources();
void refreshTrainingPlans();


const inspectTrainingModelButton = document.querySelector("#inspect-training-model");
const trainingModelInspection = document.querySelector("#training-model-inspection");
inspectTrainingModelButton?.addEventListener("click", async () => {
  const path = document.querySelector("#training-model-directory").value.trim();
  if (!path) {
    trainingModelInspection.textContent = "Enter the full path to a Hugging Face model directory.";
    return;
  }
  inspectTrainingModelButton.disabled = true;
  trainingModelInspection.textContent = "Checking architecture, tokenizer files, safetensors weights, and available memory…";
  try {
    const result = await invoke("inspect_training_model", { path, profile: profileSelect.value });
    trainingModelInspection.replaceChildren();
    const heading = document.createElement("strong");
    heading.className = result.likelyToFit ? "fit-positive" : "fit-warning";
    heading.textContent = result.likelyToFit ? "Supported model · within estimated memory budget" : "Supported architecture · blocked by memory estimate";
    trainingModelInspection.append(heading);
    for (const [label, value] of [
      ["Architecture", result.modelType + (result.architectures.length ? " · " + result.architectures.join(", ") : "")],
      ["Safetensors shards", String(result.tensorFileCount)],
      ["Weight files", formatBytes(result.tensorBytes)],
      ["Tokenizer files", formatBytes(result.tokenizerBytes)],
      ["Estimated CPU training memory", formatBytes(result.estimatedTrainingMemoryBytes)],
      ["Safe memory budget", formatBytes(result.safeMemoryBudgetBytes)],
      ["Available memory", formatBytes(result.availableMemoryBytes)],
      ["Directory", result.path],
    ]) {
      const row = document.createElement("div");
      row.className = "hardware-row";
      const key = document.createElement("span");
      key.textContent = label;
      const detail = document.createElement("strong");
      detail.textContent = value;
      row.append(key, detail);
      trainingModelInspection.append(row);
    }
    for (const warningText of result.warnings) {
      const warning = document.createElement("p");
      warning.className = "muted small-note";
      warning.textContent = warningText;
      trainingModelInspection.append(warning);
    }
  } catch (error) {
    trainingModelInspection.textContent = "Training model inspection failed: " + String(error);
  } finally {
    inspectTrainingModelButton.disabled = false;
  }
});

const registerTrainingModelButton = document.querySelector("#register-training-model");
registerTrainingModelButton?.addEventListener("click", async () => {
  const path = document.querySelector("#training-model-directory").value.trim();
  if (!path) {
    trainingModelInspection.textContent = "Inspect a Hugging Face model directory before registering it.";
    return;
  }
  const name = window.prompt("Name this training model (optional):", "");
  if (name === null) return;
  registerTrainingModelButton.disabled = true;
  trainingModelInspection.textContent = "Revalidating model files and adding the directory to the local training library…";
  try {
    const record = await invoke("register_training_model", {
      path, name, profile: profileSelect.value,
    });
    trainingModelInspection.textContent = `Registered ${record.name} (${record.architecture}). Training plans will now validate this Hugging Face directory independently of GGUF chat models.`;
    await refreshTrainingSources();
    trainingModelSelect.value = record.id;
  } catch (error) {
    trainingModelInspection.textContent = "Could not register training model: " + String(error);
  } finally {
    registerTrainingModelButton.disabled = false;
  }
});

const previewTrainingDataButton = document.querySelector("#preview-training-data");
const trainingDataPreview = document.querySelector("#training-data-preview");
previewTrainingDataButton?.addEventListener("click", async () => {
  const datasetId = trainingDatasetSelect.value;
  const modelPath = document.querySelector("#training-model-directory").value.trim();
  const sequenceLength = Number(trainingSequenceSelect.value);
  if (!datasetId || !modelPath) {
    trainingDataPreview.textContent = "Choose a prepared dataset and enter a Hugging Face model directory first.";
    return;
  }
  previewTrainingDataButton.disabled = true;
  trainingDataPreview.textContent = "Loading the model tokenizer and chat template, then building assistant-only token masks…";
  try {
    const result = await invoke("preview_training_data", { datasetId, modelPath, sequenceLength });
    trainingDataPreview.replaceChildren();
    const heading = document.createElement("strong");
    heading.className = "fit-positive";
    heading.textContent = "Tokenization preview completed";
    trainingDataPreview.append(heading);
    for (const [label, value] of [
      ["Conversations", result.conversations.toLocaleString()],
      ["Training samples", result.tokenizedSamples.toLocaleString()],
      ["Assistant target tokens", result.trainableTokens.toLocaleString()],
      ["Total retained tokens", result.totalTokens.toLocaleString()],
      ["Truncated conversations", result.truncatedSamples.toLocaleString()],
      ["Skipped without targets", result.skippedWithoutTargets.toLocaleString()],
      ["Tokenizer vocabulary", result.tokenizerVocabSize.toLocaleString()],
      ["Chat template", result.templateSource],
      ["Sequence length", String(result.sequenceLength)],
    ]) {
      const row = document.createElement("div");
      row.className = "hardware-row";
      const key = document.createElement("span");
      key.textContent = label;
      const detail = document.createElement("strong");
      detail.textContent = value;
      row.append(key, detail);
      trainingDataPreview.append(row);
    }
    for (const warningText of result.warnings) {
      const note = document.createElement("p");
      note.className = "muted small-note";
      note.textContent = warningText;
      trainingDataPreview.append(note);
    }
  } catch (error) {
    trainingDataPreview.textContent = "Training-data tokenization preview failed: " + String(error);
  } finally {
    previewTrainingDataButton.disabled = false;
  }
});
