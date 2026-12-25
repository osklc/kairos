use active_win_pos_rs::get_active_window;
use battery::{units::power::watt, Manager as BatteryManager};
use nvml_wrapper::Nvml;
use rusqlite::{params, Connection, Result as SqlResult};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use chrono::{Utc, Local, TimeZone, Timelike};
use sysinfo::{CpuRefreshKind, RefreshKind, System};
use tauri::{Emitter, Manager};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_notification::NotificationExt;
use std::fs;
use std::env;
use regex::Regex;

#[cfg(target_os = "windows")]
use wmi::{COMLibrary, WMIConnection};

#[derive(Clone, Serialize)]
struct ActiveWindowPayload {
    title: String,
    app_name: String,
    category: String,
}

#[derive(Serialize)]
struct TodaySummary {
    total_screen_time_seconds: i64,
    productive_time_seconds: i64,
    distracting_time_seconds: i64,
    break_count: i64,
    longest_session_seconds: i64,
}

#[derive(Clone, Serialize)]
struct AskCategoryPayload {
    app_name: String,
}

#[derive(Serialize)]
struct DailyStat {
    day: String,
    total_seconds: i64,
}

struct CurrentSession {
    app_name: String,
    start_time: i64,
    last_title: String,
    last_title_change: i64,
    short_view_count: u32,
    is_youtube: bool,
    category_override: Option<String>,
    needs_review: bool,
    db_id: Option<i64>,
    override_written: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum PowerSmoothingMode {
    Eco,
    Balanced,
    Performance,
}

impl PowerSmoothingMode {
    fn window_seconds(self) -> u64 {
        match self {
            PowerSmoothingMode::Eco => 15 * 60,
            PowerSmoothingMode::Balanced => 5 * 60,
            PowerSmoothingMode::Performance => 60,
        }
    }

    fn label(self) -> &'static str {
        match self {
            PowerSmoothingMode::Eco => "eco",
            PowerSmoothingMode::Balanced => "balanced",
            PowerSmoothingMode::Performance => "performance",
        }
    }
}

#[derive(Clone)]
struct PowerMonitorState {
    smoothing_mode: Arc<Mutex<PowerSmoothingMode>>,
}

#[derive(Clone)]
struct PowerSample {
    ts: i64,
    watts: f64,
}

#[derive(Clone, Serialize)]
struct PowerUsagePayload {
    timestamp: i64,
    avg_watts: f64,
    instant_watts: f64,
    sample_interval_seconds: u64,
    averaging_window_seconds: u64,
    sample_count: usize,
    source: String,
    device_type: String,
    cpu_model: String,
    gpu_model: String,
    smoothing_mode: String,
}

#[cfg(target_os = "windows")]
fn detect_amd_gpu() -> Option<String> {
    use serde::Deserialize;
    
    #[derive(Deserialize, Debug, Clone)]
    #[serde(rename_all = "PascalCase")]
    #[allow(dead_code)]
    struct VideoController {
        name: String,
        adapter_compatibility: Option<String>,
    }

    let result = (|| -> Result<Option<String>, Box<dyn std::error::Error>> {
        let com_lib = COMLibrary::new()?;
        let wmi_conn = WMIConnection::new(com_lib)?;

        // Query video controllers with compatibility info to distinguish discrete vs integrated
        let results: Vec<VideoController> = wmi_conn
            .raw_query("SELECT Name, AdapterCompatibility FROM Win32_VideoController")?;

        // First pass: prefer discrete AMD/Radeon GPUs (filter out integrated)
        let mut fallback: Option<String> = None;
        for result in &results {
            let name = result.name.trim();
            if name.is_empty() || name.contains("Microsoft") || name.contains("Virtual") {
                continue;
            }
            if name.contains("AMD") || name.contains("Radeon") || name.contains("ATI") {
                // Prefer discrete: names containing "RX", "Vega", "VII", "XT" are typically discrete
                let is_discrete = name.contains("RX") || name.contains("Vega") 
                    || name.contains("VII") || name.contains("XT") || name.contains("PRO");
                if is_discrete {
                    return Ok(Some(name.to_string()));
                }
                if fallback.is_none() {
                    fallback = Some(name.to_string());
                }
            }
        }

        Ok(fallback)
    })();

    result.ok().flatten()
}

/// Read AMD GPU power via ADL2 (scans all sensor slots for any live power reading).
#[cfg(target_os = "windows")]
#[allow(dead_code)]
fn read_amd_gpu_power_adl() -> Option<f64> {
    use libloading::Library;
    use std::ffi::c_void;

    const MAX_SENSORS: usize = 256;

    #[repr(C)]
    struct ADLPMLogDataOutput {
        i_version:             i32,
        ul_active_sample_rate: u32,
        ul_last_updated:       i64,
        ul_values:             [[u32; 2]; MAX_SENSORS],
        ul_num_valid_samples:  u32,
    }

    unsafe extern "C" fn adl_malloc(size: i32) -> *mut c_void {
        if size <= 0 {
            return std::ptr::null_mut();
        }
        let Some(layout) = std::alloc::Layout::from_size_align(size as usize, 8).ok() else {
            return std::ptr::null_mut();
        };
        std::alloc::alloc(layout) as *mut c_void
    }

    unsafe {
        let lib = Library::new("atiadlxx.dll")
            .or_else(|_| Library::new("atiadlxy.dll"))
            .ok()?;

        type CreateFn       = unsafe extern "C" fn(*const c_void, i32, *mut *mut c_void) -> i32;
        type AdapterCountFn = unsafe extern "C" fn(*mut c_void, *mut i32) -> i32;
        type PMLogGetFn     = unsafe extern "C" fn(*mut c_void, i32, *mut ADLPMLogDataOutput) -> i32;
        type DestroyFn      = unsafe extern "C" fn(*mut c_void) -> i32;

        let create    = lib.get::<CreateFn>(b"ADL2_Main_Control_Create").ok()?;
        let get_count = lib.get::<AdapterCountFn>(b"ADL2_Adapter_NumberOfAdapters_Get").ok()?;
        let pmlog_get = lib.get::<PMLogGetFn>(b"ADL2_New_QueryPMLogData_Get").ok()?;
        let destroy   = lib.get::<DestroyFn>(b"ADL2_Main_Control_Destroy").ok()?;

        let mut context: *mut c_void = std::ptr::null_mut();
        if create(adl_malloc as *const c_void, 1, &mut context) != 0 { return None; }

        let mut adapter_count = 0i32;
        if get_count(context, &mut adapter_count) != 0 || adapter_count == 0 {
            destroy(context);
            return None;
        }

        // Scan ALL adapters and track the best candidate for each named power sensor.
        let mut socket_power: Option<f64> = None;   // sensor 16 — preferred (total socket)
        let mut board_power:  Option<f64> = None;   // sensor 44 — preferred (total board)
        let mut gfx_power:    Option<f64> = None;   // sensor 26 — GPU core only (fallback)

        for idx in 0..adapter_count {
            let mut data: ADLPMLogDataOutput = std::mem::zeroed();
            if pmlog_get(context, idx, &mut data) != 0 { continue; }

            // Named power sensors
            let [v16, _] = data.ul_values[16];
            let [v26, _] = data.ul_values[26];
            let [v44, _] = data.ul_values[44];

            if (5..=600).contains(&v16) { socket_power = Some(v16 as f64); }
            if (5..=600).contains(&v44) { board_power  = Some(v44 as f64); }
            if (5..=600).contains(&v26) { gfx_power    = Some(v26 as f64); }
        }

        destroy(context);

        // Priority: TotalBoardPower > SocketPower > GfxPower × calibration
        if let Some(w) = board_power { return Some(w); }
        if let Some(w) = socket_power { return Some(w); }
        if let Some(w) = gfx_power {
            // GfxPower (sensor 26) = shader core only, ~45-50% of total board power on RDNA2.
            // Apply 2.0× calibration to approximate total GPU package power.
            // Observed: GfxPower ≈ 52W when Radeon Software shows 120W → ratio ≈ 2.3×
            return Some((w * 2.0).min(600.0));
        }

        None
    }
}



