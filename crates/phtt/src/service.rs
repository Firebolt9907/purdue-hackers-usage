//! Per-user background service: rendering (pure) and installing (through `System`).

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

pub const SYSTEMD_UNIT: &str = "phtt.service";
pub const LAUNCHD_LABEL: &str = "com.phtokentracker.phtt";
pub const TASK_NAME: &str = "phtt";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Linux,
    Macos,
    Windows,
}

impl Platform {
    pub fn current() -> Platform {
        if cfg!(target_os = "macos") {
            Platform::Macos
        } else if cfg!(windows) {
            Platform::Windows
        } else {
            Platform::Linux
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Platform::Linux => "linux",
            Platform::Macos => "macos",
            Platform::Windows => "windows",
        }
    }
}

/// Everything the service definitions depend on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceSpec {
    pub exe: PathBuf,
    /// Passed as `--config-dir` when the user chose a non-default location.
    pub config_dir: Option<PathBuf>,
    pub log_dir: PathBuf,
    /// Directory holding per-user systemd units or LaunchAgents.
    pub unit_dir: PathBuf,
    /// Where the Windows task definition is written before `schtasks` imports it.
    pub task_xml: PathBuf,
    /// `DOMAIN\user`, required by a per-user logon trigger on Windows.
    pub windows_user: String,
    /// Numeric uid for `launchctl` domains on macOS.
    pub uid: String,
}

impl ServiceSpec {
    pub fn args(&self) -> Vec<String> {
        let mut args = Vec::new();
        if let Some(dir) = &self.config_dir {
            args.push("--config-dir".to_string());
            args.push(dir.display().to_string());
        }
        args.push("run".to_string());
        args
    }

    pub fn unit_file(&self, platform: Platform) -> PathBuf {
        match platform {
            Platform::Linux => self.unit_dir.join(SYSTEMD_UNIT),
            Platform::Macos => self.unit_dir.join(format!("{LAUNCHD_LABEL}.plist")),
            Platform::Windows => self.task_xml.clone(),
        }
    }
}

pub fn render_systemd_unit(spec: &ServiceSpec) -> String {
    let exec: Vec<String> = std::iter::once(spec.exe.display().to_string())
        .chain(spec.args())
        .map(|a| systemd_quote(&a))
        .collect();
    format!(
        "[Unit]\n\
         Description=Purdue Hackers Usage collector\n\
         After=network-online.target\n\
         Wants=network-online.target\n\
         \n\
         [Service]\n\
         Type=simple\n\
         ExecStart={}\n\
         Restart=on-failure\n\
         RestartSec=10\n\
         \n\
         [Install]\n\
         WantedBy=default.target\n",
        exec.join(" ")
    )
}

pub fn render_launchd_plist(spec: &ServiceSpec) -> String {
    let args: String = std::iter::once(spec.exe.display().to_string())
        .chain(spec.args())
        .map(|a| format!("    <string>{}</string>\n", xml_escape(&a)))
        .collect();
    let log = xml_escape(&spec.log_dir.join("launchd.log").display().to_string());
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n\
         <dict>\n\
         \x20 <key>Label</key>\n\
         \x20 <string>{LAUNCHD_LABEL}</string>\n\
         \x20 <key>ProgramArguments</key>\n\
         \x20 <array>\n\
         {args}\
         \x20 </array>\n\
         \x20 <key>RunAtLoad</key>\n\
         \x20 <true/>\n\
         \x20 <key>KeepAlive</key>\n\
         \x20 <true/>\n\
         \x20 <key>ProcessType</key>\n\
         \x20 <string>Background</string>\n\
         \x20 <key>StandardOutPath</key>\n\
         \x20 <string>{log}</string>\n\
         \x20 <key>StandardErrorPath</key>\n\
         \x20 <string>{log}</string>\n\
         </dict>\n\
         </plist>\n"
    )
}

