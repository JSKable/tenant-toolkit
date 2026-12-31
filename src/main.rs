// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audit;
mod auth;
mod commands;
mod arm;
mod billing;
mod breach;
mod breach_collect;
mod defender;
mod devices;
mod distlists;
mod intune;
mod exo;
mod apps;
mod graph;
mod groups;
mod insights;
mod intune_apps;
mod tenant;
mod updates;
mod exchange;
mod entra_audit;
mod entra_devices;
mod licensing;
mod mfa;
mod offboard;
mod exqueue;
mod msp;
mod tenants;
mod onboarding;
mod quarantine;
mod reports;
mod ca_switch;
mod respond;
mod security;
mod session;
mod signins;
mod spo;
mod state;
mod users;
mod vault;
mod xlsx;

fn main() {
    tauri::Builder::default()
        // Must be registered first: a second launch just brings the open window forward.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            use tauri::Manager;
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(state::AppState::default())
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::set_theme,
            commands::set_preferences,
            commands::set_report_logo,
            commands::get_report_logo,
            commands::open_saved,
            commands::default_client_id,
            commands::generate_password,
            commands::app_version,
            commands::list_domains,
            commands::list_users,
            insights::forwarding_report,
            insights::device_lifecycle_report,
            insights::storage_report,
            defender::defender_vulnerability_report,
            billing::billing_snapshot,
            breach_collect::breach_ready,
            breach_collect::breach_needs_browser,
            breach_collect::breach_approve,
            breach_collect::breach_report,
            breach_collect::breach_save_evidence,
            breach_collect::breach_report_many,
            respond::respond_state,
            respond::respond_verify,
            respond::respond_block,
            respond::respond_remove_role,
            respond::respond_workspaces,
            respond::respond_vault_logging,
            respond::respond_mark,
            respond::respond_elevate,
            ca_switch::ca_switch_check,
            ca_switch::ca_switch_create,
            ca_switch::ca_switch_on,
            ca_switch::ca_switch_undo,
            ca_switch::ca_switch_off,
            intune_apps::all_intune_apps,
            intune_apps::managed_play_status,
            intune_apps::managed_play_add,
            intune_apps::find_play_app,
            intune_apps::app_assign,
            intune_apps::app_unassign,
            intune_apps::app_install_status,
            intune_apps::create_security_group,
            intune_apps::add_devices_to_group,
            entra_devices::stale_entra_devices,
            entra_devices::entra_device_action,
            security::security_report,
            session::grant_graph_permission,
            xlsx::save_xlsx,
            xlsx::pick_folder,
            xlsx::save_xlsx_to,
            commands::search_users,
            commands::get_user_details,
            commands::search_groups,
            commands::bulk_add_to_group,
            commands::bulk_remove_from_group,
            commands::bulk_invite,
            commands::create_users,
            onboarding::search_roles,
            onboarding::role_template,
            exo::exchange_signed_in,
            exqueue::list_exchange_queue,
            exqueue::retry_exchange_jobs,
            exqueue::dismiss_exchange_jobs,
            msp::all_tenants_report,
            commands::save_text_file,
            commands::open_url,
            session::login,
            session::switch_profile,
            session::current_session,
            session::list_profiles,
            session::remove_profile,
            session::logout,
            session::cancel_login,
            session::read_audit,
            session::open_audit_folder,
            licensing::list_skus,
            licensing::set_user_licenses,
            licensing::bulk_licenses,
            users::set_account_enabled,
            users::reset_password,
            users::revoke_sessions,
            offboard::offboard_step,
            offboard::offboard_check,
            signins::get_sign_ins,
            signins::sign_in_health,
            signins::dismiss_user_risk,
            mfa::get_mfa,
            mfa::remove_mfa_method,
            mfa::reset_mfa,
            mfa::create_tap,
            mfa::set_phone_method,
            mfa::set_preferred_method,
            mfa::set_per_user_mfa,
            devices::search_devices,
            devices::user_devices,
            devices::get_device,
            devices::get_bitlocker_key,
            devices::get_laps_password,
            devices::device_action,
            devices::set_primary_user,
            users::update_user,
            users::rename_user,
            groups::group_add_member,
            groups::group_remove_member,
            groups::group_detail,
            groups::group_add_owner,
            groups::group_remove_owner,
            groups::device_groups,
            apps::user_app_assignments,
            apps::search_enterprise_apps,
            apps::assign_app,
            apps::remove_app_assignment,
            apps::intune_apps,
            apps::device_apps,
            tenant::tenant_overview,
            tenant::users_report,
            tenant::service_health,
            tenant::service_issue,
            tenant::list_deleted,
            tenant::restore_deleted,
            tenant::purge_deleted,
            tenant::list_autopilot,
            tenant::update_autopilot,
            tenant::delete_autopilot,
            updates::check_update,
            updates::install_update,
            exchange::message_trace,
            exchange::message_trace_detail,
            exchange::get_mailbox,
            exchange::mailbox_permissions,
            exchange::set_mailbox_permission,
            exchange::set_calendar_permission,
            exchange::inbox_rules,
            exchange::inbox_rule_action,
            exchange::set_forwarding,
            exchange::mailbox_storage_action,
            exchange::list_shared_mailboxes,
            exchange::create_shared_mailbox,
            exchange::get_auto_reply,
            exchange::set_auto_reply,
            exchange::set_mailbox_address,
            exchange::mailbox_setting,
            distlists::list_distribution_lists,
            distlists::distribution_list_detail,
            distlists::create_distribution_list,
            distlists::distribution_list_member,
            distlists::distribution_list_owner,
            distlists::set_distribution_list,
            distlists::delete_distribution_list,
            quarantine::search_quarantine,
            quarantine::quarantine_preview,
            quarantine::quarantine_action,
            quarantine::list_allow_block,
            quarantine::add_allow_block,
            quarantine::remove_allow_block,
            intune::intune_dashboard,
            reports::list_entra_apps,
            reports::app_access_report,
            reports::device_report,
            reports::compliance_checks_report,
            reports::cancel_report,
            intune::bulk_device_action,
            intune::intune_policies,
            intune::policy_device_statuses,
            intune::intune_scripts,
            intune::script_device_states,
            intune::run_remediation,
            entra_audit::search_directory_audit,
        ])
        .setup(|app| {
            // Finishes queued Exchange steps for new accounts, including ones left over from last time.
            exqueue::start(app.handle().clone());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Tenant Toolkit");
}