/// Try AMD GPU power via WMI (fallback when ADL unavailable).
#[cfg(target_os = "windows")]
fn read_amd_gpu_power_wmi() -> Option<f64> {
    use serde::Deserialize;
    use std::collections::HashMap;

    // Strategy A: LibreHardwareMonitor / OpenHardwareMonitor WMI namespace
    let lhm_result = (|| -> Result<Option<f64>, Box<dyn std::error::Error>> {
        let com_lib = COMLibrary::new()?;
        let mon_conn = WMIConnection::with_namespace_path("root\\LibreHardwareMonitor", com_lib)
            .or_else(|_| WMIConnection::with_namespace_path("root\\OpenHardwareMonitor", COMLibrary::new()?))?;

        #[derive(Deserialize)]
        struct HwSensor {
            #[serde(rename = "Identifier")]
            identifier: String,
            #[serde(rename = "Value")]
            value: f64,
        }

        let sensors: Vec<HwSensor> = mon_conn
            .raw_query("SELECT Identifier, Value FROM Sensor WHERE SensorType='Power'")
            .unwrap_or_default();

        let gpu_power: f64 = sensors.iter()
            .filter(|s| s.identifier.to_lowercase().contains("gpu"))
            .map(|s| s.value)
            .sum();

        Ok(if gpu_power > 0.0 { Some(gpu_power) } else { None })
    })();

    if let Ok(Some(w)) = lhm_result {
        return Some(w);
    }

    // Strategy B: WMI GPU Engine utilization counters
    // Fix: group by unique engine (LUID+engine#), SUM per-process utilizations per engine,
    // then sum across all active engines. This avoids the bug of averaging 394 rows
    // (most 0%) which always gives 0.0%.
    let wmi_result = (|| -> Result<Option<f64>, Box<dyn std::error::Error>> {
        let com_lib = COMLibrary::new()?;
        let wmi_conn = WMIConnection::new(com_lib)?;

        let rows: Vec<HashMap<String, serde_json::Value>> = wmi_conn
            .raw_query("SELECT * FROM Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine")
            .unwrap_or_default();

        if rows.is_empty() { return Ok(None); }

        let util_keys = ["UtilizationPercentage", "PercentUsage", "Utilization"];

        // Sum utilization per unique engine (luid + engine_number)
        // Row name format: pid_XXX_luid_A_B_phys_0_eng_N_engtype_TYPE
        let mut engine_sums: HashMap<String, f64> = HashMap::new();

        for row in &rows {
            let name = row.get("Name").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
            if !name.contains("3d") && !name.contains("compute") && !name.contains("copy") { continue; }

            // Build unique engine key from LUID + engine number
            let engine_key = {
                let parts: Vec<&str> = name.split('_').collect();
                let luid_pos  = parts.iter().position(|&p| p == "luid");
                let eng_pos   = parts.iter().position(|&p| p == "eng");
                match (luid_pos, eng_pos) {
                    (Some(l), Some(e)) => format!("{}_{}_{}",
                        parts.get(l+1).unwrap_or(&"?"),
                        parts.get(l+2).unwrap_or(&"?"),
                        parts.get(e+1).unwrap_or(&"?"),
                    ),
                    _ => name.clone(),
                }
            };

            for key in &util_keys {
                if let Some(u) = row.get(*key).and_then(|v| v.as_f64()) {
                    *engine_sums.entry(engine_key.clone()).or_insert(0.0) += u;
                    break;
                }
            }
        }

        if engine_sums.is_empty() { return Ok(None); }

        let total_util: f64 = engine_sums.values()
            .map(|&v| v.min(100.0))
            .sum::<f64>()
            .min(200.0);

        // Normalize to 0-100% (max realistic sum ~150% for heavy workloads)
        let normalized = (total_util / 150.0 * 100.0).min(100.0);

        // RX 6700 XT TDP ~230W; scale: idle=10W, full load=220W
        let watts = 10.0 + (normalized / 100.0) * 210.0;
        Ok(Some(watts))
    })();

    wmi_result.ok().flatten()
}

#[cfg(not(target_os = "windows"))]
fn detect_amd_gpu() -> Option<String> {
    None
}

#[cfg(not(target_os = "windows"))]
fn read_amd_gpu_power_adl() -> Option<f64> {
    None
}

#[cfg(not(target_os = "windows"))]
fn read_amd_gpu_power_wmi() -> Option<f64> {
    None
}


fn read_system_power_watts(
    system: &mut System,
    battery_manager: Option<&mut BatteryManager>,
    nvml: Option<&Nvml>,
    cached_amd_gpu: Option<&str>,
) -> (f64, String, String, String, String) {
    let cpu_model = system
        .cpus()
        .first()
        .map(|cpu| cpu.brand().to_string())
        .filter(|model| !model.trim().is_empty())
        .unwrap_or_else(|| "Unknown CPU".to_string());

    let mut gpu_model = "Unknown GPU".to_string();

    // Pre-detect GPU model so laptops using battery sensors still report a real GPU model.
    if let Some(nvml_api) = nvml {
        if let Ok(device_count) = nvml_api.device_count() {
            for idx in 0..device_count {
                if let Ok(device) = nvml_api.device_by_index(idx) {
                    if let Ok(name) = device.name() {
                        if !name.trim().is_empty() {
                            gpu_model = name;
                            break;
                        }
                    }
                }
            }
        }
    }
    if gpu_model == "Unknown GPU" {
        if let Some(amd_gpu) = cached_amd_gpu {
            gpu_model = amd_gpu.to_string();
        }
    }

    // Detect whether machine has a battery (Laptop) or not (Desktop).
    let mut has_battery = false;
    let mut observed_battery_watts = 0.0f64;
    let mut any_battery_reporting = false;
    if let Some(manager) = battery_manager {
        if let Ok(batteries) = manager.batteries() {
            for battery in batteries.flatten() {
                has_battery = true;
                let battery_watts = battery.energy_rate().get::<watt>().abs();
                if battery_watts.is_finite() && battery_watts > 0.0 {
                    observed_battery_watts += battery_watts as f64;
                    any_battery_reporting = true;
                }
            }
        }
    }

    // If we have a battery and it reports a discharge rate, prefer battery sensor as full-system consumption.
    if has_battery && any_battery_reporting {
        return (
            observed_battery_watts,
            "battery-sensor".to_string(),
            cpu_model,
            gpu_model,
            "Laptop".to_string(),
        );
    }

    system.refresh_cpu_usage();
    let cpu_usage = system.global_cpu_info().cpu_usage() as f64;
    let estimated_cpu_watts = 4.0 + (cpu_usage.clamp(0.0, 100.0) / 100.0) * 41.0;

    let mut total_watts = estimated_cpu_watts;
    let mut source = String::from("cpu-estimated");
    let mut has_nvidia_device = false;

    // Try NVIDIA GPU first
    if let Some(nvml_api) = nvml {
        if let Ok(device_count) = nvml_api.device_count() {
            has_nvidia_device = device_count > 0;
            let mut total_gpu_watts = 0.0;
            for idx in 0..device_count {
                if let Ok(device) = nvml_api.device_by_index(idx) {
                    let mut device_name = None;
                    let mut gpu_utilization = None;
                    let mut memory_utilization = None;
                    let mut graphics_processes = None;
                    let mut compute_processes = None;

                    if let Ok(name) = device.name() {
                        if !name.trim().is_empty() {
                            if gpu_model == "Unknown GPU" {
                                gpu_model = name.clone();
                            }
                            device_name = Some(name);
                        }
                    }

                    if let Ok(utilization) = device.utilization_rates() {
                        gpu_utilization = Some(utilization.gpu as f64);
                        memory_utilization = Some(utilization.memory as f64);
                    }

                    if let Ok(count) = device.running_graphics_processes_count() {
                        graphics_processes = Some(count);
                    }

                    if let Ok(count) = device.running_compute_processes_count() {
                        compute_processes = Some(count);
                    }

                    let measured_power_watts = device
                        .power_usage()
                        .ok()
                        .map(|power_mw| power_mw as f64 / 1000.0)
                        .unwrap_or(0.0);

                    let gpu_active = gpu_utilization.unwrap_or(0.0) > 0.0
                        || memory_utilization.unwrap_or(0.0) > 0.0
                        || graphics_processes.unwrap_or(0) > 0
                        || compute_processes.unwrap_or(0) > 0;

                    let estimated_power_watts = if measured_power_watts > 0.0 {
                        0.0
                    } else if gpu_active {
                        let gpu_util = gpu_utilization.unwrap_or(0.0).clamp(0.0, 100.0);
                        let memory_util = memory_utilization.unwrap_or(0.0).clamp(0.0, 100.0);
                        let process_count = graphics_processes.unwrap_or(0) + compute_processes.unwrap_or(0);
                        8.0 + (gpu_util * 0.32) + (memory_util * 0.12) + (process_count as f64 * 1.5)
                    } else {
                        0.0
                    };

                    let device_total_watts = measured_power_watts.max(estimated_power_watts);

                    if device_total_watts > 0.0 {
                        total_gpu_watts += device_total_watts;
                        let device_label = device_name
                            .as_deref()
                            .or_else(|| if gpu_model == "Unknown GPU" { None } else { Some(gpu_model.as_str()) })
                            .unwrap_or("Unknown NVIDIA GPU");
                        eprintln!(
                            "[Kairos Debug] NVIDIA GPU #{} {}: power={:.2}W, gpu_util={:.0}%, memory_util={:.0}%, graphics_processes={}, compute_processes={}, source={}{}",
                            idx,
                            device_label,
                            measured_power_watts,
                            gpu_utilization.unwrap_or(0.0),
                            memory_utilization.unwrap_or(0.0),
                            graphics_processes.unwrap_or(0),
                            compute_processes.unwrap_or(0),
                            if measured_power_watts > 0.0 { "measured" } else { "estimated" },
                            if estimated_power_watts > 0.0 { "-load" } else { "" }
                        );
                    } else {
                        let device_label = device_name
                            .as_deref()
                            .or_else(|| if gpu_model == "Unknown GPU" { None } else { Some(gpu_model.as_str()) })
                            .unwrap_or("Unknown NVIDIA GPU");
                        eprintln!(
                            "[Kairos Debug] NVIDIA GPU #{} {} detected but idle: gpu_util={:.0}%, memory_util={:.0}%, graphics_processes={}, compute_processes={}",
                            idx,
                            device_label,
                            gpu_utilization.unwrap_or(0.0),
                            memory_utilization.unwrap_or(0.0),
                            graphics_processes.unwrap_or(0),
                            compute_processes.unwrap_or(0)
                        );
                    }
                }
            }

            if total_gpu_watts > 0.0 {
                total_watts += total_gpu_watts;
                source.push_str("+gpu-nvml");
                eprintln!("[Kairos Debug] NVIDIA GPU Load Detected: {:.2} Watts (Model: {})", total_gpu_watts, gpu_model);
            } else {
                eprintln!("[Kairos Debug] NVIDIA GPU detected but reporting 0W (idle?)");
            }
        }
    }

    // Try AMD GPU if NVIDIA not found
    if !has_nvidia_device {
        if let Some(amd_gpu) = cached_amd_gpu {
            gpu_model = amd_gpu.to_string();

            let (gpu_power, suffix) = if let Some(w) = read_amd_gpu_power_adl() {
                (w, "+gpu-adl")
            } else if let Some(w) = read_amd_gpu_power_wmi() {
                (w, "+gpu-amd-wmi")
            } else {
                (20.0, "+gpu-amd-est")
            };

            total_watts += gpu_power;
            if source.contains("cpu-estimated") {
                source = format!("cpu-estimated{}", suffix);
            } else {
                source.push_str(suffix);
            }
        }
    }

    // Add base system power draw for components (PSU, motherboard, drives, etc.)
    let base_draw = if has_battery { 12.0_f64 } else { 30.0_f64 };
    total_watts += base_draw;

    // Determine device type based on presence of a battery
    let device_type = if has_battery { "Laptop" } else { "Desktop" };

    (total_watts.max(0.0), source, cpu_model, gpu_model, device_type.to_string())
}