pub fn render_task_xml(spec: &ServiceSpec) -> String {
    let user = xml_escape(&spec.windows_user);
    let command = xml_escape(&spec.exe.display().to_string());
    let arguments: Vec<String> = spec.args().iter().map(|a| windows_quote(a)).collect();
    let arguments = xml_escape(&arguments.join(" "));
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-16\"?>\n\
         <Task version=\"1.2\" xmlns=\"http://schemas.microsoft.com/windows/2004/02/mit/task\">\n\
         \x20 <RegistrationInfo>\n\
         \x20   <Description>Purdue Hackers Usage collector</Description>\n\
         \x20 </RegistrationInfo>\n\
         \x20 <Triggers>\n\
         \x20   <LogonTrigger>\n\
         \x20     <Enabled>true</Enabled>\n\
         \x20     <UserId>{user}</UserId>\n\
         \x20   </LogonTrigger>\n\
         \x20 </Triggers>\n\
         \x20 <Principals>\n\
         \x20   <Principal id=\"Author\">\n\
         \x20     <UserId>{user}</UserId>\n\
         \x20     <LogonType>InteractiveToken</LogonType>\n\
         \x20     <RunLevel>LeastPrivilege</RunLevel>\n\
         \x20   </Principal>\n\
         \x20 </Principals>\n\
         \x20 <Settings>\n\
         \x20   <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>\n\
         \x20   <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>\n\
         \x20   <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>\n\
         \x20   <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>\n\
         \x20   <Hidden>true</Hidden>\n\
         \x20   <RestartOnFailure>\n\
         \x20     <Interval>PT1M</Interval>\n\
         \x20     <Count>999</Count>\n\
         \x20   </RestartOnFailure>\n\
         \x20 </Settings>\n\
         \x20 <Actions Context=\"Author\">\n\
         \x20   <Exec>\n\
         \x20     <Command>{command}</Command>\n\
         \x20     <Arguments>{arguments}</Arguments>\n\
         \x20   </Exec>\n\
         \x20 </Actions>\n\
         </Task>\n"
    )
}

/// `schtasks /XML` reads UTF-16 with a byte order mark reliably; UTF-8 only sometimes.
fn utf16le_with_bom(text: &str) -> Vec<u8> {
    let mut bytes = vec![0xFF, 0xFE];
    for unit in text.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    bytes
}

fn systemd_quote(arg: &str) -> String {
    let escaped = arg.replace('%', "%%");
    if escaped
        .chars()
        .any(|c| c.is_whitespace() || c == '"' || c == '\\' || c == '\'')
    {
        format!("\"{}\"", escaped.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        escaped
    }
}

fn windows_quote(arg: &str) -> String {
    if arg.contains(' ') || arg.contains('\t') {
        format!("\"{arg}\"")
    } else {
        arg.to_string()
    }
}

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// One side effect of a service operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Write {
        path: PathBuf,
        contents: Vec<u8>,
    },
    Remove(PathBuf),
    Run(Vec<String>),
    /// Run, and carry on if it fails (stopping a service that is not running, and so on).
    TryRun(Vec<String>),
}

fn cmd(args: &[&str]) -> Vec<String> {
    args.iter().map(|s| s.to_string()).collect()
}

pub fn install_plan(platform: Platform, spec: &ServiceSpec) -> Vec<Step> {
    match platform {
        Platform::Linux => vec![
            Step::Write {
                path: spec.unit_file(platform),
                contents: render_systemd_unit(spec).into_bytes(),
            },
            Step::Run(cmd(&["systemctl", "--user", "daemon-reload"])),
            Step::Run(cmd(&["systemctl", "--user", "enable", SYSTEMD_UNIT])),
            Step::Run(cmd(&["systemctl", "--user", "restart", SYSTEMD_UNIT])),
        ],
        Platform::Macos => {
            let domain = format!("gui/{}", spec.uid);
            let plist = spec.unit_file(platform);
            vec![
                Step::Write {
                    path: plist.clone(),
                    contents: render_launchd_plist(spec).into_bytes(),
                },
                Step::TryRun(cmd(&[
                    "launchctl",
                    "bootout",
                    &format!("{domain}/{LAUNCHD_LABEL}"),
                ])),
                Step::Run(cmd(&[
                    "launchctl",
                    "bootstrap",
                    &domain,
                    &plist.display().to_string(),
                ])),
            ]
        }
        Platform::Windows => {
            let xml = spec.unit_file(platform);
            vec![
                Step::Write {
                    path: xml.clone(),
                    contents: utf16le_with_bom(&render_task_xml(spec)),
                },
                Step::Run(cmd(&[
                    "schtasks",
                    "/Create",
                    "/TN",
                    TASK_NAME,
                    "/XML",
                    &xml.display().to_string(),
                    "/F",
                ])),
                Step::TryRun(cmd(&["schtasks", "/End", "/TN", TASK_NAME])),
                Step::Run(cmd(&["schtasks", "/Run", "/TN", TASK_NAME])),
            ]
        }
    }
}

