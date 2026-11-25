use niri_config::{Config, Modality, NavQuery, NavTable, ScopeLayer};

use super::perf::{InputPerfCollector, PerfModality, PERF_WINDOW_SIZE};

#[test]
fn layered_precedence_global_class_device_profile_app() {
    let kdl = r#"
        gestures {
            touch {
                threshold 30
                bind "3f-swipe-left" intent="column.right"
            }
            device name="Goodix Touch" vendor-product="27c6:0113" {
                touch {
                    bind "3f-swipe-left" intent="workspace.next"
                }
            }
            profile "presentation" {
                touch {
                    bind "3f-swipe-left" intent="overview.toggle"
                }
            }
            app app-id="org.kde.krita" allow-2f-with-stylus=true {
                touch {
                    bind "3f-swipe-left" intent="window.close"
                }
            }
        }
    "#;

    let cfg = Config::parse_mem(kdl).expect("gestures KDL should parse");
    let table = cfg.gestures.build_nav_table().expect("NavTable should validate");

    // 1. Device-class wins over compiled global default
    let b1 = table
        .resolve(Modality::Touch, "3f-swipe-left", &NavQuery::default())
        .unwrap();
    assert_eq!(b1.intent, "column.right");
    assert_eq!(b1.scope.layer, ScopeLayer::DeviceClass);

    // 2. Device (by vendor:product) wins over device-class
    let b2 = table
        .resolve(
            Modality::Touch,
            "3f-swipe-left",
            &NavQuery {
                vendor_product: Some("27c6:0113"),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(b2.intent, "workspace.next");
    assert_eq!(b2.scope.layer, ScopeLayer::Device);

    // 3. Profile wins over device
    let b3 = table
        .resolve(
            Modality::Touch,
            "3f-swipe-left",
            &NavQuery {
                vendor_product: Some("27c6:0113"),
                profile: Some("presentation"),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(b3.intent, "overview.toggle");
    assert_eq!(b3.scope.layer, ScopeLayer::Profile);

    // 4. App-id wins over profile, device, device-class, and global
    let b4 = table
        .resolve(
            Modality::Touch,
            "3f-swipe-left",
            &NavQuery {
                vendor_product: Some("27c6:0113"),
                profile: Some("presentation"),
                app_id: Some("org.kde.krita"),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(b4.intent, "window.close");
    assert_eq!(b4.scope.layer, ScopeLayer::AppId);
    assert_eq!(
        b4.precedence_chain,
        vec![
            "global",
            "device-class:touch",
            "device:Goodix Touch (27c6:0113)",
            "profile:presentation",
            "app-id:org.kde.krita",
        ]
    );
    assert!(table
        .settings
        .allow_2f_with_stylus_apps
        .contains(&"org.kde.krita".to_string()));
}

#[test]
fn transactional_reload_rejects_unknown_intent_and_keeps_last_good() {
    let mut active = NavTable::compiled_defaults();
    let original_len = active.rules.len();

    let bad_kdl = r#"
        gestures {
            touch {
                bind "3f-swipe-left" intent="nonexistent.intent"
            }
        }
    "#;
    let bad_cfg = Config::parse_mem(bad_kdl).expect("KDL syntax is valid");
    let res = bad_cfg.gestures.build_nav_table();
    assert!(res.is_err(), "unknown intent without custom action must fail validation");

    // Simulate transactional reload: keep `active` unchanged on Err
    if let Ok(candidate) = res {
        active = candidate;
    }
    assert_eq!(active.rules.len(), original_len);
    let resolved = active
        .resolve(Modality::Touch, "3f-swipe-left", &NavQuery::default())
        .unwrap();
    assert_eq!(resolved.intent, "column.right");
}

#[test]
fn perf_ringbuffer_computes_percentiles_and_wraps() {
    let perf = InputPerfCollector::new();
    for i in 1..=(PERF_WINDOW_SIZE as u64 + 100) {
        perf.record_us(PerfModality::Touch, i);
    }
    perf.record_us(PerfModality::IpcIntent, 250);
    perf.record_us(PerfModality::IpcIntent, 750);

    let stats = perf.snapshot();
    assert_eq!(stats.window_size, PERF_WINDOW_SIZE);

    let touch = &stats.modalities["touch"];
    assert_eq!(touch.samples, PERF_WINDOW_SIZE as u64 + 100);
    assert!(touch.p50_us > 0);
    assert!(touch.p95_us >= touch.p50_us);
    assert!(touch.p99_us >= touch.p95_us);
    assert_eq!(touch.max_us, PERF_WINDOW_SIZE as u64 + 100);

    let ipc = &stats.modalities["ipc_intent"];
    assert_eq!(ipc.samples, 2);
    assert_eq!(ipc.p50_us, 250);
    assert_eq!(ipc.max_us, 750);
}

#[test]
fn intent_resolution_and_nav_json_export() {
    let table = NavTable::compiled_defaults();
    let action = table.resolve_intent_action("overview.toggle", &NavQuery::default(), None);
    assert_eq!(action, Some(niri_config::Action::ToggleOverview));

    let nav_json = table.to_nav_json("default");
    assert_eq!(nav_json.version, 1);
    assert_eq!(nav_json.active_profile, "default");
    assert!(nav_json.intents.contains_key("overview.toggle"));
    assert!(!nav_json.bindings.is_empty());

    let tmp_dir = std::env::temp_dir().join(format!("nori_nav_test_{}", std::process::id()));
    let path = tmp_dir.join("nav.json");
    niri_config::write_nav_json_atomic(&path, &nav_json).expect("atomic write should succeed");
    let raw = std::fs::read_to_string(&path).unwrap();
    let parsed: niri_config::NavJson = serde_json::from_str(&raw).unwrap();
    assert_eq!(parsed.active_profile, "default");
    assert_eq!(parsed.bindings.len(), nav_json.bindings.len());
    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn parses_repo_gestures_kdl() {
    let gestures_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../system/configuration/config/niri/gestures.kdl");
    if gestures_path.exists() {
        let content = std::fs::read_to_string(&gestures_path).unwrap();
        let cfg = Config::parse_mem(&content).expect("repo gestures.kdl must parse cleanly");
        let table = cfg
            .gestures
            .build_nav_table()
            .expect("repo gestures.kdl must validate into NavTable");
        assert!(!table.rules.is_empty());
        assert!(!table.settings.allow_2f_with_stylus_apps.is_empty());
    }
}