fn spawn_power_emitter(app_handle: tauri::AppHandle, power_state: PowerMonitorState) {
    std::thread::spawn(move || {
        let mut system = System::new_with_specifics(
            RefreshKind::new().with_cpu(CpuRefreshKind::everything()),
        );
        system.refresh_cpu_usage();
        std::thread::sleep(Duration::from_millis(200));

        let sample_interval_seconds = 10u64;
        let max_retention_seconds = PowerSmoothingMode::Eco.window_seconds() as i64;
        let mut samples: VecDeque<PowerSample> = VecDeque::new();

        // Initialize NVML once and reuse across all iterations
        let nvml = match Nvml::init() {
            Ok(n) => {
                eprintln!("[Kairos] NVML initialized successfully");
                Some(n)
            }
            Err(e) => {
                eprintln!("[Kairos] NVML init failed (no NVIDIA GPU or driver issue): {}", e);
                None
            }
        };

        let has_nvidia_device = nvml
            .as_ref()
            .and_then(|api| api.device_count().ok())
            .map(|c| c > 0)
            .unwrap_or(false);

        let cached_amd_gpu = if !has_nvidia_device {
            detect_amd_gpu()
        } else {
            None
        };

        loop {
            let now = Utc::now().timestamp();
            let (watts, source, cpu_model, gpu_model, device_type) = {
                let mut battery_manager = BatteryManager::new().ok();
                read_system_power_watts(
                    &mut system,
                    battery_manager.as_mut(),
                    nvml.as_ref(),
                    cached_amd_gpu.as_deref(),
                )
            };

            samples.push_back(PowerSample { ts: now, watts });

            let smoothing_mode = power_state
                .smoothing_mode
                .lock()
                .map(|v| *v)
                .unwrap_or(PowerSmoothingMode::Balanced);

            let averaging_window_seconds = smoothing_mode.window_seconds();

            while let Some(front) = samples.front() {
                if now - front.ts > max_retention_seconds {
                    let _ = samples.pop_front();
                } else {
                    break;
                }
            }

            let mut window_sum = 0.0;
            let mut window_count = 0usize;
            for sample in &samples {
                if now - sample.ts <= averaging_window_seconds as i64 {
                    window_sum += sample.watts;
                    window_count += 1;
                }
            }

            let avg_watts = if window_count == 0 {
                0.0
            } else {
                window_sum / window_count as f64
            };

            let payload = PowerUsagePayload {
                timestamp: now,
                avg_watts,
                instant_watts: watts,
                sample_interval_seconds,
                averaging_window_seconds,
                sample_count: window_count,
                source,
                device_type,
                cpu_model,
                gpu_model,
                smoothing_mode: smoothing_mode.label().to_string(),
            };

            let _ = app_handle.emit("power_usage_avg", payload);
            std::thread::sleep(Duration::from_secs(sample_interval_seconds));
        }
    });
}

#[tauri::command]
fn set_power_smoothing_mode(state: tauri::State<PowerMonitorState>, mode: PowerSmoothingMode) -> Result<(), String> {
    let mut guard = state
        .smoothing_mode
        .lock()
        .map_err(|_| "Failed to lock power monitor settings".to_string())?;
    *guard = mode;
    Ok(())
}

#[tauri::command]
fn get_power_smoothing_mode(state: tauri::State<PowerMonitorState>) -> Result<PowerSmoothingMode, String> {
    let guard = state
        .smoothing_mode
        .lock()
        .map_err(|_| "Failed to lock power monitor settings".to_string())?;
    Ok(*guard)
}

