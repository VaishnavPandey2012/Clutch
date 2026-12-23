//! Smoke test the read-only integrations without changing the desktop or invoking a player.
#[cfg(any(windows, target_os = "linux"))]
#[test]
fn native_sample_detects_this_executable_and_measures_physical_memory() {
    use clutch_platform::Platform;
    let executable = std::env::current_exe().unwrap();
    let basename = executable.file_name().unwrap().to_str().unwrap();
    let known = [("Clutch integration test".to_owned(), basename.to_owned())];
    let mut monitor = Platform::new();
    let sample = monitor.poll(&known, true);
    assert_eq!(sample.detection_error, None);
    assert_eq!(sample.game.as_deref(), Some("Clutch integration test"));
    assert!(sample.ram.is_some_and(|ram| (0.0..=100.0).contains(&ram)));
    assert!(sample.memory_gb.is_some_and(|total| total > 0.0));
    let second = monitor.poll(&known, false);
    assert!(second.game.is_none());
}