pub fn uninstall_plan(platform: Platform, spec: &ServiceSpec) -> Vec<Step> {
    match platform {
        Platform::Linux => vec![
            Step::TryRun(cmd(&[
                "systemctl",
                "--user",
                "disable",
                "--now",
                SYSTEMD_UNIT,
            ])),
            Step::Remove(spec.unit_file(platform)),
            Step::TryRun(cmd(&["systemctl", "--user", "daemon-reload"])),
        ],
        Platform::Macos => vec![
            Step::TryRun(cmd(&[
                "launchctl",
                "bootout",
                &format!("gui/{}/{LAUNCHD_LABEL}", spec.uid),
            ])),
            Step::Remove(spec.unit_file(platform)),
        ],
        Platform::Windows => vec![
            Step::TryRun(cmd(&["schtasks", "/End", "/TN", TASK_NAME])),
            Step::TryRun(cmd(&["schtasks", "/Delete", "/TN", TASK_NAME, "/F"])),
            Step::Remove(spec.unit_file(platform)),
        ],
    }
}

pub fn restart_plan(platform: Platform, spec: &ServiceSpec) -> Vec<Step> {
    match platform {
        Platform::Linux => vec![Step::TryRun(cmd(&[
            "systemctl",
            "--user",
            "try-restart",
            SYSTEMD_UNIT,
        ]))],
        Platform::Macos => vec![Step::TryRun(cmd(&[
            "launchctl",
            "kickstart",
            "-k",
            &format!("gui/{}/{LAUNCHD_LABEL}", spec.uid),
        ]))],
        Platform::Windows => vec![
            Step::TryRun(cmd(&["schtasks", "/End", "/TN", TASK_NAME])),
            Step::TryRun(cmd(&["schtasks", "/Run", "/TN", TASK_NAME])),
        ],
    }
}

/// Read-only command that tells whether the service manager is usable at all.
pub fn manager_probe(platform: Platform) -> Vec<String> {
    match platform {
        Platform::Linux => cmd(&["systemctl", "--user", "show-environment"]),
        Platform::Macos => cmd(&["launchctl", "version"]),
        Platform::Windows => cmd(&["schtasks", "/Query", "/TN", "\\"]),
    }
}

/// Read-only command whose success means the service is running.
pub fn state_probe(platform: Platform, spec: &ServiceSpec) -> Vec<String> {
    match platform {
        Platform::Linux => cmd(&["systemctl", "--user", "is-active", SYSTEMD_UNIT]),
        Platform::Macos => cmd(&[
            "launchctl",
            "print",
            &format!("gui/{}/{LAUNCHD_LABEL}", spec.uid),
        ]),
        Platform::Windows => cmd(&["schtasks", "/Query", "/TN", TASK_NAME]),
    }
}

/// How to keep the collector running where no user service manager exists.
pub fn manual_supervision_help(spec: &ServiceSpec) -> String {
    let mut run = vec![spec.exe.display().to_string()];
    run.extend(spec.args());
    let run = run.join(" ");
    format!(
        "No usable per-user service manager was found (common in containers and WSL without systemd).\n\
         Keep `{run}` running with whatever supervises processes here, for example:\n\
         \x20 nohup {run} >> {log} 2>&1 &\n\
         \x20 crontab line: @reboot {run}\n\
         \x20 container: make `{run}` the supervised command\n\
         It is safe to start it more than once; extra copies do no harm but are not needed.",
        log = spec.log_dir.join("phtt.out").display()
    )
}

/// Side effects of the service manager. The real one runs commands; `--dry-run` prints them;
/// tests record them.
pub trait System: Send + Sync {
    fn write(&self, path: &Path, contents: &[u8]) -> Result<()>;
    fn remove(&self, path: &Path) -> Result<()>;
    /// Runs a command that changes the system. Returns its combined output on success.
    fn run(&self, argv: &[String]) -> Result<String>;
    /// Runs a command that only reads, even in a dry run. `None` when it fails or is missing.
    fn query(&self, argv: &[String]) -> Option<String>;
    fn open_url(&self, url: &str);
}

pub fn execute(sys: &dyn System, steps: &[Step]) -> Result<()> {
    for step in steps {
        match step {
            Step::Write { path, contents } => sys.write(path, contents)?,
            Step::Remove(path) => sys.remove(path)?,
            Step::Run(argv) => {
                sys.run(argv)?;
            }
            Step::TryRun(argv) => {
                let _ = sys.run(argv);
            }
        }
    }
    Ok(())
}

pub struct RealSystem;

impl System for RealSystem {
    fn write(&self, path: &Path, contents: &[u8]) -> Result<()> {
        crate::paths::write_atomic(path, contents, false)
    }

    fn remove(&self, path: &Path) -> Result<()> {
        match std::fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }

    fn run(&self, argv: &[String]) -> Result<String> {
        let out = std::process::Command::new(&argv[0])
            .args(&argv[1..])
            .output()
            .with_context(|| format!("cannot run {}", argv[0]))?;
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        if !out.status.success() {
            bail!("`{}` failed: {}", argv.join(" "), text.trim());
        }
        Ok(text)
    }