#[tauri::command]
fn show_stoic_notification(app_handle: tauri::AppHandle, title: String, body: String) -> Result<(), String> {
    app_handle
        .notification()
        .builder()
        .title(title)
        .body(body)
        .show()
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn send_desktop_notification(app_handle: tauri::AppHandle, title: String, body: String) -> Result<(), String> {
    app_handle
        .notification()
        .builder()
        .title(title)
        .body(body)
        .show()
        .map_err(|error| error.to_string())
}

fn contains_x_domain(title_lower: &str) -> bool {
    let bytes = title_lower.as_bytes();
    let needle = b"x.com";
    let mut start = 0;
    while let Some(pos) = title_lower[start..].find("x.com") {
        let abs_pos = start + pos;
        let boundary_ok = abs_pos == 0 || !bytes[abs_pos - 1].is_ascii_alphanumeric();
        if boundary_ok {
            return true;
        }
        start = abs_pos + needle.len();
    }
    false
}

pub fn normalize_app_name(raw_name: &str, title: &str) -> String {
    let raw_lower = raw_name.to_lowercase();
    let title_lower = title.to_lowercase();
    
    if raw_lower.contains("spotify") {
        return "Spotify".to_string();
    } else if raw_lower.contains("chrome") || raw_lower.contains("msedge") || raw_lower.contains("brave") || raw_lower.contains("firefox") {
        let base_name = if raw_lower.contains("chrome") {
            "Google Chrome"
        } else if raw_lower.contains("msedge") {
            "Microsoft Edge"
        } else if raw_lower.contains("brave") {
            "Brave Browser"
        } else {
            "Firefox"
        };
        
        if title_lower.contains("stackoverflow") {
            return format!("{} (StackOverflow)", base_name);
        } else if title_lower.contains("github") {
            return format!("{} (GitHub)", base_name);
        } else if let Some(site) = ["chatgpt", "claude", "gemini", "perplexity", "deepseek", "scholar", "jstor", "dergipark"]
           .iter().find(|&&k| title_lower.contains(k)) {
            let site_name = match *site {
                "chatgpt" => "ChatGPT",
                "scholar" => "Google Scholar",
                "dergipark" => "DergiPark",
                s => &format!("{}{}", &s[..1].to_uppercase(), &s[1..]),
            };
            return format!("{} ({})", base_name, site_name);
        } else if title_lower.contains("youtube") {
            let is_productive = [
                "ders", "eğitim", "tutorial", "course", "lecture", "konu anlatımı", "nasıl yapılır",
                "belgesel", "coding", "programming", "math", "physics", "tarih", "matematik",
                "yazılım", "algorithm", "documentation", "webinar"
            ]
                .iter().any(|&k| title_lower.contains(k));
                
            let is_distracting = ["shorts", "gameplay", "komik", "parodi", "müzik", "official video", "trailer", "twitch"]
                .iter().any(|&k| title_lower.contains(k));

            if is_productive {
                return format!("{} (YouTube Productive)", base_name);
            } else if is_distracting {
                return format!("{} (YouTube Distracting)", base_name);
            } else {
                return format!("{} (YouTube)", base_name);
            }
        } else if let Some(site) = ["instagram", "facebook", "twitter", "x.com", "tiktok", "reddit", "twitch", "netflix"]
           .iter().find(|&&k| if k == "x.com" { contains_x_domain(&title_lower) } else { title_lower.contains(k) }) {
            let site_name = match *site {
                "x.com" => "Twitter",
                "twitter" => "Twitter",
                "tiktok" => "TikTok",
                s => &format!("{}{}", &s[..1].to_uppercase(), &s[1..]),
            };
            return format!("{} ({})", base_name, site_name);
        } else {
            return base_name.to_string();
        }
    } else if raw_lower.contains("code") {
        return "VS Code".to_string();
    } else if raw_lower.contains("discord") {
        return "Discord".to_string();
    } else if raw_lower.contains("slack") {
        return "Slack".to_string();
    } else if raw_lower.contains("whatsapp") {
        return "WhatsApp".to_string();
    } else if raw_lower.contains("steam") {
        return "Steam".to_string();
    } else if raw_lower.contains("notion") {
        return "Notion".to_string();
    } else if raw_lower.contains("outlook") {
        return "Outlook".to_string();
    } else if raw_lower.contains("epicgames") || raw_lower.contains("epic") {
        return "Epic Games".to_string();
    } else if raw_lower.contains("unity") {
        return "Unity".to_string();
    } else if raw_lower.contains("antigravity") || raw_lower.contains("cursor") {
        return "Antigravity".to_string();
    } else if raw_lower.contains("obsidian") {
        return "Obsidian".to_string();
    } else if raw_lower.contains("evernote") {
        return "Evernote".to_string();
    } else if raw_lower.contains("onenote") {
        return "OneNote".to_string();
    } else if raw_lower.contains("acrobat") || raw_lower.contains("reader") || title_lower.contains(".pdf") {
        return "Adobe Acrobat".to_string();
    } else if raw_lower.contains("kairos") {
        return "Kairos".to_string();
    } else if raw_lower.contains("searchhost") {
        return "Windows Search".to_string();
    } else if raw_lower.contains("windowsterminal") {
        return "Terminal".to_string();
    } else if raw_lower.contains("taskmgr") {
        return "Task Manager".to_string();
    } else if raw_lower.contains("idea") || title_lower.contains("intellij") {
        return "IntelliJ IDEA".to_string();
    } else if raw_lower.contains("explorer") || title_lower.contains("windows gezgini") || raw_lower.contains("gezgin") {
        return "File Explorer".to_string();
    } else if raw_lower.contains("shellhost") || raw_lower.contains("shellexperiencehost") {
        return "Windows Shell".to_string();
    }
    
    let mut cleaned = if raw_name.len() >= 4 && raw_name[raw_name.len() - 4..].eq_ignore_ascii_case(".exe") {
        raw_name[..raw_name.len() - 4].to_string()
    } else {
        raw_name.to_string()
    };
    if let Some(first) = cleaned.chars().next() {
        if first.is_lowercase() {
            let mut chars = cleaned.chars();
            cleaned = format!("{}{}", chars.next().unwrap().to_uppercase(), chars.as_str());
        }
    }
    cleaned
}

pub fn classify_auto_category(app_name: &str) -> &'static str {
    let name_lower = app_name.to_lowercase();

    let productive_keywords = [
        "(productive)", "(youtube productive)", "(youtube edu)", "(stackoverflow)", "(github)",
        "antigravity", "vs code", "intellij", "notion", "figma", "slack", "zoom", "teams",
        "cursor", "unity", "outlook", "chatgpt", "claude", "gemini", "perplexity", "deepseek",
        "obsidian", "evernote", "onenote", "scholar", "jstor", "dergipark", "pdf", "acrobat",
        "postman", "docker", "datagrip", "pycharm", "webstorm", "rider", "goland", "clion",
        "android studio", "sublime", "neovim", "excel", "word", "powerpoint", "libreoffice",
    ];
    if productive_keywords.iter().any(|&k| name_lower.contains(k)) {
        return "productive";
    }

    let distracting_keywords = [
        "(distracting)", "(twitch)", "(youtube shorts)", "(youtube distracting)", "spotify",
        "discord", "steam", "epic", "instagram", "facebook", "twitter", "tiktok", "reddit",
        "netflix", "disney", "prime video", "kick.com", "valorant", "league of legends",
        "counter-strike", "cs2", "dota", "minecraft", "roblox", "riot", "battle.net", "ubisoft",
    ];
    if distracting_keywords.iter().any(|&k| name_lower.contains(k)) {
        return "distracting";
    }

    let neutral_keywords = [
        "kairos", "screen time", "brave", "chrome", "edge", "firefox", "explorer", "gezgin",
        "whatsapp", "search", "shell", "terminal", "task manager", "(youtube)",
    ];
    if neutral_keywords.iter().any(|&k| name_lower.contains(k)) {
        return "neutral";
    }

    "uncategorized"
}

pub fn scrub_paths(s: &str) -> String {
    static PATH_RE: OnceLock<Regex> = OnceLock::new();
    let re = PATH_RE.get_or_init(|| {
        Regex::new(r"[A-Za-z]:\\[^\s\n]+|/home/[^\s\n]+|/Users/[^\s\n]+").unwrap()
    });
    re.replace_all(s, "[REDACTED_PATH]").to_string()
}

pub fn is_lock_screen(app_name: &str) -> bool {
    app_name.to_lowercase().contains("lockapp")
}

pub fn local_today_start_timestamp() -> i64 {
    let now = Local::now();
    let today = now.date_naive();
    if let Some(midnight) = today.and_hms_opt(0, 0, 0) {
        match Local.from_local_datetime(&midnight) {
            chrono::LocalResult::Single(dt) => return dt.timestamp(),
            chrono::LocalResult::Ambiguous(dt, _) => return dt.timestamp(),
            chrono::LocalResult::None => {}
        }
    }
    now.timestamp() - (now.num_seconds_from_midnight() as i64)
}

pub fn should_ignore_window(app_name: &str, title: &str) -> bool {
    let name_lower = app_name.to_lowercase();
    let title_lower = title.to_lowercase();
    
    // Skip empty or whitespace-only names/titles
    if app_name.trim().is_empty() || title.trim().is_empty() {
        return true;
    }
    
    // Skip known transient/system windows
    let ignored_titles = [
        "bir uygulama seçin",
        "task switching",
        "task view",
        "dosya gezgini",
        "program manager",
        "windows input experience",
        "new notification",
        "start",
        "search",
        "görev görünümü",
        "başlat",
    ];
    
    let ignored_names = [
        "applicationframehost",
        "startmenuexperiencehost",
        "lockapp",
        "textinputhost",
        "searchui",
        "cortana",
        "systemsettings",
    ];
    
    for ignored in &ignored_titles {
        if title_lower == *ignored {
            return true;
        }
    }
    
    for ignored in &ignored_names {
        if name_lower.contains(ignored) {
            return true;
        }
    }
    
    false
}

fn open_db(app_handle: &tauri::AppHandle) -> Result<Connection, String> {
    let app_data_dir = app_handle.path().app_data_dir().map_err(|e| e.to_string())?;
    let db_path = app_data_dir.join("tracker.db");
    let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
    conn.busy_timeout(Duration::from_secs(5)).map_err(|e| e.to_string())?;
    Ok(conn)
}

fn init_db(app_handle: &tauri::AppHandle) -> SqlResult<Connection> {
    let app_data_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
    if !app_data_dir.exists() {
        fs::create_dir_all(&app_data_dir)
            .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
    }
    
    let db_path = app_data_dir.join("tracker.db");
    let conn = Connection::open(db_path)?;
    conn.busy_timeout(Duration::from_secs(5))?;
    let _ = conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;");
    
    conn.execute(
        "CREATE TABLE IF NOT EXISTS sessions (
            id INTEGER PRIMARY KEY,
            app_name TEXT NOT NULL,
            start_time INTEGER NOT NULL,
            end_time INTEGER NOT NULL
        )",
        [],
    )?;
    
    conn.execute(
        "CREATE TABLE IF NOT EXISTS app_categories (
            app_name TEXT PRIMARY KEY,
            category TEXT NOT NULL
        )",
        [],
    )?;
    let _ = conn.execute("ALTER TABLE sessions ADD COLUMN category_override TEXT", []);
    let _ = conn.execute("ALTER TABLE sessions ADD COLUMN needs_review BOOLEAN DEFAULT 0", []);
    let _ = conn.execute("ALTER TABLE sessions ADD COLUMN window_title TEXT", []);

    let _ = conn.execute("CREATE INDEX IF NOT EXISTS idx_sessions_start_time ON sessions(start_time)", []);
    let _ = conn.execute("CREATE INDEX IF NOT EXISTS idx_sessions_end_time ON sessions(end_time)", []);
    let _ = conn.execute("CREATE INDEX IF NOT EXISTS idx_sessions_app_name ON sessions(app_name)", []);
    let _ = conn.execute("CREATE INDEX IF NOT EXISTS idx_sessions_needs_review ON sessions(needs_review)", []);

    conn.execute(
        "CREATE TABLE IF NOT EXISTS settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        )",
        [],
    )?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS app_limits (
            app_name TEXT PRIMARY KEY,
            max_minutes INTEGER NOT NULL,
            notify_enabled BOOLEAN DEFAULT 1
        )",
        [],
    )?;
    
    Ok(conn)
}

