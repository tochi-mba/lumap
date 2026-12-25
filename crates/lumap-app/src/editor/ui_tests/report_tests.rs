//! Help, Save a report: the last run's logs and the verdict on it, in one folder.

use super::*;

#[test]
fn help_saves_a_report_on_the_last_run_and_says_where() {
    let _guard = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let logs = dir.path().join("logs");
    std::fs::create_dir_all(&logs).unwrap();
    let run = "20261220-032000-4711";
    let line = |ms: u32, event: &str, more: &str| {
        format!(
            "{{\"t\":\"2026-12-20T03:20:00.{ms:03}Z\",\"run\":\"{run}\",\"ms\":{ms},\"frame\":1,\
             \"level\":\"INFO\",\"part\":\"lumap::logging\",\"thread\":\"main\",\
             \"event\":\"{event}\",\"msg\":\"{event}\"{more}}}"
        )
    };
    std::fs::write(
        logs.join(format!("lumap-{run}.jsonl")),
        [
            line(
                5,
                "run.started",
                ",\"kind\":\"editor\",\"version\":\"0.16.0\"",
            ),
            line(900, "run.ended", ",\"ok\":true"),
        ]
        .join("\n"),
    )
    .unwrap();
    std::fs::write(logs.join(format!("lumap-{run}.log")), "text\n").unwrap();
    crate::logging::use_dir(Some(logs));
    let mut h = harness(Editor::new(demo_project(), None));
    click(&mut h, "Menu");
    menu(&mut h, "Help", "Save a report");
    // The folder was settled when the item was chosen; the report is saved on a thread.
    crate::logging::use_dir(None);
    for _ in 0..500 {
        if h.state().panels.report.is_none() {
            break;
        }
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(
        h.state().panels.report.is_none(),
        "the report was never saved"
    );
    let said: Vec<String> = h
        .state()
        .panels
        .toasts
        .iter()
        .map(|t| t.text.clone())
        .collect();
    assert_eq!(h.state().panels.error, None, "{said:?}");
    assert!(
        said.iter()
            .any(|t| t == &format!("Report saved: lumap-report-{run}")),
        "{said:?}"
    );
    let report = dir
        .path()
        .join("reports")
        .join(format!("lumap-report-{run}"));
    let verdict = std::fs::read_to_string(report.join("verdict.txt")).unwrap();
    assert!(verdict.contains("ended cleanly"), "{verdict}");
    assert!(report.join(format!("lumap-{run}.jsonl")).exists());
}
