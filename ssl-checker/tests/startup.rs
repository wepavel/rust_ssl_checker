use std::{
    env, fs,
    process::{self, Command},
};

#[test]
fn single_shot_flushes_daily_log_and_respects_app_overrides() -> std::io::Result<()> {
    let directory = env::temp_dir().join(format!("ssl-checker-test-{}", process::id()));
    fs::create_dir(&directory)?;
    fs::write(
        directory.join("checker.yml"),
        "check_interval_hours: 24\n\
         sources: {}\n\
         notifiers: {}\n\
         log_config:\n  log_level: error\n  log_file: logs/checker.log\n  extra_directives: ['ssl_checker=warn']\n",
    )?;

    let mut checker = Command::new(env!("CARGO_BIN_EXE_ssl-checker"));
    for (key, _) in env::vars_os() {
        if key.to_string_lossy().to_ascii_uppercase().starts_with("APP.") {
            checker.env_remove(key);
        }
    }
    let output = checker
        .current_dir(&directory)
        .env("CONFIG_PATH", "checker.yml")
        .env("APP.LOG_CONFIG.USE_COLOR", "true")
        .env("APP.LOG_CONFIG.LOG_LEVEL", "info")
        .arg("single_shot")
        .output()?;
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.contains("MainApp"), "{stdout}");
    assert!(stdout.contains("\x1b["), "{stdout}");

    let log_file = fs::read_dir(directory.join("logs"))?.next().unwrap()?;
    assert!(log_file.file_name().to_string_lossy().ends_with(".checker.log"));
    let log = fs::read_to_string(log_file.path())?;
    assert!(log.contains("[DomainCheckerService] WARN:"), "{log}");
    assert!(!log.contains('\x1b'), "{log}");
    assert_eq!(log.lines().count(), 1, "{log}");
    fs::remove_dir_all(directory)?;
    Ok(())
}