fn finalize_session(conn: &Connection, mut session: CurrentSession, end_ts: i64) {
    let safe_end = end_ts.max(session.start_time);
    let duration = safe_end - session.start_time;
    if duration >= 5 {
        if session.is_youtube
            && session.category_override.is_none()
            && duration > 120
            && session.app_name.ends_with("(YouTube)")
        {
            session.category_override = Some("neutral".to_string());
            session.needs_review = true;
        }

        if let Some(id) = session.db_id {
            let _ = conn.execute(
                "UPDATE sessions
                 SET end_time = ?1,
                     window_title = ?2,
                     category_override = COALESCE(category_override, ?3),
                     needs_review = CASE WHEN category_override IS NULL AND ?4 = 1 THEN 1 ELSE needs_review END
                 WHERE id = ?5",
                params![safe_end, session.last_title, session.category_override, session.needs_review, id],
            );
        } else {
            let _ = conn.execute(
                "INSERT INTO sessions (app_name, start_time, end_time, window_title, category_override, needs_review) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![session.app_name, session.start_time, safe_end, session.last_title, session.category_override, session.needs_review],
            );
        }
    }
}

#[tauri::command]
fn get_today_summary(app_handle: tauri::AppHandle) -> Result<TodaySummary, String> {
    let conn = open_db(&app_handle)?;
    let today_start = local_today_start_timestamp();
    
    let mut total_stmt = conn.prepare(
        "SELECT COALESCE(SUM(end_time - MAX(start_time, ?1)), 0)
         FROM sessions
         WHERE end_time > ?1 AND end_time > start_time"
    ).map_err(|e| e.to_string())?;
    let total_screen_time_seconds: i64 = total_stmt.query_row([today_start], |row| row.get(0)).unwrap_or(0);
    
    let mut longest_stmt = conn.prepare(
        "SELECT COALESCE(MAX(end_time - MAX(start_time, ?1)), 0)
         FROM sessions
         WHERE end_time > ?1 AND end_time > start_time"
    ).map_err(|e| e.to_string())?;
    let longest_session_seconds: i64 = longest_stmt.query_row([today_start], |row| row.get(0)).unwrap_or(0);
    
    let mut prod_stmt = conn.prepare(
        "SELECT COALESCE(SUM(s.end_time - MAX(s.start_time, ?1)), 0)
         FROM sessions s
         LEFT JOIN app_categories c ON s.app_name = c.app_name
         WHERE s.end_time > ?1 AND s.end_time > s.start_time AND COALESCE(s.category_override, c.category) = 'productive'"
    ).map_err(|e| e.to_string())?;
    let productive_time_seconds: i64 = prod_stmt.query_row([today_start], |row| row.get(0)).unwrap_or(0);

    let mut dist_stmt = conn.prepare(
        "SELECT COALESCE(SUM(s.end_time - MAX(s.start_time, ?1)), 0)
         FROM sessions s
         LEFT JOIN app_categories c ON s.app_name = c.app_name
         WHERE s.end_time > ?1 AND s.end_time > s.start_time AND COALESCE(s.category_override, c.category) = 'distracting'"
    ).map_err(|e| e.to_string())?;
    let distracting_time_seconds: i64 = dist_stmt.query_row([today_start], |row| row.get(0)).unwrap_or(0);

    Ok(TodaySummary {
        total_screen_time_seconds,
        productive_time_seconds,
        distracting_time_seconds,
        break_count: 0, // Handled by separate Pomodoro logic later
        longest_session_seconds,
    })
}

#[derive(Serialize)]
struct PendingReview {
    id: i64,
    app_name: String,
    window_title: Option<String>,
    duration_seconds: i64,
}

#[tauri::command]
fn get_pending_reviews(app_handle: tauri::AppHandle) -> Result<Vec<PendingReview>, String> {
    let conn = open_db(&app_handle)?;
    
    let mut stmt = conn.prepare("SELECT id, app_name, window_title, (end_time - start_time) as duration FROM sessions WHERE needs_review = 1 ORDER BY id DESC").map_err(|e| e.to_string())?;
    
    let rows = stmt.query_map([], |row| {
        Ok(PendingReview {
            id: row.get(0)?,
            app_name: row.get(1)?,
            window_title: row.get(2)?,
            duration_seconds: row.get(3)?,
        })
    }).map_err(|e| e.to_string())?;
    
    let mut reviews = Vec::new();
    for val in rows.flatten() {
        reviews.push(val);
    }
    
    Ok(reviews)
}

#[tauri::command]
fn resolve_review(app_handle: tauri::AppHandle, id: i64, category: String) -> Result<(), String> {
    let conn = open_db(&app_handle)?;
    
    conn.execute(
        "UPDATE sessions SET category_override = ?1, needs_review = 0 WHERE id = ?2",
        params![category, id],
    ).map_err(|e| e.to_string())?;
    
    Ok(())
}

#[tauri::command]
fn get_sessions(app_handle: tauri::AppHandle) -> Result<String, String> {
    let conn = open_db(&app_handle)?;
    
    let mut stmt = conn.prepare("SELECT id, app_name, start_time, end_time FROM sessions ORDER BY id DESC LIMIT 10").map_err(|e| e.to_string())?;
    
    let rows = stmt.query_map([], |row| {
        Ok(format!(
            "ID: {}, App: {}, Start: {}, End: {}",
            row.get::<_, i64>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, i64>(2)?,
            row.get::<_, i64>(3)?
        ))
    }).map_err(|e| e.to_string())?;
    
    let mut result = Vec::new();
    for val in rows.flatten() {
        result.push(val);
    }
    
    Ok(result.join("\n"))
}

#[derive(Serialize)]
struct AppCategory {
    app_name: String,
    category: String,
}

#[tauri::command]
fn get_all_apps(app_handle: tauri::AppHandle) -> Result<Vec<AppCategory>, String> {
    let conn = open_db(&app_handle)?;

    let mut stmt = conn.prepare(
        "SELECT a.app_name, COALESCE(c.category, 'uncategorized') as category 
         FROM (
             SELECT DISTINCT app_name FROM sessions
             UNION
             SELECT app_name FROM app_categories
         ) a
         LEFT JOIN app_categories c ON a.app_name = c.app_name 
         ORDER BY a.app_name ASC"
    ).map_err(|e| e.to_string())?;

    let rows = stmt.query_map([], |row| {
        Ok(AppCategory {
            app_name: row.get(0)?,
            category: row.get(1)?,
        })
    }).map_err(|e| e.to_string())?;

    let mut apps = Vec::new();
    for app in rows.flatten() {
        apps.push(app);
    }
    
    Ok(apps)
}

#[tauri::command]
fn set_app_category(app_handle: tauri::AppHandle, app_name: String, category: String) -> Result<(), String> {
    let conn = open_db(&app_handle)?;

    conn.execute(
        "INSERT OR REPLACE INTO app_categories (app_name, category) VALUES (?1, ?2)",
        params![app_name, category],
    ).map_err(|e| e.to_string())?;

    Ok(())
}

#[derive(Serialize)]
struct AppUsage {
    app_name: String,
    duration_seconds: i64,
}

#[tauri::command]
fn get_app_usage(app_handle: tauri::AppHandle) -> Result<Vec<AppUsage>, String> {
    let conn = open_db(&app_handle)?;
    let today_start = local_today_start_timestamp();

    let mut stmt = conn.prepare(
        "SELECT app_name, SUM(end_time - MAX(start_time, ?1)) as duration 
         FROM sessions 
         WHERE end_time > ?1 AND end_time > start_time 
         GROUP BY app_name 
         HAVING duration >= 5
         ORDER BY duration DESC"
    ).map_err(|e| e.to_string())?;

    let rows = stmt.query_map([today_start], |row| {
        Ok(AppUsage {
            app_name: row.get(0)?,
            duration_seconds: row.get(1)?,
        })
    }).map_err(|e| e.to_string())?;

    let mut usages = Vec::new();
    for usage in rows.flatten() {
        usages.push(usage);
    }
    
    Ok(usages)
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct AppLimit {
    app_name: String,
    max_minutes: i64,
    notify_enabled: bool,
}

#[tauri::command]
fn get_app_limits(app_handle: tauri::AppHandle) -> Result<Vec<AppLimit>, String> {
    let conn = open_db(&app_handle)?;

    let mut stmt = conn.prepare(
        "SELECT app_name, max_minutes, notify_enabled FROM app_limits ORDER BY app_name ASC"
    ).map_err(|e| e.to_string())?;

    let rows = stmt.query_map([], |row| {
        Ok(AppLimit {
            app_name: row.get(0)?,
            max_minutes: row.get(1)?,
            notify_enabled: row.get(2)?,
        })
    }).map_err(|e| e.to_string())?;

    let mut limits = Vec::new();
    for limit in rows.flatten() {
        limits.push(limit);
    }
    Ok(limits)
}

#[tauri::command]
fn set_app_limit(
    app_handle: tauri::AppHandle,
    app_name: String,
    max_minutes: i64,
    notify_enabled: bool,
) -> Result<(), String> {
    let conn = open_db(&app_handle)?;

    if max_minutes <= 0 {
        conn.execute(
            "DELETE FROM app_limits WHERE app_name = ?1",
            params![app_name],
        ).map_err(|e| e.to_string())?;
    } else {
        conn.execute(
            "INSERT OR REPLACE INTO app_limits (app_name, max_minutes, notify_enabled) VALUES (?1, ?2, ?3)",
            params![app_name, max_minutes, notify_enabled],
        ).map_err(|e| e.to_string())?;
    }

    Ok(())
}

#[tauri::command]
fn delete_app_limit(app_handle: tauri::AppHandle, app_name: String) -> Result<(), String> {
    let conn = open_db(&app_handle)?;

    conn.execute(
        "DELETE FROM app_limits WHERE app_name = ?1",
        params![app_name],
    ).map_err(|e| e.to_string())?;

    Ok(())
}

#[tauri::command]
fn get_daily_stats(app_handle: tauri::AppHandle) -> Result<Vec<DailyStat>, String> {
    let conn = open_db(&app_handle)?;

    let mut stmt = conn.prepare(
        "SELECT day, total_duration FROM (
            SELECT strftime('%Y-%m-%d', datetime(start_time, 'unixepoch', 'localtime')) as day, 
                   SUM(end_time - start_time) as total_duration 
            FROM sessions 
            WHERE end_time > start_time
            GROUP BY day 
            ORDER BY day DESC 
            LIMIT 7
         ) ORDER BY day ASC"
    ).map_err(|e| e.to_string())?;

    let rows = stmt.query_map([], |row| {
        Ok(DailyStat {
            day: row.get(0)?,
            total_seconds: row.get(1)?,
        })
    }).map_err(|e| e.to_string())?;

    let mut stats = Vec::new();
    for stat in rows.flatten() {
        stats.push(stat);
    }
    Ok(stats)
}

