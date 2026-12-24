#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod conversations;
mod datasets;
mod hf_runtime;
mod inference;
mod model;
mod resource;
mod storage;
mod system;
mod training;

#[tauri::command]
fn inspect_system() -> system::SystemSnapshot {
    system::inspect()
}

#[tauri::command]
fn inspect_resources(profile: String) -> resource::ResourceStatus {
    resource::inspect(&profile)
}

#[tauri::command]
fn estimate_workload(
    profile: String,
    workload: String,
    model_size_gb: f64,
) -> Result<resource::WorkloadEstimate, String> {
    resource::estimate(&profile, &workload, model_size_gb)
}

fn main() {
    tauri::Builder::default()
        .manage(inference::InferenceState::default())
        .invoke_handler(tauri::generate_handler![
            inspect_system,
            inspect_resources,
            estimate_workload,
            storage::get_app_settings,
            storage::save_app_settings,
            storage::inspect_storage,
            model::list_models,
            model::import_model,
            inference::load_model,
            inference::load_hf_model,
            inference::send_message,
            inference::unload_model,
            inference::get_model_status,
            conversations::create_conversation,
            conversations::create_hf_conversation,
            conversations::list_conversations,
            conversations::get_conversation,
            datasets::preview_dataset,
            datasets::prepare_dataset,
            datasets::list_datasets,
            training::inspect_training_model,
            training::register_training_model,
            training::list_training_models,
            training::preview_training_data,
            training::create_training_plan,
            training::start_training,
            training::get_training_job,
            training::cancel_training,
            training::list_training_plans,
            training::list_trained_adapters
        ])
        .run(tauri::generate_context!())
        .expect("failed to run Sia desktop application");
}