    fn query(&self, argv: &[String]) -> Option<String> {
        let out = std::process::Command::new(&argv[0])
            .args(&argv[1..])
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    }

    fn open_url(&self, url: &str) {
        let argv: Vec<&str> = match Platform::current() {
            Platform::Linux => vec!["xdg-open", url],
            Platform::Macos => vec!["open", url],
            Platform::Windows => vec!["cmd", "/c", "start", "", url],
        };
        let _ = std::process::Command::new(argv[0])
            .args(&argv[1..])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
    }
}

/// Prints what would change and changes nothing. Read-only queries still run.
pub struct DryRunSystem;

impl System for DryRunSystem {
    fn write(&self, path: &Path, contents: &[u8]) -> Result<()> {
        println!(
            "  would write {} ({} bytes)",
            path.display(),
            contents.len()
        );
        Ok(())
    }

    fn remove(&self, path: &Path) -> Result<()> {
        println!("  would remove {}", path.display());
        Ok(())
    }

    fn run(&self, argv: &[String]) -> Result<String> {
        println!("  would run: {}", argv.join(" "));
        Ok(String::new())
    }

    fn query(&self, argv: &[String]) -> Option<String> {
        RealSystem.query(argv)
    }

    fn open_url(&self, url: &str) {
        println!("  would open {url}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> ServiceSpec {
        ServiceSpec {
            exe: PathBuf::from("/home/u/.local/bin/phtt"),
            config_dir: None,
            log_dir: PathBuf::from("/home/u/.local/state/phtokentracker/logs"),
            unit_dir: PathBuf::from("/home/u/.config/systemd/user"),
            task_xml: PathBuf::from(
                "C:\\Users\\u\\AppData\\Roaming\\phtokentracker\\phtt-task.xml",
            ),
            windows_user: "PC\\u".into(),
            uid: "501".into(),
        }
    }

    #[test]
    fn systemd_unit_runs_the_collector_and_restarts_on_failure() {
        let unit = render_systemd_unit(&spec());
        assert!(unit.contains("ExecStart=/home/u/.local/bin/phtt run\n"));
        assert!(unit.contains("Restart=on-failure"));
        assert!(unit.contains("WantedBy=default.target"));
    }

    #[test]
    fn systemd_unit_quotes_spaces_and_keeps_the_config_override() {
        let mut s = spec();
        s.exe = PathBuf::from("/opt/my tools/phtt");
        s.config_dir = Some(PathBuf::from("/data/100%/ph"));
        let unit = render_systemd_unit(&s);
        assert!(
            unit.contains("ExecStart=\"/opt/my tools/phtt\" --config-dir /data/100%%/ph run\n"),
            "{unit}"
        );
    }

    #[test]
    fn launchd_plist_keeps_the_agent_alive() {
        let mut s = spec();
        s.exe = PathBuf::from("/Users/a&b/phtt");
        let plist = render_launchd_plist(&s);
        assert!(plist.contains("<string>com.phtokentracker.phtt</string>"));
        assert!(plist.contains("<string>/Users/a&amp;b/phtt</string>\n    <string>run</string>"));
        assert!(plist.contains("<key>RunAtLoad</key>\n  <true/>"));
        assert!(plist.contains("<key>KeepAlive</key>\n  <true/>"));
    }

    #[test]
    fn task_xml_is_a_per_user_logon_task_without_elevation() {
        let mut s = spec();
        s.exe = PathBuf::from("C:\\Program Files\\phtt\\phtt.exe");
        s.config_dir = Some(PathBuf::from("D:\\ph home"));
        let xml = render_task_xml(&s);
        assert!(xml.contains(
            "<LogonTrigger>\n      <Enabled>true</Enabled>\n      <UserId>PC\\u</UserId>"
        ));
        assert!(xml.contains("<RunLevel>LeastPrivilege</RunLevel>"));
        assert!(xml.contains("<Command>C:\\Program Files\\phtt\\phtt.exe</Command>"));
        assert!(xml.contains("<Arguments>--config-dir &quot;D:\\ph home&quot; run</Arguments>"));
        let bytes = utf16le_with_bom(&xml);
        assert_eq!(&bytes[..4], &[0xFF, 0xFE, b'<', 0]);
    }

    #[test]
    fn linux_install_writes_the_unit_then_enables_and_restarts() {
        let steps = install_plan(Platform::Linux, &spec());
        assert!(
            matches!(&steps[0], Step::Write { path, .. } if path.ends_with("systemd/user/phtt.service"))
        );
        assert_eq!(
            steps.last(),
            Some(&Step::Run(cmd(&[
                "systemctl",
                "--user",
                "restart",
                "phtt.service"
            ])))
        );
    }
}