#[tauri::command]
fn get_weekly_stats(app_handle: tauri::AppHandle) -> Result<Vec<DailyStat>, String> {
    let conn = open_db(&app_handle)?;

    let mut stmt = conn.prepare(
        "SELECT week, total_duration FROM (
            SELECT strftime('%Y-%W', datetime(start_time, 'unixepoch', 'localtime')) as week, 
                   SUM(end_time - start_time) as total_duration 
            FROM sessions 
            WHERE end_time > start_time
            GROUP BY week 
            ORDER BY week DESC 
            LIMIT 12
         ) ORDER BY week ASC"
    ).map_err(|e| e.to_string())?;

    let rows = stmt.query_map([], |row| {
        Ok(DailyStat {
            day: row.get(0)?,
            total_seconds: row.get(1)?,
        })
    }).map_err(|e| e.to_string())?;

    let mut stats = Vec::new();
    for stat in rows.flatten() {
        stats.push(stat);
    }
    Ok(stats)
}

#[tauri::command]
fn get_monthly_stats(app_handle: tauri::AppHandle) -> Result<Vec<DailyStat>, String> {
    let conn = open_db(&app_handle)?;

    let mut stmt = conn.prepare(
        "SELECT month, total_duration FROM (
            SELECT strftime('%Y-%m', datetime(start_time, 'unixepoch', 'localtime')) as month, 
                   SUM(end_time - start_time) as total_duration 
            FROM sessions 
            WHERE end_time > start_time
            GROUP BY month 
            ORDER BY month DESC 
            LIMIT 12
         ) ORDER BY month ASC"
    ).map_err(|e| e.to_string())?;

    let rows = stmt.query_map([], |row| {
        Ok(DailyStat {
            day: row.get(0)?,
            total_seconds: row.get(1)?,
        })
    }).map_err(|e| e.to_string())?;

    let mut stats = Vec::new();
    for stat in rows.flatten() {
        stats.push(stat);
    }
    Ok(stats)
}

#[tauri::command]
fn get_stats_for_range(
    app_handle: tauri::AppHandle,
    start_timestamp: i64,
    end_timestamp: i64,
) -> Result<Vec<DailyStat>, String> {
    let conn = open_db(&app_handle)?;

    let mut stmt = conn.prepare(
        "SELECT day, total_duration FROM (
            SELECT strftime('%Y-%m-%d', datetime(MAX(start_time, ?1), 'unixepoch', 'localtime')) as day, 
                   SUM(MIN(end_time, ?2) - MAX(start_time, ?1)) as total_duration 
            FROM sessions 
            WHERE end_time > ?1 AND start_time < ?2 AND end_time > start_time
            GROUP BY day 
         ) ORDER BY day ASC"
    ).map_err(|e| e.to_string())?;

    let rows = stmt.query_map(params![start_timestamp, end_timestamp], |row| {
        Ok(DailyStat {
            day: row.get(0)?,
            total_seconds: row.get(1)?,
        })
    }).map_err(|e| e.to_string())?;

    let mut stats = Vec::new();
    for stat in rows.flatten() {
        stats.push(stat);
    }
    Ok(stats)
}

#[tauri::command]
fn get_range_summary(
    app_handle: tauri::AppHandle,
    start_timestamp: i64,
    end_timestamp: i64,
) -> Result<TodaySummary, String> {
    let conn = open_db(&app_handle)?;

    let mut total_stmt = conn.prepare(
        "SELECT COALESCE(SUM(MIN(end_time, ?2) - MAX(start_time, ?1)), 0)
         FROM sessions 
         WHERE end_time > ?1 AND start_time < ?2 AND end_time > start_time"
    ).map_err(|e| e.to_string())?;
    let total_screen_time_seconds: i64 = total_stmt.query_row(params![start_timestamp, end_timestamp], |row| row.get(0)).unwrap_or(0);

    let mut longest_stmt = conn.prepare(
        "SELECT COALESCE(MAX(MIN(end_time, ?2) - MAX(start_time, ?1)), 0)
         FROM sessions 
         WHERE end_time > ?1 AND start_time < ?2 AND end_time > start_time"
    ).map_err(|e| e.to_string())?;
    let longest_session_seconds: i64 = longest_stmt.query_row(params![start_timestamp, end_timestamp], |row| row.get(0)).unwrap_or(0);

    let mut prod_stmt = conn.prepare(
        "SELECT COALESCE(SUM(MIN(s.end_time, ?2) - MAX(s.start_time, ?1)), 0)
         FROM sessions s
         LEFT JOIN app_categories c ON s.app_name = c.app_name
         WHERE s.end_time > ?1 AND s.start_time < ?2 AND s.end_time > s.start_time AND COALESCE(s.category_override, c.category) = 'productive'"
    ).map_err(|e| e.to_string())?;
    let productive_time_seconds: i64 = prod_stmt.query_row(params![start_timestamp, end_timestamp], |row| row.get(0)).unwrap_or(0);

    let mut dist_stmt = conn.prepare(
        "SELECT COALESCE(SUM(MIN(s.end_time, ?2) - MAX(s.start_time, ?1)), 0)
         FROM sessions s
         LEFT JOIN app_categories c ON s.app_name = c.app_name
         WHERE s.end_time > ?1 AND s.start_time < ?2 AND s.end_time > s.start_time AND COALESCE(s.category_override, c.category) = 'distracting'"
    ).map_err(|e| e.to_string())?;
    let distracting_time_seconds: i64 = dist_stmt.query_row(params![start_timestamp, end_timestamp], |row| row.get(0)).unwrap_or(0);

    Ok(TodaySummary {
        total_screen_time_seconds,
        productive_time_seconds,
        distracting_time_seconds,
        break_count: 0,
        longest_session_seconds,
    })
}

#[derive(Serialize)]
struct ProductivityStreak {
    daily_streak_days: i64,
    current_focus_minutes: i64,
    best_focus_minutes_today: i64,
}

#[tauri::command]
fn get_productivity_streak(app_handle: tauri::AppHandle) -> Result<ProductivityStreak, String> {
    let conn = open_db(&app_handle)?;

    // 1. Daily streak: consecutive local dates ending at today (or yesterday) with >= 1800s productive time
    let mut day_stmt = conn.prepare(
        "SELECT strftime('%Y-%m-%d', datetime(s.start_time, 'unixepoch', 'localtime')) as day,
                COALESCE(SUM(s.end_time - s.start_time), 0) as prod_sec
         FROM sessions s
         LEFT JOIN app_categories c ON s.app_name = c.app_name
         WHERE s.end_time > s.start_time
           AND COALESCE(s.category_override, c.category) = 'productive'
         GROUP BY day
         HAVING prod_sec >= 1800"
    ).map_err(|e| e.to_string())?;

    let mut qualifying_days = std::collections::HashSet::new();
    let day_rows = day_stmt.query_map([], |row| row.get::<_, String>(0)).map_err(|e| e.to_string())?;
    for day_str in day_rows.flatten() {
        qualifying_days.insert(day_str);
    }

    let today_date = Local::now().date_naive();
    let mut check_date = if qualifying_days.contains(&today_date.format("%Y-%m-%d").to_string()) {
        today_date
    } else {
        today_date.pred_opt().unwrap_or(today_date)
    };

    let mut daily_streak_days = 0i64;
    while qualifying_days.contains(&check_date.format("%Y-%m-%d").to_string()) {
        daily_streak_days += 1;
        match check_date.pred_opt() {
            Some(prev) => check_date = prev,
            None => break,
        }
    }

    // 2. Today's continuous focus blocks (productive sessions merged if gap <= 300s)
    let today_start = local_today_start_timestamp();
    let now_ts = Utc::now().timestamp();

    let mut sess_stmt = conn.prepare(
        "SELECT MAX(s.start_time, ?1) as s_start, s.end_time,
                COALESCE(s.category_override, c.category, 'uncategorized') as cat
         FROM sessions s
         LEFT JOIN app_categories c ON s.app_name = c.app_name
         WHERE s.end_time > ?1 AND s.end_time > s.start_time
         ORDER BY s_start ASC"
    ).map_err(|e| e.to_string())?;

    let sess_rows = sess_stmt.query_map([today_start], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, i64>(1)?,
            row.get::<_, String>(2)?,
        ))
    }).map_err(|e| e.to_string())?;

    let mut best_block_sec = 0i64;
    let mut current_block_sec = 0i64;
    let mut last_prod_end: Option<i64> = None;

    for (s_start, s_end, cat) in sess_rows.flatten() {
        let dur = (s_end - s_start).max(0);
        if cat == "productive" {
            if let Some(prev_end) = last_prod_end {
                if s_start - prev_end <= 300 {
                    current_block_sec += dur;
                } else {
                    current_block_sec = dur;
                }
            } else {
                current_block_sec = dur;
            }
            last_prod_end = Some(s_end);
            if current_block_sec > best_block_sec {
                best_block_sec = current_block_sec;
            }
        } else {
            // Non-productive session longer than 60s breaks the focus block
            if dur > 60 {
                current_block_sec = 0;
                last_prod_end = None;
            }
        }
    }

    let active_focus_sec = match last_prod_end {
        Some(prev_end) if now_ts - prev_end <= 300 => current_block_sec,
        _ => 0,
    };

    Ok(ProductivityStreak {
        daily_streak_days,
        current_focus_minutes: active_focus_sec / 60,
        best_focus_minutes_today: best_block_sec / 60,
    })
}

#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[tauri::command]
fn get_sentry_dsn() -> Option<String> {
    let dsn = std::env::var("SENTRY_DSN")
        .ok()
        .or_else(|| option_env!("SENTRY_DSN").map(|s| s.to_string()))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "https://85ce1aec4ea8b48d5e8416cfba2250f8@o4511383477485568.ingest.de.sentry.io/4511383479648336".to_string());
    Some(dsn)
}

#[tauri::command]
fn send_manual_bug_report(description: String, email: Option<String>) -> Result<(), String> {
    let scrubbed = scrub_paths(&description);
    let scrubbed_email = email.map(|e| scrub_paths(&e));
    sentry::with_scope(
        |scope| {
            if let Some(ref e2) = scrubbed_email {
                scope.set_tag("user_email", e2);
            }
        },
        || {
            sentry::capture_message(&scrubbed, sentry::Level::Error);
        },
    );
    Ok(())
}

#[tauri::command]
fn get_setting(app_handle: tauri::AppHandle, key: String) -> Result<Option<String>, String> {
    let conn = open_db(&app_handle)?;
    let result: Option<String> = conn
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            params![key],
            |row| row.get(0),
        )
        .ok();
    Ok(result)
}

#[tauri::command]
fn set_setting(app_handle: tauri::AppHandle, key: String, value: String) -> Result<(), String> {
    let conn = open_db(&app_handle)?;
    conn.execute(
        "INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)",
        params![key, value],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn get_audio_file(app_handle: tauri::AppHandle, filename: String) -> Result<Vec<u8>, String> {
    use std::path::PathBuf;

    // Sanitize filename to prevent path traversal
    let safe_name = PathBuf::from(&filename)
        .file_name()
        .ok_or("Invalid filename")?
        .to_string_lossy()
        .to_string();

    // 1. Try resource dir (production bundle)
    if let Ok(resource_dir) = app_handle.path().resource_dir() {
        let p = resource_dir.join("assets").join("sounds").join(&safe_name);
        if p.exists() {
            return fs::read(&p).map_err(|e| e.to_string());
        }
        // Some Tauri versions flatten resources — try directly under resource_dir
        let p2 = resource_dir.join(&safe_name);
        if p2.exists() {
            return fs::read(&p2).map_err(|e| e.to_string());
        }
    }

    // 2. Dev mode: look relative to the crate's source directory
    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let dev_path = manifest_dir.join("assets").join("sounds").join(&safe_name);
    if dev_path.exists() {
        return fs::read(&dev_path).map_err(|e| e.to_string());
    }

    Err(format!("Audio file not found: {}", safe_name))
}

#[tauri::command]
async fn check_update(app_handle: tauri::AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_updater::UpdaterExt;
    
    match app_handle.updater() {
        Ok(updater) => {
            match updater.check().await {
                Ok(Some(update)) => Ok(Some(update.version.clone())),
                Ok(None) => Ok(None),
                Err(e) => Err(e.to_string()),
            }
        }
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
async fn install_update(app_handle: tauri::AppHandle) -> Result<(), String> {
    use tauri_plugin_updater::UpdaterExt;
    
    match app_handle.updater() {
        Ok(updater) => {
            match updater.check().await {
                Ok(Some(update)) => {
                    match update.download_and_install(|_, _| {}, || {}).await {
                        Ok(()) => {
                            // Successfully downloaded and installed, restart the app
                            app_handle.restart();
                        }
                        Err(e) => {
                            eprintln!("Download/Install error: {}", e);
                            Err(format!("Failed to download/install update: {}", e))
                        }
                    }
                }
                Ok(None) => Err("No update available".to_string()),
                Err(e) => Err(format!("Update check failed: {}", e)),
            }
        }
        Err(e) => Err(format!("Updater not available: {}", e)),
    }
}

#[tauri::command]
async fn export_data(app_handle: tauri::AppHandle, format: String) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    use std::fs;

    struct SessionData {
        id: i64,
        app_name: String,
        start_time: i64,
        end_time: Option<i64>,
        category: String,
    }

    let sessions = {
        let conn = open_db(&app_handle)?;
        
        let mut stmt = conn.prepare(
            "SELECT s.id, s.app_name, s.start_time, s.end_time, COALESCE(s.category_override, c.category, 'uncategorized') as category 
             FROM sessions s
             LEFT JOIN app_categories c ON s.app_name = c.app_name"
        ).map_err(|e| e.to_string())?;
        
        let rows = stmt.query_map([], |row| {
            Ok(SessionData {
                id: row.get(0)?,
                app_name: row.get(1)?,
                start_time: row.get(2)?,
                end_time: row.get(3)?,
                category: row.get(4)?,
            })
        }).map_err(|e| e.to_string())?;

        let mut data = Vec::new();
        for row in rows {
            data.push(row.map_err(|e| e.to_string())?);
        }
        data
    }; // stmt, rows, and conn are dropped here

    let mut output = String::new();
    
    if format == "csv" {
        output.push_str("ID,App Name,Start Time,End Time,Category\n");
        for s in sessions {
            let safe_app_name = s
                .app_name
                .replace(['\r', '\n'], " ")
                .replace('"', "\"\"");
            let end_time_str = s.end_time.map(|v| v.to_string()).unwrap_or_default();
            output.push_str(&format!("{},\"{}\",{},{},{}\n", s.id, safe_app_name, s.start_time, end_time_str, s.category));
        }
    } else if format == "json" {
        let json_items: Vec<serde_json::Value> = sessions
            .iter()
            .map(|s| {
                serde_json::json!({
                    "id": s.id,
                    "app_name": s.app_name,
                    "start_time": s.start_time,
                    "end_time": s.end_time,
                    "category": s.category,
                })
            })
            .collect();
        output = serde_json::to_string_pretty(&json_items).map_err(|e| e.to_string())?;
    } else {
        return Err("Invalid format".to_string());
    }

    let file_name = format!("kairos_data_export_{}.{}", chrono::Local::now().format("%Y-%m-%d"), format);
    
    let (tx, rx) = tokio::sync::oneshot::channel();
    app_handle
        .dialog()
        .file()
        .set_file_name(file_name)
        .add_filter(if format == "csv" { "CSV" } else { "JSON" }, &[&format])
        .save_file(move |path| {
            let _ = tx.send(path);
        });

    let file_path = rx.await.map_err(|e| e.to_string())?;

    if let Some(path) = file_path {
        if let Some(p) = path.as_path() {
            let path_buf = p.to_path_buf();
            fs::write(&path_buf, output).map_err(|e| e.to_string())?;
            Ok(Some(path_buf.to_string_lossy().to_string()))
        } else {
            Err("Failed to resolve file path".to_string())
        }
    } else {
        Ok(None)
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Initialize Sentry early with a fallback DSN.
    let dsn = std::env::var("SENTRY_DSN")
        .ok()
        .or_else(|| option_env!("SENTRY_DSN").map(|s| s.to_string()))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "https://85ce1aec4ea8b48d5e8416cfba2250f8@o4511383477485568.ingest.de.sentry.io/4511383479648336".to_string());

    let _sentry_guard = sentry::init((dsn.as_str(), sentry::ClientOptions {
        release: sentry::release_name!(),
        send_default_pii: true,
        ..Default::default()
    }));

    // Register a panic hook that scrubs local paths before sending.
    std::panic::set_hook(Box::new(|info| {
        let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
            s.to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            format!("panic: {}", info)
        };
        let scrubbed = scrub_paths(&payload);
        let _ = sentry::capture_message(&scrubbed, sentry::Level::Error);
    }));
    tauri::Builder::default()
        .manage(PowerMonitorState {
            smoothing_mode: Arc::new(Mutex::new(PowerSmoothingMode::Balanced)),
        })
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, None))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .setup(|app| {
            let app_handle = app.handle().clone();
            let power_state = app.state::<PowerMonitorState>().inner().clone();
            
            // Initialize DB early and only enable autostart on very first run
            if let Ok(conn) = init_db(&app_handle) {
                let initialized: Option<String> = conn
                    .query_row(
                        "SELECT value FROM settings WHERE key = 'autostart_initialized'",
                        [],
                        |row| row.get(0),
                    )
                    .ok();
                if initialized.is_none() {
                    let _ = app.autolaunch().enable();
                    let _ = conn.execute(
                        "INSERT OR REPLACE INTO settings (key, value) VALUES ('autostart_initialized', 'true')",
                        [],
                    );
                }
            }
            
            // ── System Tray ──
            let tray_handle = app.handle().clone();
            let show_item = tauri::menu::MenuItem::with_id(app, "show", "Göster", true, None::<&str>)?;
            let quit_item = tauri::menu::MenuItem::with_id(app, "quit", "Çıkış", true, None::<&str>)?;
            let menu = tauri::menu::Menu::with_items(app, &[&show_item, &quit_item])?;
            
            let icon = app.default_window_icon().cloned().unwrap();
            let _tray = tauri::tray::TrayIconBuilder::new()
                .icon(icon)
                .menu(&menu)
                .tooltip("Kairos: Screen Time Tracker")
                .on_menu_event(move |app, event| {
                    match event.id().as_ref() {
                        "show" => {
                            if let Some(window) = app.get_webview_window("main") {
                                let _ = window.show();
                                let _ = window.unminimize();
                                let _ = window.set_focus();
                            }
                        }
                        "quit" => {
                            app.exit(0);
                        }
                        _ => {}
                    }
                })
                .on_tray_icon_event(|tray, event| {
                    if let tauri::tray::TrayIconEvent::DoubleClick { .. } = event {
                        let app = tray.app_handle();
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.unminimize();
                            let _ = window.set_focus();
                        }
                    }
                })
                .build(app)?;

            // ── Close to tray instead of quitting ──
            let window = app.get_webview_window("main").unwrap();
            window.on_window_event(move |event| {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    if let Some(win) = tray_handle.get_webview_window("main") {
                        let _ = win.hide();
                    }
                }
            });

            // Emit normalized power telemetry every 10 seconds while main window is visible.
            spawn_power_emitter(app_handle.clone(), power_state);

            std::thread::spawn(move || {
                let conn = init_db(&app_handle).expect("Failed to initialize DB");
                let mut current_session: Option<CurrentSession> = None;
                let mut last_tick = Utc::now().timestamp();
                let mut ignored_since: Option<i64> = None;
                let mut consecutive_empty_ticks: u32 = 0;
                
                loop {
                    let now = Utc::now().timestamp();

                    // Detect system sleep / hibernation (>30s jump in a 1-3s loop)
                    if now - last_tick > 30 {
                        if let Some(session) = current_session.take() {
                            finalize_session(&conn, session, last_tick);
                        }
                        ignored_since = None;
                        consecutive_empty_ticks = 0;
                        let _ = app_handle.emit("system_sleep_detected", now - last_tick);
                        last_tick = now;
                        std::thread::sleep(Duration::from_secs(1));
                        continue;
                    }

                    let active_window = get_active_window().ok();
                    
                    let mut changed = false;
                    let new_app_name;
                    
                    if let Some(window) = &active_window {
                        consecutive_empty_ticks = 0;
                        let raw_name = &window.app_name;
                        let raw_title = &window.title;
                        
                        if is_lock_screen(raw_name) {
                            if let Some(session) = current_session.take() {
                                finalize_session(&conn, session, last_tick);
                            }
                            ignored_since = None;
                            last_tick = now;
                            std::thread::sleep(Duration::from_secs(1));
                            continue;
                        }
                        
                        if should_ignore_window(raw_name, raw_title) {
                            let since = *ignored_since.get_or_insert(last_tick);
                            if now - since > 15 {
                                if let Some(session) = current_session.take() {
                                    finalize_session(&conn, session, since);
                                }
                            }
                            last_tick = now;
                            std::thread::sleep(Duration::from_secs(1));
                            continue;
                        }
                        
                        ignored_since = None;
                        new_app_name = normalize_app_name(raw_name, raw_title);
                        
                        let existing_category: Option<String> = conn
                            .query_row(
                                "SELECT category FROM app_categories WHERE app_name = ?1",
                                params![&new_app_name],
                                |row| row.get(0),
                            )
                            .ok();

                        let resolved_category = if let Some(cat) = existing_category {
                            cat
                        } else {
                            let auto_category = classify_auto_category(&new_app_name);
                            let _ = conn.execute(
                                "INSERT INTO app_categories (app_name, category) VALUES (?1, ?2)",
                                params![&new_app_name, auto_category],
                            );

                            if auto_category == "uncategorized" {
                                let popup_enabled: bool = conn
                                    .query_row(
                                        "SELECT value FROM settings WHERE key = 'enable_classification_popup'",
                                        [],
                                        |row| row.get::<_, String>(0),
                                    )
                                    .map(|val| val == "true")
                                    .unwrap_or(true);

                                if popup_enabled {
                                    let _ = app_handle.emit("ask_category", AskCategoryPayload { app_name: new_app_name.clone() });
                                }
                            }

                            auto_category.to_string()
                        };

                        let payload = ActiveWindowPayload {
                            title: window.title.clone(),
                            app_name: new_app_name.clone(),
                            category: resolved_category,
                        };
                        let _ = app_handle.emit("active_window", payload);
                    } else {
                        consecutive_empty_ticks += 1;
                        if consecutive_empty_ticks < 3 {
                            last_tick = now;
                            std::thread::sleep(Duration::from_secs(1));
                            continue;
                        }
                        if let Some(session) = current_session.take() {
                            finalize_session(&conn, session, last_tick);
                        }
                        ignored_since = None;
                        last_tick = now;
                        std::thread::sleep(Duration::from_secs(1));
                        continue;
                    }
                    
                    if let Some(session) = &mut current_session {
                        if session.app_name != new_app_name {
                            changed = true;
                        } else {
                            if let Some(window) = &active_window {
                                if session.last_title != window.title {
                                    if session.is_youtube {
                                        let time_spent = now - session.last_title_change;
                                        if time_spent < 60 {
                                            session.short_view_count += 1;
                                        } else if session.short_view_count > 0 {
                                            session.short_view_count -= 1;
                                        }
                                        
                                        if session.short_view_count >= 3 {
                                            session.category_override = Some("distracting".to_string());
                                        }
                                    }
                                    session.last_title = window.title.clone();
                                    session.last_title_change = now;
                                }
                            }

                            // Periodically update DB so current session time is always visible
                            // (Do not mark needs_review until session finalizes to avoid overwriting user resolutions)
                            let duration = now - session.start_time;
                            if duration >= 5 {
                                if let Some(id) = session.db_id {
                                    if session.category_override.is_some() && !session.override_written {
                                        let _ = conn.execute(
                                            "UPDATE sessions
                                             SET end_time = ?1,
                                                 window_title = ?2,
                                                 category_override = COALESCE(category_override, ?3)
                                             WHERE id = ?4",
                                            params![now, session.last_title, session.category_override, id],
                                        );
                                        session.override_written = true;
                                    } else {
                                        let _ = conn.execute(
                                            "UPDATE sessions SET end_time = ?1, window_title = ?2 WHERE id = ?3",
                                            params![now, session.last_title, id],
                                        );
                                    }
                                } else {
                                    let _ = conn.execute(
                                        "INSERT INTO sessions (app_name, start_time, end_time, window_title, category_override, needs_review) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                                        params![session.app_name, session.start_time, now, session.last_title, session.category_override, false],
                                    );
                                    session.db_id = Some(conn.last_insert_rowid());
                                    session.override_written = session.category_override.is_some();
                                }
                            }
                        }
                    } else if !new_app_name.is_empty() {
                        changed = true;
                    }
                    
                    if changed {
                        if let Some(session) = current_session.take() {
                            finalize_session(&conn, session, now);
                        }
                        
                        if !new_app_name.is_empty() {
                            current_session = Some(CurrentSession {
                                is_youtube: new_app_name.to_lowercase().contains("youtube"),
                                app_name: new_app_name,
                                start_time: now,
                                last_title: active_window.as_ref().map(|w| w.title.clone()).unwrap_or_default(),
                                last_title_change: now,
                                short_view_count: 0,
                                category_override: None,
                                needs_review: false,
                                db_id: None,
                                override_written: false,
                            });
                        } else {
                            current_session = None;
                        }
                    }
                    
                    last_tick = now;
                    std::thread::sleep(Duration::from_secs(1));
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![greet, get_sessions, get_today_summary, get_all_apps, set_app_category, get_app_usage, get_app_limits, set_app_limit, delete_app_limit, get_daily_stats, get_weekly_stats, get_monthly_stats, get_stats_for_range, get_range_summary, get_pending_reviews, resolve_review, get_productivity_streak, get_setting, set_setting, get_audio_file, set_power_smoothing_mode, get_power_smoothing_mode, show_stoic_notification, send_desktop_notification, check_update, install_update, export_data, get_sentry_dsn, send_manual_bug_report])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
