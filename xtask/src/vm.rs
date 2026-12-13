//! Reference VMs: Windows XP and Vista under QEMU/KVM, with lossless screenshots and
//! scripted input (docs/testing.md). The owner installs the guest OS from their own ISO;
//! this module only creates the disks, starts QEMU and talks to it over QMP.
//!
//! Linux only: it uses a Unix QMP socket and `/proc` for liveness.

#[cfg(not(target_os = "linux"))]
pub fn run(_args: &[String]) -> crate::Result {
    Err("cargo xtask vm is Linux-only: it needs QEMU/KVM and a Unix QMP socket".into())
}

#[cfg(target_os = "linux")]
pub use imp::run;

#[cfg(target_os = "linux")]
mod imp {
    use std::{
        env, fs,
        io::{BufRead as _, BufReader, Write as _},
        net::Shutdown,
        os::unix::{net::UnixStream, process::CommandExt as _},
        path::{Path, PathBuf},
        process::{Child, Command, Stdio},
        thread,
        time::{Duration, Instant},
    };

    use crate::{Result, target_dir};

    const USAGE: &str = "\
usage: cargo xtask vm <command> [options]   (Linux only)

commands:
  create <xp|vista> --iso <path>
          create target/vm/<guest>/disk.qcow2 (XP 16 GB, Vista 40 GB) and record the
          installer ISO path. The owner supplies the ISO; nothing is downloaded.
  start <xp|vista> [--install] [--headless] [--cdrom <iso>] [--share <dir>] [--net]
          [--vga <qxl|cirrus|std|vmware>] [--fresh]
          boot with KVM (2 vCPUs, XP 1 GB / Vista 2 GB), a QMP socket at
          target/vm/<guest>/qmp.sock, IDE disk, QXL display and a USB tablet.
          --install boots from the recorded ISO; --cdrom attaches a driver CD;
          --share exposes a host directory as a FAT disk (for the driver files);
          --net adds user-mode networking (off by default). --vga cirrus is the
          no-driver fallback for XP (24-bit, 1024x768); QXL is the default.
          If the guest was suspended, it resumes with `-loadvm bevel-suspend`
          and the device model recorded at suspend (pass --fresh to ignore and
          discard the saved state and boot normally).
  shot <xp|vista> <out.png>
          lossless QMP screendump of the guest framebuffer
  input <xp|vista> <action>...
          script absolute pointer and keyboard input:
            move <x> <y>            guest pixel coordinates, tablet 0..32767 scale
            click [left|right|middle]
            key <qcode>...          e.g. `key alt f4`; qcode names or one character
            type <text>             US keyboard layout; quote text with spaces
  stop <xp|vista> [--timeout <seconds>]
          ACPI power button, then QMP quit if the guest has not stopped; on a
          suspended guest this discards the saved state
  suspend <xp|vista>
          pause the guest, save its full state into disk.qcow2 as the internal
          snapshot `bevel-suspend` (replacing the previous one), then quit QEMU
          so it uses no CPU or RAM; removable media (CD-ROM/floppy) is ejected
          first and the guest is left running if saving fails. Writes a
          `suspended` marker in the VM directory; `vm start` resumes from it.
  driver <xp|vista> [--out <dir>] [--force]
          download the pinned official QXL 0.1-21 XPDM package (SHA-256 checked)
          and extract its XP/Vista x86 driver into target/vm/drivers/<guest>/

environment:
  BEVEL_VM_DIR     VM directory (default: <target>/vm); set it when the VMs live
                   elsewhere, e.g. BEVEL_VM_DIR=~/VMs/bevel
  BEVEL_VM_DISPLAY display backend for `start` (default: gtk; `sdl` or `none` also work)

a suspended guest keeps its open desktop, so captures can continue after a resume.";

    /// The internal qcow2 snapshot that `vm suspend` writes and `vm start` loads. The same tag
    /// is overwritten on every suspend (and deleted after a successful resume), so repeated
    /// suspend/resume cycles do not accumulate snapshots in the disk image.
    const SUSPEND_TAG: &str = "bevel-suspend";

    /// The last official QXL archive that ships `qxl_xp_x86.zip`. Its INF has both
    /// `[q.NTx86]` (XP) and `[q.NTx86.6.0]` (Vista) sections, so one package covers both.
    /// qxl-0.1-24 and later no longer publish a `qxl_xp_x86.zip`.
    const QXL_DRIVER_VERSION: &str = "qxl-0.1-21";
    const QXL_DRIVER_URL: &str =
        "https://www.spice-space.org/download/windows/qxl/qxl-0.1-21/qxl_xp_x86.zip";
    const QXL_DRIVER_ARCHIVE: &str = "qxl_xp_x86-0.1-21.zip";
    const QXL_DRIVER_SHA256: &str =
        "5c0be47dc955da42a07c07d8e413b8d37203391d1a39944b247975fa84c71d2c";
    const QXL_DRIVER_FILES: &[&str] = &["qxl.inf", "qxl.sys", "qxldd.dll", "qxl.cat"];

    pub fn run(args: &[String]) -> Result {
        match args
            .split_first()
            .map(|(command, rest)| (command.as_str(), rest))
        {
            Some(("create", rest)) => create(rest),
            Some(("start", rest)) => start(rest),
            Some(("shot", rest)) => shot(rest),
            Some(("input", rest)) => input(rest),
            Some(("stop", rest)) => stop(rest),
            Some(("suspend", rest)) => suspend(rest),
            Some(("driver", rest)) => driver(rest),
            Some(("-h" | "--help" | "help", _)) => {
                println!("{USAGE}");
                Ok(())
            }
            _ => Err(USAGE.into()),
        }
    }

    #[derive(Clone, Copy)]
    enum Guest {
        Xp,
        Vista,
    }

    impl Guest {
        fn parse(name: &str) -> Result<Self> {
            match name {
                "xp" => Ok(Self::Xp),
                "vista" => Ok(Self::Vista),
                other => Err(format!("unknown guest `{other}` (expected `xp` or `vista`)").into()),
            }
        }

        fn name(self) -> &'static str {
            match self {
                Self::Xp => "xp",
                Self::Vista => "vista",
            }
        }

        fn ram_mb(self) -> u32 {
            match self {
                Self::Xp => 1024,
                Self::Vista => 2048,
            }
        }

        fn disk_size(self) -> &'static str {
            match self {
                Self::Xp => "16G",
                Self::Vista => "40G",
            }
        }
    }

    struct Vm {
        guest: Guest,
        dir: PathBuf,
    }

    impl Vm {
        fn new(guest: Guest) -> Result<Self> {
            Ok(Self {
                guest,
                dir: vm_root()?.join(guest.name()),
            })
        }

        fn load(name: &str) -> Result<Self> {
            let guest = Guest::parse(name)?;
            let vm = Self::new(guest)?;
            if !vm.dir.is_dir() {
                return Err(format!(
                    "no {} VM at {}; run `cargo xtask vm create {} --iso <path>` first",
                    guest.name(),
                    vm.dir.display(),
                    guest.name()
                )
                .into());
            }
            Ok(vm)
        }

        fn disk(&self) -> PathBuf {
            self.dir.join("disk.qcow2")
        }

        fn config(&self) -> PathBuf {
            self.dir.join("config")
        }

        fn qmp(&self) -> PathBuf {
            self.dir.join("qmp.sock")
        }

        fn pid(&self) -> PathBuf {
            self.dir.join("qemu.pid")
        }

        fn log(&self) -> PathBuf {
            self.dir.join("qemu.log")
        }

        /// Written by `vm suspend` once QEMU has exited; its presence means a resumable state
        /// is in the `bevel-suspend` qcow2 snapshot. `vm start` removes it.
        fn marker(&self) -> PathBuf {
            self.dir.join("suspended")
        }
    }

    fn vm_root() -> Result<PathBuf> {
        let root = env::var_os("BEVEL_VM_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| target_dir().join("vm"));
        absolute(&root)
    }

    fn absolute(path: &Path) -> Result<PathBuf> {
        if path.is_absolute() {
            Ok(path.to_path_buf())
        } else {
            Ok(env::current_dir()?.join(path))
        }
    }

    fn create(args: &[String]) -> Result {
        let mut rest = args.iter();
        let name = rest
            .next()
            .ok_or("usage: cargo xtask vm create <xp|vista> --iso <path>")?;
        let guest = Guest::parse(name)?;
        let mut iso = None;
        while let Some(arg) = rest.next() {
            match arg.as_str() {
                "--iso" => {
                    iso = Some(PathBuf::from(rest.next().ok_or("--iso needs a path")?));
                }
                other => return Err(format!("unexpected `{other}`\n\n{USAGE}").into()),
            }
        }
        let iso = iso.ok_or("vm create needs --iso <path>")?;
        let iso = iso
            .canonicalize()
            .map_err(|error| format!("{}: {error}", iso.display()))?;
        if !iso.is_file() {
            return Err(format!("{} is not a file", iso.display()).into());
        }

        let vm = Vm::new(guest)?;
        if vm.disk().exists() {
            return Err(format!(
                "{} already exists; delete {} to start over",
                vm.disk().display(),
                vm.dir.display()
            )
            .into());
        }
        fs::create_dir_all(&vm.dir)?;

        let status = Command::new("qemu-img")
            .args(["create", "-f", "qcow2"])
            .arg(vm.disk())
            .arg(guest.disk_size())
            .status()
            .map_err(|error| format!("qemu-img: {error} (install qemu-desktop)"))?;
        if !status.success() {
            return Err(format!("qemu-img create failed with {status}").into());
        }

        // Machine-local paths only. target/ is git-ignored, so ISO paths never enter git.
        fs::write(
            vm.config(),
            format!(
                "# bevel reference VM (docs/testing.md). Paths are machine-local.\n\
                 guest={}\n\
                 iso={}\n\
                 disk=disk.qcow2\n\
                 ram_mb={}\n\
                 cpus=2\n",
                guest.name(),
                iso.display(),
                guest.ram_mb()
            ),
        )?;
        println!(
            "created {} ({} qcow2, installs from {})",
            vm.dir.display(),
            guest.disk_size(),
            iso.display()
        );
        println!("next: cargo xtask vm start {} --install", guest.name());
        Ok(())
    }

    fn start(args: &[String]) -> Result {
        let (vm, options) = StartOptions::parse(args)?;
        if !vm.disk().is_file() {
            return Err(format!(
                "{} is missing; run `cargo xtask vm create` first",
                vm.disk().display()
            )
            .into());
        }

        let config = fs::read_to_string(vm.config())?;
        let install = if options.install {
            let iso = config_value(&config, "iso").ok_or_else(|| {
                format!(
                    "{} has no iso= line; run `cargo xtask vm create` again",
                    vm.config().display()
                )
            })?;
            let iso = PathBuf::from(iso);
            if !iso.is_file() {
                return Err(format!("installer ISO {} is missing", iso.display()).into());
            }
            Some(iso)
        } else {
            None
        };

        if let Some(pid) = read_pid(&vm)
            && Path::new(&format!("/proc/{pid}")).exists()
        {
            return Err(format!(
                "{} is already running (pid {pid}); use `cargo xtask vm stop {}`",
                vm.guest.name(),
                vm.guest.name()
            )
            .into());
        }
        let qmp = vm.qmp();
        if qmp.exists() && Qmp::connect(&qmp).is_ok() {
            return Err(format!(
                "{} already has a live QMP socket at {}; stop that QEMU first",
                vm.guest.name(),
                qmp.display()
            )
            .into());
        }
        if qmp.to_string_lossy().len() > 100 {
            return Err(format!(
                "QMP socket path is too long for a Unix socket: {} (set BEVEL_VM_DIR to a shorter path)",
                qmp.display()
            )
            .into());
        }

        let suspended = vm.marker().is_file();
        if options.fresh && suspended {
            let deleted = discard_saved_state(&vm)?;
            println!(
                "--fresh: discarded the saved state{}",
                if deleted {
                    " and its qcow2 snapshot"
                } else {
                    ""
                }
            );
        }
        let resume = suspended && !options.fresh;
        let mut model = DeviceModel {
            vga: options.vga.clone(),
            install,
            cdrom: options.cdrom.clone(),
            share: options.share.clone(),
            net: options.net,
        };
        // A VM state only loads into the device model it was saved with, so a resume reuses
        // the model recorded by `vm suspend` instead of this command's defaults.
        if resume && let Some(saved) = read_marker(&vm)? {
            if saved != model {
                println!(
                    "note: resuming with the device model recorded at suspend (vga {}, net {}); \
                     pass --fresh to boot with the options given",
                    saved.vga,
                    if saved.net { "on" } else { "off" }
                );
            }
            model = saved;
        }
        // A leftover socket from a killed QEMU makes QEMU refuse to start.
        let _ = fs::remove_file(&qmp);
        let _ = fs::remove_file(vm.pid());

        let display = if options.headless {
            "none".to_owned()
        } else {
            let configured = env::var("BEVEL_VM_DISPLAY").unwrap_or_else(|_| "gtk".into());
            if configured == "none" {
                configured
            } else if env::var_os("DISPLAY").is_none() && env::var_os("WAYLAND_DISPLAY").is_none() {
                return Err(
                    "no graphical session (DISPLAY and WAYLAND_DISPLAY are unset); use --headless"
                        .into(),
                );
            } else {
                configured
            }
        };

        let argv = qemu_args(vm.guest, &model, &display, resume.then_some(SUSPEND_TAG))?;
        let mut command = Command::new("qemu-system-i386");
        command
            .current_dir(&vm.dir)
            .args(&argv)
            .stdin(Stdio::null());

        let log = fs::File::create(vm.log())?;
        command
            .stdout(Stdio::from(log.try_clone()?))
            .stderr(Stdio::from(log));
        // Keep QEMU alive when this process (and its terminal) go away.
        command.process_group(0);
        let mut child = command
            .spawn()
            .map_err(|error| format!("qemu-system-i386: {error} (install qemu-desktop)"))?;

        let mut qmp_client = wait_for_qmp(&vm, &mut child)?;
        let status = qmp_client.command("query-status", None)?;
        if !status.contains("\"running\": true") {
            if !resume {
                return Err(format!("QEMU started but is not running: {status}").into());
            }
            // `-loadvm` restores the paused state that `vm suspend` saved, so run the guest.
            qmp_client.command("cont", None)?;
            let status = qmp_client.command("query-status", None)?;
            if !status.contains("\"running\": true") {
                return Err(format!("resumed but the guest is not running: {status}").into());
            }
        }
        if resume {
            // The saved state is live now; drop both it and the marker so a later `vm start`
            // boots normally, and so the snapshot's old disk clusters are freed.
            let _ = hmp(&mut qmp_client, &format!("delvm {SUSPEND_TAG}"));
            let _ = fs::remove_file(vm.marker());
        }
        drop(qmp_client);

        println!(
            "{} {} (pid {}, {} MB, vga {}, QMP {}, display {display})",
            if resume { "resumed" } else { "started" },
            vm.guest.name(),
            read_pid(&vm).unwrap_or(child.id()),
            vm.guest.ram_mb(),
            model.vga,
            vm.qmp().display()
        );
        if resume {
            // The guest was paused for the snapshot and has to repaint after `cont`; give it a
            // moment so a `vm shot` or `vm input` immediately after a resume sees a settled
            // desktop.
            thread::sleep(Duration::from_millis(1000));
        }
        if let Some(iso) = &model.install
            && !resume
        {
            let iso = iso.display().to_string();
            if options.headless {
                println!(
                    "booting from {iso}; send a key with `cargo xtask vm input {} key space`",
                    vm.guest.name()
                );
            } else {
                println!("booting from {iso}: press a key in the QEMU window at the CD prompt");
            }
        }
        if let Some(share) = &model.share {
            println!("shared {} as a FAT disk in the guest", share.display());
        }
        if resume {
            println!("the saved state (snapshot `{SUSPEND_TAG}`) has been cleared");
        }
        println!("log: {}", vm.log().display());
        Ok(())
    }

    /// The parts of the QEMU command line that define the machine's devices. A saved VM state
    /// only loads into the device model it was saved with, so `vm suspend` records this model
    /// and `vm start` reuses it for a resume.
    #[derive(Clone, Debug, PartialEq, Eq)]
    struct DeviceModel {
        vga: String,
        /// `--install`: the recorded installer ISO, attached with `-cdrom`.
        install: Option<PathBuf>,
        /// `--cdrom`: a driver CD attached as the second IDE CD-ROM.
        cdrom: Option<PathBuf>,
        share: Option<PathBuf>,
        net: bool,
    }

    impl DeviceModel {
        fn to_config(&self) -> String {
            format!(
                "vga={}\ninstall={}\ncdrom={}\nshare={}\nnet={}\n",
                self.vga,
                self.install
                    .as_ref()
                    .map_or_else(String::new, |path| path.display().to_string()),
                self.cdrom
                    .as_ref()
                    .map_or_else(String::new, |path| path.display().to_string()),
                self.share
                    .as_ref()
                    .map_or_else(String::new, |path| path.display().to_string()),
                u8::from(self.net)
            )
        }

        fn from_config(config: &str) -> Self {
            let path = |key| {
                config_value(config, key)
                    .filter(|value| !value.is_empty())
                    .map(PathBuf::from)
            };
            Self {
                vga: config_value(config, "vga").unwrap_or_else(|| "qxl".into()),
                install: path("install"),
                cdrom: path("cdrom"),
                share: path("share"),
                net: config_value(config, "net").as_deref() == Some("1"),
            }
        }

        /// Rebuilds the model from the QEMU command line that is actually running, read from
        /// `/proc/<pid>/cmdline`. This also works for a QEMU that was started by an older
        /// xtask, which wrote no record of its own.
        fn from_qemu_argv(argv: &[String]) -> Self {
            let value = |flag: &str| {
                argv.iter()
                    .position(|argument| argument == flag)
                    .and_then(|index| argv.get(index + 1))
            };
            let mut cdrom = None;
            let mut share = None;
            for (index, argument) in argv.iter().enumerate() {
                if argument != "-drive" {
                    continue;
                }
                let Some(spec) = argv.get(index + 1) else {
                    continue;
                };
                let file = spec
                    .split(',')
                    .find_map(|field| field.strip_prefix("file="));
                if spec.contains("media=cdrom") {
                    cdrom = file.map(PathBuf::from);
                } else if let Some(dir) = spec
                    .strip_prefix("file=fat:rw:")
                    .and_then(|rest| rest.split(',').next())
                {
                    share = Some(PathBuf::from(dir));
                }
            }
            Self {
                vga: value("-vga").cloned().unwrap_or_else(|| "qxl".into()),
                install: value("-cdrom").map(PathBuf::from),
                cdrom,
                share,
                net: value("-nic").is_some_and(|nic| nic != "none"),
            }
        }
    }

    /// Builds the whole QEMU command line except the binary and the process setup (cwd, log,
    /// stdin). `loadvm` adds `-loadvm <tag>` for a resume; everything else must then match the
    /// command line the state was saved from.
    fn qemu_args(
        guest: Guest,
        model: &DeviceModel,
        display: &str,
        loadvm: Option<&str>,
    ) -> Result<Vec<String>> {
        let mut args: Vec<String> = vec![
            "-name".into(),
            format!("bevel-{}", guest.name()),
            "-machine".into(),
            "pc".into(),
            "-enable-kvm".into(),
            "-cpu".into(),
            "host".into(),
            "-smp".into(),
            "2".into(),
            "-m".into(),
            guest.ram_mb().to_string(),
            "-rtc".into(),
            "base=localtime".into(),
            "-drive".into(),
            // IDE and pc: XP has no AHCI or virtio drivers in the box.
            "file=disk.qcow2,format=qcow2,if=ide,index=0,media=disk".into(),
        ];

        if let Some(iso) = &model.install {
            if iso.is_file() {
                args.push("-cdrom".into());
                args.push(iso.display().to_string());
            } else {
                // An empty tray at the same IDE slot still matches the saved device model
                // (suspend ejects removable media before saving).
                args.push("-drive".into());
                args.push("if=ide,index=2,media=cdrom".into());
            }
        }
        if let Some(cdrom) = &model.cdrom {
            if let Some(path) = existing_media(cdrom, "--cdrom", loadvm.is_some())? {
                args.push("-drive".into());
                args.push(format!(
                    "file={},format=raw,if=ide,index=3,media=cdrom,readonly=on",
                    path.display()
                ));
            } else {
                args.push("-drive".into());
                args.push("if=ide,index=3,media=cdrom".into());
            }
        }
        if let Some(share) = &model.share {
            if let Some(path) = existing_media(share, "--share", loadvm.is_some())? {
                // QEMU's vvfat option separates its own fields with `,`.
                args.push("-drive".into());
                args.push(format!(
                    "file=fat:rw:{},format=raw,if=ide,index=1,media=disk",
                    path.display()
                ));
            } else {
                args.push("-drive".into());
                args.push("if=ide,index=1,media=disk".into());
            }
        }
        if let Some(tag) = loadvm {
            args.push("-loadvm".into());
            args.push(tag.into());
        }

        args.extend([
            "-boot".into(),
            if model.install.is_some() {
                "order=d".into()
            } else {
                "order=c".into()
            },
            "-vga".into(),
            model.vga.clone(),
            "-usb".into(),
            "-device".into(),
            "usb-tablet".into(),
            "-nic".into(),
            if model.net {
                "user,model=rtl8139".into()
            } else {
                "none".into()
            },
            "-display".into(),
            display.into(),
            "-qmp".into(),
            "unix:qmp.sock,server=on,wait=off".into(),
            "-monitor".into(),
            "none".into(),
            "-serial".into(),
            "none".into(),
            "-pidfile".into(),
            "qemu.pid".into(),
        ]);
        Ok(args)
    }

    /// Canonicalizes a piece of removable/attached media, or returns `None` when it is gone. A
    /// resume then leaves the device slot empty instead of failing to start; a fresh start
    /// reports the missing path as before.
    fn existing_media(
        path: &Path,
        option: &str,
        tolerate_missing: bool,
    ) -> Result<Option<PathBuf>> {
        match path.canonicalize() {
            Ok(path) => {
                if path.to_string_lossy().contains(',') {
                    return Err(format!(
                        "{option} path must not contain a comma: {}",
                        path.display()
                    )
                    .into());
                }
                Ok(Some(path))
            }
            Err(_) if tolerate_missing => Ok(None),
            Err(error) => Err(format!("{option} {}: {error}", path.display()).into()),
        }
    }

    struct StartOptions {
        install: bool,
        headless: bool,
        net: bool,
        fresh: bool,
        vga: String,
        cdrom: Option<PathBuf>,
        share: Option<PathBuf>,
    }

    impl StartOptions {
        fn parse(args: &[String]) -> Result<(Vm, Self)> {
            let (name, options) = Self::parse_fields(args)?;
            let vm = name.ok_or("usage: cargo xtask vm start <xp|vista> [options]")?;
            Ok((Vm::load(&vm)?, options))
        }

        /// Parses the guest name and options without touching the VM directory, so it can be
        /// unit-tested without `BEVEL_VM_DIR` or an existing guest.
        fn parse_fields(args: &[String]) -> Result<(Option<String>, Self)> {
            let mut name = None;
            let mut options = Self {
                install: false,
                headless: false,
                net: false,
                fresh: false,
                vga: "qxl".into(),
                cdrom: None,
                share: None,
            };
            let mut rest = args.iter();
            while let Some(arg) = rest.next() {
                match arg.as_str() {
                    "--install" => options.install = true,
                    "--headless" => options.headless = true,
                    "--net" => options.net = true,
                    "--fresh" => options.fresh = true,
                    "--vga" => {
                        let vga = rest
                            .next()
                            .ok_or("--vga needs qxl, cirrus, std or vmware")?;
                        if !["qxl", "cirrus", "std", "vmware"].contains(&vga.as_str()) {
                            return Err(format!(
                                "unknown --vga `{vga}` (expected qxl, cirrus, std or vmware)"
                            )
                            .into());
                        }
                        options.vga = vga.clone();
                    }
                    "--cdrom" => {
                        options.cdrom = Some(PathBuf::from(
                            rest.next().ok_or("--cdrom needs an ISO path")?,
                        ));
                    }
                    "--share" => {
                        options.share = Some(PathBuf::from(
                            rest.next().ok_or("--share needs a directory")?,
                        ));
                    }
                    other if other.starts_with('-') => {
                        return Err(format!("unknown option `{other}`\n\n{USAGE}").into());
                    }
                    other if name.is_none() => name = Some(other.to_owned()),
                    other => return Err(format!("unexpected `{other}`\n\n{USAGE}").into()),
                }
            }
            Ok((name, options))
        }
    }

    fn config_value(config: &str, key: &str) -> Option<String> {
        config
            .lines()
            .filter(|line| !line.trim_start().starts_with('#'))
            .find_map(|line| {
                line.split_once('=')
                    .filter(|(name, _)| name.trim() == key)
                    .map(|(_, value)| value.trim().to_owned())
            })
    }

    fn read_pid(vm: &Vm) -> Option<u32> {
        fs::read_to_string(vm.pid()).ok()?.trim().parse().ok()
    }

    fn running(vm: &Vm) -> bool {
        read_pid(vm).is_some_and(|pid| Path::new(&format!("/proc/{pid}")).exists())
    }

    fn wait_for_qmp(vm: &Vm, child: &mut Child) -> Result<Qmp> {
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(10) {
            if let Some(status) = child.try_wait()? {
                return Err(format!("QEMU exited with {status}\n{}", log_tail(&vm.log())).into());
            }
            if vm.qmp().exists()
                && let Ok(qmp) = Qmp::connect(&vm.qmp())
            {
                return Ok(qmp);
            }
            thread::sleep(Duration::from_millis(100));
        }
        Err(format!(
            "QEMU did not open its QMP socket within 10 s\n{}",
            log_tail(&vm.log())
        )
        .into())
    }

    fn log_tail(path: &Path) -> String {
        let Ok(text) = fs::read_to_string(path) else {
            return String::new();
        };
        let lines: Vec<&str> = text.lines().collect();
        let start = lines.len().saturating_sub(15);
        lines[start..]
            .iter()
            .map(|line| format!("  {line}\n"))
            .collect()
    }

    fn connect(vm: &Vm) -> Result<Qmp> {
        Qmp::connect(&vm.qmp()).map_err(|error| {
            format!(
                "cannot talk to {} at {}: {error}\nstart it with `cargo xtask vm start {}`",
                vm.guest.name(),
                vm.qmp().display(),
                vm.guest.name()
            )
            .into()
        })
    }

    /// A minimal QMP client: one JSON object per line, with a greeting and a capability
    /// handshake. It only needs to recognise `return` and `error`; no JSON crate is involved.
    struct Qmp {
        reader: BufReader<UnixStream>,
        writer: UnixStream,
    }

    impl Qmp {
        fn connect(path: &Path) -> Result<Self> {
            let stream = UnixStream::connect(path)?;
            stream.set_read_timeout(Some(Duration::from_secs(30)))?;
            stream.set_write_timeout(Some(Duration::from_secs(30)))?;
            let mut qmp = Self {
                reader: BufReader::new(stream.try_clone()?),
                writer: stream,
            };
            let greeting = qmp.read_line()?;
            if !greeting.contains("\"QMP\"") {
                return Err(format!("{} is not a QMP greeting: {greeting}", path.display()).into());
            }
            qmp.command("qmp_capabilities", None)?;
            Ok(qmp)
        }

        fn read_line(&mut self) -> Result<String> {
            let mut line = String::new();
            if self.reader.read_line(&mut line)? == 0 {
                return Err("QMP closed the connection".into());
            }
            Ok(line)
        }

        fn command(&mut self, name: &str, arguments: Option<&str>) -> Result<String> {
            let request = match arguments {
                Some(arguments) => {
                    format!("{{\"execute\":{},\"arguments\":{arguments}}}\n", json(name))
                }
                None => format!("{{\"execute\":{}}}\n", json(name)),
            };
            self.writer.write_all(request.as_bytes())?;
            self.writer.flush()?;
            loop {
                let line = self.read_line()?;
                // Events (SHUTDOWN, RESET, ...) can arrive between a command and its reply.
                if line.contains("\"event\"") {
                    continue;
                }
                if line.contains("\"error\"") {
                    return Err(format!("QMP {name} failed: {}", error_desc(&line)).into());
                }
                if line.contains("\"return\"") {
                    return Ok(line);
                }
            }
        }
    }

    impl Drop for Qmp {
        fn drop(&mut self) {
            let _ = self.writer.shutdown(Shutdown::Both);
        }
    }

    /// Escapes a string for a JSON document. QMP only ever sends simple ASCII commands and
    /// file paths, so this is deliberately small.
    fn json(value: &str) -> String {
        let mut out = String::with_capacity(value.len() + 2);
        out.push('"');
        for character in value.chars() {
            match character {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                character if (character as u32) < 0x20 => {
                    out.push_str(&format!("\\u{:04x}", character as u32));
                }
                character => out.push(character),
            }
        }
        out.push('"');
        out
    }

    fn error_desc(line: &str) -> String {
        line.split_once("\"desc\":")
            .and_then(|(_, rest)| rest.trim_start().strip_prefix('"'))
            .and_then(|rest| rest.split('"').next())
            .unwrap_or_else(|| line.trim())
            .to_owned()
    }

    fn shot(args: &[String]) -> Result {
        let mut rest = args.iter();
        let name = rest
            .next()
            .ok_or("usage: cargo xtask vm shot <xp|vista> <out.png>")?;
        let vm = Vm::load(name)?;
        let out = PathBuf::from(
            rest.next()
                .ok_or("usage: cargo xtask vm shot <xp|vista> <out.png>")?,
        );
        if rest.next().is_some() {
            return Err("usage: cargo xtask vm shot <xp|vista> <out.png>".into());
        }
        let out = absolute(&out)?;
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent)?;
        }

        let mut qmp = connect(&vm)?;
        if let Err(png_error) = screendump(&mut qmp, &out, true) {
            // QEMU before 7.1 has no `format` argument for screendump: take its P6 PPM and
            // write a PNG ourselves, losslessly.
            let ppm = out.with_extension("ppm.tmp");
            screendump(&mut qmp, &ppm, false).map_err(|ppm_error| {
                format!("screendump failed with PNG ({png_error}) and PPM ({ppm_error})")
            })?;
            ppm_to_png(&ppm, &out)?;
            let _ = fs::remove_file(&ppm);
        }

        let (width, height, depth, color) = png_info(&out)?;
        if depth != 8 {
            return Err(format!(
                "{} is {depth}-bit; expected QEMU's 8-bit-per-channel framebuffer",
                out.display()
            )
            .into());
        }
        println!(
            "wrote {} ({width}x{height}, {depth}-bit {})",
            out.display(),
            color_name(color)
        );
        Ok(())
    }

    fn screendump(qmp: &mut Qmp, path: &Path, png: bool) -> Result {
        let _ = fs::remove_file(path);
        let arguments = if png {
            format!(
                "{{\"filename\":{},\"format\":\"png\"}}",
                json(&path.to_string_lossy())
            )
        } else {
            format!("{{\"filename\":{}}}", json(&path.to_string_lossy()))
        };
        qmp.command("screendump", Some(&arguments))?;
        if !path.is_file() {
            return Err(format!("QEMU did not write {}", path.display()).into());
        }
        Ok(())
    }

    fn png_info(path: &Path) -> Result<(u32, u32, u8, u8)> {
        let bytes = fs::read(path)?;
        if bytes.len() < 26 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" || &bytes[12..16] != b"IHDR" {
            return Err(format!("{} is not a PNG", path.display()).into());
        }
        let width = u32::from_be_bytes(bytes[16..20].try_into().expect("4 bytes"));
        let height = u32::from_be_bytes(bytes[20..24].try_into().expect("4 bytes"));
        Ok((width, height, bytes[24], bytes[25]))
    }

    fn color_name(color: u8) -> &'static str {
        match color {
            0 => "grayscale",
            2 => "RGB",
            3 => "palette",
            4 => "grayscale+alpha",
            6 => "RGBA",
            _ => "colour type",
        }
    }

    /// Losslessly turns QEMU's binary P6 PPM into a PNG (8-bit RGB, no filtering). Used for
    /// QEMU versions whose screendump has no `format: png`.
    fn ppm_to_png(ppm: &Path, png: &Path) -> Result {
        let data = fs::read(ppm)?;
        let mut position = 0;
        let magic = ppm_token(&data, &mut position)?;
        if magic != b"P6" {
            return Err(format!("{} is not a binary PPM (P6)", ppm.display()).into());
        }
        let width = ppm_number(&data, &mut position)?;
        let height = ppm_number(&data, &mut position)?;
        let max = ppm_number(&data, &mut position)?;
        if width == 0 || height == 0 {
            return Err("PPM has a zero dimension".into());
        }
        if max != 255 {
            return Err(format!("{} has max value {max}, expected 255", ppm.display()).into());
        }
        // Exactly one whitespace byte separates the header from the pixels (a CRLF counts
        // as one line ending).
        if position >= data.len() {
            return Err("truncated PPM pixel data".into());
        }
        position += if data[position] == b'\r' && data.get(position + 1) == Some(&b'\n') {
            2
        } else {
            1
        };
        let pixels = width as usize * height as usize * 3;
        let body = data
            .get(position..position + pixels)
            .ok_or("truncated PPM pixel data")?;

        let mut filtered = Vec::with_capacity(height as usize * (1 + width as usize * 3));
        for row in body.chunks(width as usize * 3) {
            filtered.push(0); // PNG filter type 0 (None)
            filtered.extend_from_slice(row);
        }
        let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
        encoder.write_all(&filtered)?;
        let idat = encoder.finish()?;

        let mut output = Vec::new();
        output.extend_from_slice(b"\x89PNG\r\n\x1a\n");
        let mut ihdr = Vec::with_capacity(13);
        ihdr.extend_from_slice(&width.to_be_bytes());
        ihdr.extend_from_slice(&height.to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]); // 8-bit RGB, deflate, no filter, no interlace
        png_chunk(&mut output, b"IHDR", &ihdr);
        png_chunk(&mut output, b"IDAT", &idat);
        png_chunk(&mut output, b"IEND", &[]);
        fs::write(png, output)?;
        Ok(())
    }

    fn ppm_token<'a>(data: &'a [u8], position: &mut usize) -> Result<&'a [u8]> {
        loop {
            while *position < data.len() && data[*position].is_ascii_whitespace() {
                *position += 1;
            }
            if *position < data.len() && data[*position] == b'#' {
                while *position < data.len() && data[*position] != b'\n' {
                    *position += 1;
                }
                continue;
            }
            break;
        }
        let start = *position;
        while *position < data.len() && !data[*position].is_ascii_whitespace() {
            *position += 1;
        }
        if start == *position {
            return Err("truncated PPM header".into());
        }
        Ok(&data[start..*position])
    }

    fn ppm_number(data: &[u8], position: &mut usize) -> Result<u32> {
        std::str::from_utf8(ppm_token(data, position)?)?
            .parse()
            .map_err(|_| "invalid number in PPM header".into())
    }

    fn png_chunk(output: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        output.extend_from_slice(&(data.len() as u32).to_be_bytes());
        output.extend_from_slice(kind);
        output.extend_from_slice(data);
        let mut crc = 0xffff_ffffu32;
        for byte in kind.iter().chain(data) {
            crc = crc32_byte(crc, *byte);
        }
        output.extend_from_slice(&(crc ^ 0xffff_ffff).to_be_bytes());
    }

    fn crc32_byte(mut crc: u32, byte: u8) -> u32 {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
        crc
    }

    #[derive(Debug, PartialEq, Eq)]
    enum Action {
        Move(i64, i64),
        Click(String),
        Key(Vec<String>),
        Type(String),
    }

    fn input(args: &[String]) -> Result {
        let mut rest = args.iter();
        let name = rest
            .next()
            .ok_or("usage: cargo xtask vm input <xp|vista> <action>...")?;
        let vm = Vm::load(name)?;
        let actions = parse_actions(rest.cloned().collect::<Vec<_>>().as_slice())?;
        let mut qmp = connect(&vm)?;
        let (width, height) = screen_size(&mut qmp, &vm).unwrap_or_else(|error| {
            eprintln!("warning: {error}; assuming a 1024x768 guest screen");
            (1024, 768)
        });
        for action in actions {
            match action {
                Action::Move(x, y) => move_pointer(&mut qmp, width, height, x, y)?,
                Action::Click(button) => click(&mut qmp, &button)?,
                Action::Key(keys) => {
                    let codes = keys
                        .iter()
                        .map(|key| qcode(key).map(|(code, _)| code))
                        .collect::<Result<Vec<_>>>()?;
                    send_keys(&mut qmp, &codes)?;
                }
                Action::Type(text) => send_text(&mut qmp, &text)?,
            }
        }
        Ok(())
    }

    fn parse_actions(args: &[String]) -> Result<Vec<Action>> {
        let mut actions = Vec::new();
        let mut index = 0;
        while index < args.len() {
            match args[index].as_str() {
                "move" => {
                    let x = args
                        .get(index + 1)
                        .ok_or("move needs <x> <y>")?
                        .parse()
                        .map_err(|_| "move needs numeric x and y")?;
                    let y = args
                        .get(index + 2)
                        .ok_or("move needs <x> <y>")?
                        .parse()
                        .map_err(|_| "move needs numeric x and y")?;
                    actions.push(Action::Move(x, y));
                    index += 3;
                }
                "click" => {
                    let button = match args.get(index + 1).map(String::as_str) {
                        Some("left") => {
                            index += 1;
                            "left"
                        }
                        Some("right") => {
                            index += 1;
                            "right"
                        }
                        Some("middle") => {
                            index += 1;
                            "middle"
                        }
                        _ => "left",
                    };
                    actions.push(Action::Click(button.to_owned()));
                    index += 1;
                }
                "key" => {
                    let start = index + 1;
                    let mut end = start;
                    while end < args.len()
                        && !matches!(args[end].as_str(), "move" | "click" | "key" | "type")
                    {
                        end += 1;
                    }
                    if end == start {
                        return Err("key needs at least one key name (e.g. `key alt f4`)".into());
                    }
                    actions.push(Action::Key(args[start..end].to_vec()));
                    index = end;
                }
                "type" => {
                    let text = args
                        .get(index + 1)
                        .ok_or("type needs text (quote it if it contains spaces)")?;
                    actions.push(Action::Type(text.clone()));
                    index += 2;
                }
                other => return Err(format!("unexpected input action `{other}`\n\n{USAGE}").into()),
            }
        }
        if actions.is_empty() {
            return Err("usage: cargo xtask vm input <xp|vista> <action>...".into());
        }
        Ok(actions)
    }

    fn screen_size(qmp: &mut Qmp, vm: &Vm) -> Result<(u32, u32)> {
        let png = vm.dir.join("screen.probe.png");
        let png_result = (|| -> Result<(u32, u32)> {
            screendump(qmp, &png, true)?;
            let (width, height, _, _) = png_info(&png)?;
            Ok((width, height))
        })();
        let _ = fs::remove_file(&png);
        if let Ok(size) = png_result {
            return Ok(size);
        }

        let ppm = vm.dir.join("screen.probe.ppm");
        let ppm_result = (|| {
            screendump(qmp, &ppm, false)?;
            let data = fs::read(&ppm)?;
            let mut position = 0;
            if ppm_token(&data, &mut position)? != b"P6" {
                return Err("screendump is not a P6 PPM".into());
            }
            let width = ppm_number(&data, &mut position)?;
            let height = ppm_number(&data, &mut position)?;
            Ok((width, height))
        })();
        let _ = fs::remove_file(&ppm);
        ppm_result
    }

    fn move_pointer(qmp: &mut Qmp, width: u32, height: u32, x: i64, y: i64) -> Result {
        let x = x.clamp(0, i64::from(width.saturating_sub(1)));
        let y = y.clamp(0, i64::from(height.saturating_sub(1)));
        let scale = |value: i64, size: u32| -> u64 {
            (value as u64 * 32767) / u64::from(size.saturating_sub(1).max(1))
        };
        let events = [
            format!(
                "{{\"type\":\"abs\",\"data\":{{\"axis\":\"x\",\"value\":{}}}}}",
                scale(x, width)
            ),
            format!(
                "{{\"type\":\"abs\",\"data\":{{\"axis\":\"y\",\"value\":{}}}}}",
                scale(y, height)
            ),
        ];
        send_events(qmp, &events)
    }

    fn click(qmp: &mut Qmp, button: &str) -> Result {
        let events = [true, false].map(|down| {
            format!(
                "{{\"type\":\"btn\",\"data\":{{\"down\":{down},\"button\":{}}}}}",
                json(button)
            )
        });
        send_events(qmp, &events)
    }

    fn send_keys(qmp: &mut Qmp, codes: &[String]) -> Result {
        let mut events = Vec::with_capacity(codes.len() * 2);
        for code in codes {
            events.push(key_event(code, true));
        }
        for code in codes.iter().rev() {
            events.push(key_event(code, false));
        }
        send_events(qmp, &events)
    }

    fn send_text(qmp: &mut Qmp, text: &str) -> Result {
        let mut events = Vec::new();
        for character in text.chars() {
            let (code, shift) = char_key(character).ok_or_else(|| {
                format!("cannot type {character:?}: `type` covers printable US-keyboard characters")
            })?;
            if shift {
                events.push(key_event("shift", true));
            }
            events.push(key_event(&code, true));
            events.push(key_event(&code, false));
            if shift {
                events.push(key_event("shift", false));
            }
        }
        send_events(qmp, &events)
    }

    fn key_event(code: &str, down: bool) -> String {
        format!(
            "{{\"type\":\"key\",\"data\":{{\"down\":{down},\"key\":{{\"type\":\"qcode\",\"data\":{}}}}}}}",
            json(code)
        )
    }

    fn send_events(qmp: &mut Qmp, events: &[String]) -> Result {
        if events.is_empty() {
            return Ok(());
        }
        let arguments = format!("{{\"events\":[{}]}}", events.join(","));
        qmp.command("input-send-event", Some(&arguments))?;
        Ok(())
    }

    /// Maps a key name to a QMP QKeyCode. Returns `(code, shifted)`; a single character may
    /// need Shift (e.g. `A` or `!`).
    fn qcode(name: &str) -> Result<(String, bool)> {
        let lower = name.to_ascii_lowercase();
        let named = match lower.as_str() {
            "alt" => Some("alt"),
            "ctrl" | "control" => Some("ctrl"),
            "shift" => Some("shift"),
            "meta" | "win" | "super" => Some("meta"),
            "enter" | "return" => Some("ret"),
            "esc" | "escape" => Some("esc"),
            "space" | "spc" => Some("spc"),
            "tab" => Some("tab"),
            "backspace" => Some("backspace"),
            "delete" | "del" => Some("delete"),
            "insert" | "ins" => Some("insert"),
            "home" => Some("home"),
            "end" => Some("end"),
            "pageup" | "pgup" => Some("pgup"),
            "pagedown" | "pgdn" => Some("pgdn"),
            "up" | "down" | "left" | "right" => Some(lower.as_str()),
            "menu" => Some("menu"),
            "caps_lock" | "capslock" => Some("caps_lock"),
            "num_lock" | "numlock" => Some("num_lock"),
            "scroll_lock" | "scrolllock" => Some("scroll_lock"),
            "print" | "printscreen" => Some("print"),
            "sysrq" => Some("sysrq"),
            "pause" => Some("pause"),
            _ => None,
        };
        if let Some(code) = named {
            return Ok((code.to_owned(), false));
        }
        if let Some(number) = lower
            .strip_prefix('f')
            .and_then(|number| number.parse::<u8>().ok())
            && (1..=12).contains(&number)
        {
            return Ok((format!("f{number}"), false));
        }
        if let Some(character) = name.chars().next()
            && name.chars().count() == 1
            && let Some(key) = char_key(character)
        {
            return Ok(key);
        }
        Err(format!("unknown key `{name}`").into())
    }

    fn char_key(character: char) -> Option<(String, bool)> {
        let (code, shift) = match character {
            'a'..='z' | '0'..='9' => (character.to_string(), false),
            'A'..='Z' => (character.to_ascii_lowercase().to_string(), true),
            ' ' => ("spc".into(), false),
            '\n' => ("ret".into(), false),
            '\t' => ("tab".into(), false),
            '\u{8}' => ("backspace".into(), false),
            '-' => ("minus".into(), false),
            '_' => ("minus".into(), true),
            '=' => ("equal".into(), false),
            '+' => ("equal".into(), true),
            '[' => ("bracket_left".into(), false),
            '{' => ("bracket_left".into(), true),
            ']' => ("bracket_right".into(), false),
            '}' => ("bracket_right".into(), true),
            ';' => ("semicolon".into(), false),
            ':' => ("semicolon".into(), true),
            '\'' => ("apostrophe".into(), false),
            '"' => ("apostrophe".into(), true),
            ',' => ("comma".into(), false),
            '<' => ("comma".into(), true),
            '.' => ("dot".into(), false),
            '>' => ("dot".into(), true),
            '/' => ("slash".into(), false),
            '?' => ("slash".into(), true),
            '\\' => ("backslash".into(), false),
            '|' => ("backslash".into(), true),
            '`' => ("grave_accent".into(), false),
            '~' => ("grave_accent".into(), true),
            '!' => ("1".into(), true),
            '@' => ("2".into(), true),
            '#' => ("3".into(), true),
            '$' => ("4".into(), true),
            '%' => ("5".into(), true),
            '^' => ("6".into(), true),
            '&' => ("7".into(), true),
            '*' => ("8".into(), true),
            '(' => ("9".into(), true),
            ')' => ("0".into(), true),
            _ => return None,
        };
        Some((code, shift))
    }

    fn stop(args: &[String]) -> Result {
        let mut rest = args.iter();
        let name = rest.next().ok_or("usage: cargo xtask vm stop <xp|vista>")?;
        let vm = Vm::load(name)?;
        let mut timeout = Duration::from_secs(60);
        while let Some(arg) = rest.next() {
            match arg.as_str() {
                "--timeout" => {
                    timeout = Duration::from_secs(
                        rest.next()
                            .ok_or("--timeout needs seconds")?
                            .parse()
                            .map_err(|_| "--timeout needs a number of seconds")?,
                    );
                }
                other => return Err(format!("unexpected `{other}`\n\n{USAGE}").into()),
            }
        }

        if !running(&vm) {
            let _ = fs::remove_file(vm.pid());
            let _ = fs::remove_file(vm.qmp());
            if vm.marker().is_file() {
                let deleted = discard_saved_state(&vm)?;
                println!(
                    "{} is not running; discarded its saved state{}",
                    vm.guest.name(),
                    if deleted { " and qcow2 snapshot" } else { "" }
                );
            } else {
                println!("{} is not running", vm.guest.name());
            }
            return Ok(());
        }

        if let Ok(mut qmp) = connect(&vm) {
            qmp.command("system_powerdown", None)?;
            println!(
                "asked {} to shut down (ACPI); waiting up to {} s",
                vm.guest.name(),
                timeout.as_secs()
            );
        } else {
            eprintln!("warning: no QMP socket; will try to quit the process");
        }

        let started = Instant::now();
        while started.elapsed() < timeout {
            if !running(&vm) {
                cleanup(&vm);
                println!("{} stopped", vm.guest.name());
                return Ok(());
            }
            thread::sleep(Duration::from_millis(500));
        }

        println!("{} did not shut down; sending QMP quit", vm.guest.name());
        if let Ok(mut qmp) = connect(&vm) {
            let _ = qmp.command("quit", None);
        }
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(5) {
            if !running(&vm) {
                cleanup(&vm);
                println!("{} stopped", vm.guest.name());
                return Ok(());
            }
            thread::sleep(Duration::from_millis(200));
        }
        Err(format!(
            "{} is still running (pid {}); kill it manually",
            vm.guest.name(),
            read_pid(&vm).map_or_else(|| "?".into(), |pid| pid.to_string())
        )
        .into())
    }

    fn cleanup(vm: &Vm) {
        let _ = fs::remove_file(vm.pid());
        let _ = fs::remove_file(vm.qmp());
    }

    fn suspend(args: &[String]) -> Result {
        let mut rest = args.iter();
        let name = rest
            .next()
            .ok_or("usage: cargo xtask vm suspend <xp|vista>")?;
        if let Some(other) = rest.next() {
            return Err(format!("unexpected `{other}`\n\n{USAGE}").into());
        }
        let vm = Vm::load(name)?;
        if !running(&vm) {
            cleanup(&vm);
            if vm.marker().is_file() {
                println!(
                    "{} is already suspended (no QEMU running; saved state in {})",
                    vm.guest.name(),
                    vm.disk().display()
                );
            } else {
                println!("{} is not running; nothing to suspend", vm.guest.name());
            }
            return Ok(());
        }

        let argv = proc_cmdline(&vm);
        if argv.is_empty() {
            eprintln!(
                "warning: cannot read QEMU's command line from /proc; recording the default \
                 device model (vga qxl, no CD-ROM, no share, no network)"
            );
        }
        let model = DeviceModel::from_qemu_argv(&argv);
        let mut qmp = connect(&vm)?;
        // Pause first so the saved state is a consistent moment; every failure below resumes
        // the guest, because it belongs to the owner and must not be left frozen.
        qmp.command("stop", None)?;
        let ejected = eject_removable(&mut qmp);
        if let Err(error) = ejected.as_ref() {
            let _ = qmp.command("cont", None);
            return Err(format!(
                "could not eject removable media for {}: {error}; the guest was left running",
                vm.guest.name()
            )
            .into());
        }
        let ejected = ejected.unwrap_or_default();
        if !ejected.is_empty() {
            println!(
                "ejected {} (savevm cannot include writable removable drives)",
                ejected.join(", ")
            );
        }
        if let Err(error) = save_state(&mut qmp) {
            let _ = qmp.command("cont", None);
            return Err(format!(
                "could not save the {} state: {error}\nthe guest was left running",
                vm.guest.name()
            )
            .into());
        }

        let _ = qmp.command("quit", None);
        drop(qmp);
        if let Err(error) = wait_for_exit(&vm, Duration::from_secs(30)) {
            return Err(format!(
                "saved the {} state but QEMU did not exit: {error}",
                vm.guest.name()
            )
            .into());
        }
        // Only after QEMU is gone is the marker safe: its presence means a resumable state.
        fs::write(vm.marker(), suspend_config(&model))?;
        cleanup(&vm);
        println!(
            "suspended {} (snapshot `{SUSPEND_TAG}` in {}, pid gone)",
            vm.guest.name(),
            vm.disk().display()
        );
        println!("resume with `cargo xtask vm start {}`", vm.guest.name());
        Ok(())
    }

    /// Pauses nothing itself: the guest must already be stopped (`stop` QMP command) so that
    /// the state is a single consistent moment.
    fn save_state(qmp: &mut Qmp) -> Result {
        // Replace the previous suspend point so the qcow2 does not accumulate VM states.
        let _ = hmp(qmp, &format!("delvm {SUSPEND_TAG}"));
        let output = hmp(qmp, &format!("savevm {SUSPEND_TAG}"))?;
        if let Some(error) = snapshot_error(&output) {
            let hint = if error.contains("does not support") {
                "\n(a writable raw/vvfat drive, e.g. from --share, cannot be part of a saved \
                 state; do not use `--share` for a session you want to suspend)"
            } else {
                ""
            };
            return Err(format!("{error}{hint}").into());
        }
        let listing = hmp(qmp, "info snapshots")?;
        if !listing.contains(SUSPEND_TAG) {
            return Err(format!(
                "savevm reported no error but `info snapshots` has no `{SUSPEND_TAG}`:\n{listing}"
            )
            .into());
        }
        Ok(())
    }

    /// HMP prints failures as text instead of a QMP error, so look for an `Error` line.
    fn snapshot_error(output: &str) -> Option<String> {
        let trimmed = output.trim();
        if trimmed.is_empty() {
            return None;
        }
        let lower = trimmed.to_ascii_lowercase();
        lower.contains("error").then(|| trimmed.to_owned())
    }

    fn hmp(qmp: &mut Qmp, command: &str) -> Result<String> {
        let line = qmp.command(
            "human-monitor-command",
            Some(&format!("{{\"command-line\":{}}}", json(command))),
        )?;
        Ok(json_string(&line, "return").unwrap_or_default())
    }

    fn suspend_config(model: &DeviceModel) -> String {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_secs());
        format!(
            "# bevel suspended guest (docs/testing.md). Delete this file to forget the saved\n\
             # state; `cargo xtask vm start` resumes it and removes the file.\n\
             tag={SUSPEND_TAG}\nsuspended={now}\n{}",
            model.to_config()
        )
    }

    fn read_marker(vm: &Vm) -> Result<Option<DeviceModel>> {
        let path = vm.marker();
        if !path.is_file() {
            return Ok(None);
        }
        let config = fs::read_to_string(&path)?;
        if !config.contains("tag=") {
            return Err(format!(
                "{} is not a bevel suspend marker; delete it to boot normally",
                path.display()
            )
            .into());
        }
        Ok(Some(DeviceModel::from_config(&config)))
    }

    fn discard_saved_state(vm: &Vm) -> Result<bool> {
        if vm.marker().is_file() {
            fs::remove_file(vm.marker())?;
        }
        delete_snapshot(vm)
    }

    /// Deletes the `bevel-suspend` snapshot with `qemu-img` (QEMU is not running when this is
    /// called). Returns whether a snapshot was actually deleted.
    fn delete_snapshot(vm: &Vm) -> Result<bool> {
        if running(vm) {
            return Err("cannot delete the suspend snapshot while QEMU is running".into());
        }
        let listing = Command::new("qemu-img")
            .args(["snapshot", "-l"])
            .arg(vm.disk())
            .output();
        let Ok(listing) = listing else {
            return Ok(false);
        };
        if !listing.status.success()
            || !String::from_utf8_lossy(&listing.stdout).contains(SUSPEND_TAG)
        {
            return Ok(false);
        }
        let status = Command::new("qemu-img")
            .args(["snapshot", "-d", SUSPEND_TAG])
            .arg(vm.disk())
            .status()
            .map_err(|error| format!("qemu-img: {error}"))?;
        if !status.success() {
            return Err(format!("qemu-img snapshot -d {SUSPEND_TAG} failed with {status}").into());
        }
        Ok(true)
    }

    fn wait_for_exit(vm: &Vm, timeout: Duration) -> Result {
        let started = Instant::now();
        while started.elapsed() < timeout {
            if !running(vm) {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(200));
        }
        Err(format!(
            "QEMU (pid {}) is still running after {} s",
            read_pid(vm).map_or_else(|| "?".into(), |pid| pid.to_string()),
            timeout.as_secs()
        )
        .into())
    }

    fn proc_cmdline(vm: &Vm) -> Vec<String> {
        read_pid(vm)
            .and_then(|pid| fs::read(format!("/proc/{pid}/cmdline")).ok())
            .map(|bytes| {
                bytes
                    .split(|byte| *byte == 0)
                    .filter(|argument| !argument.is_empty())
                    .map(|argument| String::from_utf8_lossy(argument).into_owned())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Ejects the medium from every removable drive (CD-ROM, floppy). `savevm` refuses to save
    /// when a writable drive cannot hold a snapshot, and an empty tray has no such drive.
    fn eject_removable(qmp: &mut Qmp) -> Result<Vec<String>> {
        let devices = qmp
            .command("query-block", None)
            .map(|line| removable_devices(&line))?;
        for device in &devices {
            // An empty tray answers with an error; there is nothing to eject then.
            let _ = qmp.command("eject", Some(&format!("{{\"device\":{}}}", json(device))));
        }
        Ok(devices)
    }

    /// The `device` names of the removable entries in a `query-block` reply.
    fn removable_devices(line: &str) -> Vec<String> {
        let mut devices = Vec::new();
        let mut rest = line;
        while let Some((_, after)) = rest.split_once("\"device\":") {
            let after = after.trim_start();
            let Some(after) = after.strip_prefix('"') else {
                rest = after;
                continue;
            };
            let Some((name, after)) = after.split_once('"') else {
                break;
            };
            rest = after;
            let entry = rest.split("\"device\":").next().unwrap_or(rest);
            if entry.contains("\"removable\": true") {
                devices.push(name.to_owned());
            }
        }
        devices
    }

    /// Extracts and unescapes one JSON string field from a QMP reply line. Enough for
    /// `human-monitor-command`, whose `return` value is a single JSON string.
    fn json_string(line: &str, key: &str) -> Option<String> {
        let rest = line
            .split_once(&format!("\"{key}\":"))
            .map(|(_, rest)| rest)?;
        let mut chars = rest.trim_start().strip_prefix('"')?.chars();
        let mut out = String::new();
        while let Some(character) = chars.next() {
            match character {
                '"' => return Some(out),
                '\\' => match chars.next()? {
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    'u' => {
                        let hex: String = chars.by_ref().take(4).collect();
                        let code = u32::from_str_radix(&hex, 16).ok()?;
                        out.push(char::from_u32(code)?);
                    }
                    other => out.push(other),
                },
                character => out.push(character),
            }
        }
        None
    }

    fn driver(args: &[String]) -> Result {
        let mut rest = args.iter();
        let name = rest
            .next()
            .ok_or("usage: cargo xtask vm driver <xp|vista> [--out <dir>] [--force]")?;
        let guest = Guest::parse(name)?;
        let mut force = false;
        let mut out = None;
        while let Some(arg) = rest.next() {
            match arg.as_str() {
                "--force" => force = true,
                "--out" => {
                    out = Some(PathBuf::from(rest.next().ok_or("--out needs a directory")?));
                }
                other => return Err(format!("unexpected `{other}`\n\n{USAGE}").into()),
            }
        }

        let drivers = vm_root()?.join("drivers");
        let out = match out {
            Some(path) => absolute(&path)?,
            None => drivers.join(guest.name()),
        };
        if out.join("qxl.inf").is_file() && !force {
            verify_driver_dir(&out, guest)?;
            println!(
                "QXL XPDM {} is already installed in {}",
                QXL_DRIVER_VERSION,
                out.display()
            );
            print_driver_hint(guest, &out);
            return Ok(());
        }
        if out.exists() {
            if !force {
                return Err(format!(
                    "{} exists but is not a verified QXL driver directory; pass --force to replace it",
                    out.display()
                )
                .into());
            }
            if out.is_dir() {
                fs::remove_dir_all(&out)?;
            } else {
                fs::remove_file(&out)?;
            }
        }
        fs::create_dir_all(&out)?;

        let archive = drivers.join(QXL_DRIVER_ARCHIVE);
        if force {
            let _ = fs::remove_file(&archive);
        }
        ensure_qxl_archive(&archive)?;
        extract_zip_flat(&archive, &out)?;
        verify_driver_dir(&out, guest)?;

        println!(
            "installed QXL XPDM {} ({} x86) in {}",
            QXL_DRIVER_VERSION,
            guest.name(),
            out.display()
        );
        println!(
            "  archive: {QXL_DRIVER_URL}\n  SHA-256: {}",
            QXL_DRIVER_SHA256
        );
        print_driver_hint(guest, &out);
        Ok(())
    }

    fn ensure_qxl_archive(archive: &Path) -> Result {
        if archive.is_file() {
            let actual = file_sha256(archive)?;
            if actual == QXL_DRIVER_SHA256 {
                println!("using verified {}", archive.display());
                return Ok(());
            }
            eprintln!(
                "warning: {} has SHA-256 {actual}, expected {}; downloading it again",
                archive.display(),
                QXL_DRIVER_SHA256
            );
            fs::remove_file(archive)?;
        }
        if let Some(parent) = archive.parent() {
            fs::create_dir_all(parent)?;
        }
        let part = archive.with_extension("part");
        let _ = fs::remove_file(&part);
        println!("downloading {QXL_DRIVER_URL}");
        let status = Command::new("curl")
            .args(["-fsSL", "--retry", "2", "--output"])
            .arg(&part)
            .arg(QXL_DRIVER_URL)
            .status()
            .map_err(|error| format!("curl: {error} (install curl)"))?;
        if !status.success() {
            let _ = fs::remove_file(&part);
            return Err(format!("download failed with {status}: {QXL_DRIVER_URL}").into());
        }
        let actual = file_sha256(&part)?;
        if actual != QXL_DRIVER_SHA256 {
            let _ = fs::remove_file(&part);
            return Err(format!(
                "SHA-256 mismatch for {QXL_DRIVER_URL}: expected {}, got {actual}",
                QXL_DRIVER_SHA256
            )
            .into());
        }
        fs::rename(&part, archive)?;
        println!("verified SHA-256 {actual}");
        Ok(())
    }

    fn file_sha256(path: &Path) -> Result<String> {
        Ok(hex(&sha256(&fs::read(path)?)))
    }

    /// `unzip -j` flattens the archive's `xp/x86/` directory into the shared driver directory,
    /// where Device Manager can browse to it. `bsdtar` is the fallback on hosts without unzip.
    fn extract_zip_flat(archive: &Path, out: &Path) -> Result {
        let status = Command::new("unzip")
            .args(["-oq", "-j"])
            .arg(archive)
            .arg("-d")
            .arg(out)
            .status();
        match status {
            Ok(status) if status.success() => return Ok(()),
            Ok(status) => {
                return Err(format!("unzip {} failed with {status}", archive.display()).into());
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        let status = Command::new("bsdtar")
            .arg("-xf")
            .arg(archive)
            .arg("-C")
            .arg(out)
            .arg("--strip-components=2")
            .status()
            .map_err(|error| format!("neither unzip nor bsdtar is available: {error}"))?;
        if !status.success() {
            return Err(format!("bsdtar {} failed with {status}", archive.display()).into());
        }
        Ok(())
    }

    fn verify_driver_dir(dir: &Path, guest: Guest) -> Result {
        for name in QXL_DRIVER_FILES {
            let path = dir.join(name);
            if !path.is_file() {
                return Err(format!("{} is missing {name}", dir.display()).into());
            }
        }
        for name in ["qxl.sys", "qxldd.dll"] {
            let bytes = fs::read(dir.join(name))?;
            if bytes.get(..2) != Some(b"MZ") {
                return Err(
                    format!("{} is not a Windows PE file", dir.join(name).display()).into(),
                );
            }
        }
        let inf = fs::read_to_string(dir.join("qxl.inf"))?;
        let marker = match guest {
            Guest::Xp => "[q.NTx86]",
            Guest::Vista => "[q.NTx86.6.0]",
        };
        if !inf.contains(marker) {
            return Err(format!("qxl.inf has no {marker} section for {}", guest.name()).into());
        }
        if !inf.contains("DriverVer") || !inf.contains("DefaultSettings.BitsPerPel") {
            return Err("qxl.inf is not the expected QXL display INF".into());
        }
        Ok(())
    }

    fn print_driver_hint(guest: Guest, dir: &Path) {
        println!(
            "stop the VM, then expose the driver directory with:\n  \
             cargo xtask vm start {} --share {}",
            guest.name(),
            dir.display()
        );
        println!(
            "in Windows: Device Manager -> Display adapters -> Update Driver Software\n  \
             -> Browse my computer -> the extra disk -> Next; reboot"
        );
        println!(
            "XP alternative: `cargo xtask vm start xp --vga cirrus` needs no driver,\n  \
             but is limited to 24-bit at 1024x768"
        );
    }

    fn hex(bytes: &[u8]) -> String {
        const DIGITS: &[u8; 16] = b"0123456789abcdef";
        let mut out = String::with_capacity(bytes.len() * 2);
        for byte in bytes {
            out.push(DIGITS[(byte >> 4) as usize] as char);
            out.push(DIGITS[(byte & 0x0f) as usize] as char);
        }
        out
    }

    fn sha256(data: &[u8]) -> [u8; 32] {
        const K: [u32; 64] = [
            0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
            0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
            0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
            0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
            0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
            0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
            0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
            0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
            0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
            0xc67178f2,
        ];
        let mut state: [u32; 8] = [
            0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
            0x5be0cd19,
        ];

        let mut message = data.to_vec();
        message.push(0x80);
        while message.len() % 64 != 56 {
            message.push(0);
        }
        message.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());

        for chunk in message.chunks(64) {
            let mut words = [0u32; 64];
            for (index, word) in words.iter_mut().take(16).enumerate() {
                *word = u32::from_be_bytes(
                    chunk[index * 4..index * 4 + 4].try_into().expect("4 bytes"),
                );
            }
            for index in 16..64 {
                let s0 = words[index - 15].rotate_right(7)
                    ^ words[index - 15].rotate_right(18)
                    ^ (words[index - 15] >> 3);
                let s1 = words[index - 2].rotate_right(17)
                    ^ words[index - 2].rotate_right(19)
                    ^ (words[index - 2] >> 10);
                words[index] = words[index - 16]
                    .wrapping_add(s0)
                    .wrapping_add(words[index - 7])
                    .wrapping_add(s1);
            }

            let mut a = state[0];
            let mut b = state[1];
            let mut c = state[2];
            let mut d = state[3];
            let mut e = state[4];
            let mut f = state[5];
            let mut g = state[6];
            let mut h = state[7];
            for (index, constant) in K.iter().enumerate() {
                let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
                let ch = (e & f) ^ ((!e) & g);
                let temp1 = h
                    .wrapping_add(s1)
                    .wrapping_add(ch)
                    .wrapping_add(*constant)
                    .wrapping_add(words[index]);
                let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
                let maj = (a & b) ^ (a & c) ^ (b & c);
                let temp2 = s0.wrapping_add(maj);
                h = g;
                g = f;
                f = e;
                e = d.wrapping_add(temp1);
                d = c;
                c = b;
                b = a;
                a = temp1.wrapping_add(temp2);
            }
            state[0] = state[0].wrapping_add(a);
            state[1] = state[1].wrapping_add(b);
            state[2] = state[2].wrapping_add(c);
            state[3] = state[3].wrapping_add(d);
            state[4] = state[4].wrapping_add(e);
            state[5] = state[5].wrapping_add(f);
            state[6] = state[6].wrapping_add(g);
            state[7] = state[7].wrapping_add(h);
        }

        let mut out = [0u8; 32];
        for (index, word) in state.iter().enumerate() {
            out[index * 4..index * 4 + 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }

    #[cfg(test)]
    mod tests {
        use std::io::Read as _;

        use super::*;

        fn test_dir(name: &str) -> PathBuf {
            let dir = env::temp_dir().join(format!("bevel-vm-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("test directory");
            dir
        }

        #[test]
        fn ppm_to_png_keeps_every_pixel() {
            let dir = test_dir("ppm");
            let ppm = dir.join("shot.ppm");
            fs::write(&ppm, b"P6\n2 1\n255\n\x01\x02\x03\xfe\xfd\xfc").expect("write ppm");
            let png = dir.join("shot.png");
            ppm_to_png(&ppm, &png).expect("convert");
            assert_eq!(
                png_info(&png).expect("png info"),
                (2, 1, 8, 2),
                "8-bit RGB at the framebuffer size"
            );

            let bytes = fs::read(&png).expect("read png");
            let mut position = 8;
            let mut idat = Vec::new();
            while position + 12 <= bytes.len() {
                let length = u32::from_be_bytes(
                    bytes[position..position + 4]
                        .try_into()
                        .expect("chunk length"),
                ) as usize;
                let kind = &bytes[position + 4..position + 8];
                let data = &bytes[position + 8..position + 8 + length];
                if kind == b"IDAT" {
                    idat.extend_from_slice(data);
                }
                position += 12 + length;
            }
            let mut decoder = flate2::read::ZlibDecoder::new(idat.as_slice());
            let mut filtered = Vec::new();
            decoder.read_to_end(&mut filtered).expect("inflate");
            assert_eq!(filtered, b"\0\x01\x02\x03\xfe\xfd\xfc");
            let _ = fs::remove_dir_all(dir);
        }

        #[test]
        fn actions_parse_in_order() {
            let args = [
                "move", "10", "20", "click", "right", "key", "alt", "f4", "type", "a b",
            ]
            .map(String::from);
            assert_eq!(
                parse_actions(&args).expect("actions"),
                vec![
                    Action::Move(10, 20),
                    Action::Click("right".into()),
                    Action::Key(vec!["alt".into(), "f4".into()]),
                    Action::Type("a b".into()),
                ]
            );
        }

        #[test]
        fn keys_map_to_qcodes() {
            assert_eq!(qcode("enter").expect("enter"), ("ret".to_owned(), false));
            assert_eq!(qcode("F12").expect("f12"), ("f12".to_owned(), false));
            assert_eq!(qcode("A").expect("A"), ("a".to_owned(), true));
            assert_eq!(char_key('!'), Some(("1".to_owned(), true)));
            assert_eq!(char_key('7'), Some(("7".to_owned(), false)));
            assert!(char_key('é').is_none());
        }

        #[test]
        fn config_values_round_trip() {
            let config = "# comment\n\nguest=xp\niso=/isos/xp sp3.iso\n";
            assert_eq!(config_value(config, "guest").as_deref(), Some("xp"));
            assert_eq!(
                config_value(config, "iso").as_deref(),
                Some("/isos/xp sp3.iso")
            );
            assert_eq!(config_value(config, "missing"), None);
        }

        #[test]
        fn sha256_matches_known_vectors() {
            assert_eq!(
                hex(&sha256(b"")),
                "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
            );
            assert_eq!(
                hex(&sha256(b"abc")),
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
            );
            assert_eq!(
                hex(&sha256(
                    b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"
                )),
                "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
            );
        }

        #[test]
        fn start_options_parse_fresh_and_defaults() {
            let args = ["xp", "--fresh"].map(String::from);
            let (name, options) = StartOptions::parse_fields(&args).expect("parse");
            assert_eq!(name.as_deref(), Some("xp"));
            assert!(options.fresh);
            assert!(!options.headless && !options.net && !options.install);
            assert_eq!(options.vga, "qxl");
            assert_eq!(options.cdrom, None);
            assert_eq!(options.share, None);

            let args = [
                "vista",
                "--vga",
                "cirrus",
                "--net",
                "--headless",
                "--share",
                "/tmp/share",
            ]
            .map(String::from);
            let (_, options) = StartOptions::parse_fields(&args).expect("parse");
            assert_eq!(options.vga, "cirrus");
            assert!(options.net && options.headless && !options.fresh);
            assert_eq!(options.share.as_deref(), Some(Path::new("/tmp/share")));

            assert!(
                StartOptions::parse_fields(&["xp", "--vga", "voodoo"].map(String::from)).is_err()
            );
            assert!(
                StartOptions::parse_fields(&["xp", "--fresh", "--bogus"].map(String::from))
                    .is_err()
            );
            assert!(
                StartOptions::parse_fields(&["--fresh"].map(String::from))
                    .expect("no guest")
                    .0
                    .is_none()
            );
            assert!(StartOptions::parse_fields(&["xp", "vista"].map(String::from)).is_err());
        }

        fn plain_model() -> DeviceModel {
            DeviceModel {
                vga: "qxl".into(),
                install: None,
                cdrom: None,
                share: None,
                net: false,
            }
        }

        fn drive_specs(args: &[String]) -> Vec<&str> {
            args.iter()
                .enumerate()
                .filter(|(_, argument)| *argument == "-drive")
                .filter_map(|(index, _)| args.get(index + 1).map(String::as_str))
                .collect()
        }

        #[test]
        fn resume_command_line_only_adds_loadvm() {
            let model = plain_model();
            let fresh = qemu_args(Guest::Xp, &model, "none", None).expect("args");
            let resume = qemu_args(Guest::Xp, &model, "none", Some(SUSPEND_TAG)).expect("args");

            assert!(!fresh.iter().any(|argument| argument == "-loadvm"));
            let index = resume
                .iter()
                .position(|argument| argument == "-loadvm")
                .expect("-loadvm");
            assert_eq!(resume[index + 1], SUSPEND_TAG);
            assert_eq!(resume.len(), fresh.len() + 2);
            let mut without_loadvm = resume.clone();
            without_loadvm.drain(index..index + 2);
            assert_eq!(
                without_loadvm, fresh,
                "the rest of the command line is identical"
            );

            assert!(resume.windows(2).any(|pair| pair == ["-vga", "qxl"]));
            assert!(resume.windows(2).any(|pair| pair == ["-nic", "none"]));
            assert!(resume.windows(2).any(|pair| pair == ["-m", "1024"]));
            assert!(resume.windows(2).any(|pair| pair == ["-smp", "2"]));
            assert!(resume.windows(2).any(|pair| pair == ["-boot", "order=c"]));
            assert_eq!(
                drive_specs(&resume),
                ["file=disk.qcow2,format=qcow2,if=ide,index=0,media=disk"]
            );
        }

        #[test]
        fn resume_keeps_device_slots_when_media_is_gone() {
            let model = DeviceModel {
                vga: "cirrus".into(),
                install: Some(PathBuf::from("/nonexistent-bevel/installer.iso")),
                cdrom: Some(PathBuf::from("/nonexistent-bevel/driver.iso")),
                share: Some(PathBuf::from("/nonexistent-bevel/share")),
                net: true,
            };
            let args = qemu_args(Guest::Vista, &model, "none", Some(SUSPEND_TAG)).expect("args");
            assert_eq!(
                drive_specs(&args),
                [
                    "file=disk.qcow2,format=qcow2,if=ide,index=0,media=disk",
                    "if=ide,index=2,media=cdrom",
                    "if=ide,index=3,media=cdrom",
                    "if=ide,index=1,media=disk",
                ]
            );
            assert!(args.windows(2).any(|pair| pair == ["-vga", "cirrus"]));
            assert!(
                args.windows(2)
                    .any(|pair| pair == ["-nic", "user,model=rtl8139"])
            );
            assert!(args.windows(2).any(|pair| pair == ["-boot", "order=d"]));
            assert!(args.windows(2).any(|pair| pair == ["-m", "2048"]));
        }

        #[test]
        fn attached_media_is_canonicalized() {
            let dir = test_dir("media");
            let iso = dir.join("driver.iso");
            fs::write(&iso, b"iso").expect("iso");
            let model = DeviceModel {
                cdrom: Some(iso.clone()),
                share: Some(dir.clone()),
                ..plain_model()
            };
            let args = qemu_args(Guest::Xp, &model, "none", None).expect("args");
            let canonical = iso.canonicalize().expect("canonical iso");
            assert!(
                drive_specs(&args).contains(
                    &format!(
                        "file={},format=raw,if=ide,index=3,media=cdrom,readonly=on",
                        canonical.display()
                    )
                    .as_str()
                )
            );
            assert!(
                drive_specs(&args).contains(
                    &format!(
                        "file=fat:rw:{},format=raw,if=ide,index=1,media=disk",
                        dir.canonicalize().expect("canonical dir").display()
                    )
                    .as_str()
                )
            );

            let comma = dir.join("a,b.iso");
            fs::write(&comma, b"iso").expect("comma iso");
            let model = DeviceModel {
                cdrom: Some(comma),
                ..plain_model()
            };
            assert!(qemu_args(Guest::Xp, &model, "none", None).is_err());

            let missing = DeviceModel {
                share: Some(dir.join("gone")),
                ..plain_model()
            };
            assert!(
                qemu_args(Guest::Xp, &missing, "none", None).is_err(),
                "a fresh start still reports missing media"
            );
            assert!(
                qemu_args(Guest::Xp, &missing, "none", Some(SUSPEND_TAG)).is_ok(),
                "a resume leaves the slot empty"
            );
            let _ = fs::remove_dir_all(dir);
        }

        #[test]
        fn device_model_round_trips_through_the_marker() {
            let dir = test_dir("marker");
            let vm = Vm {
                guest: Guest::Xp,
                dir: dir.clone(),
            };
            assert_eq!(read_marker(&vm).expect("absent"), None);

            let model = DeviceModel {
                vga: "cirrus".into(),
                install: Some(PathBuf::from("/isos/xp sp3.iso")),
                cdrom: None,
                share: Some(PathBuf::from("/drivers/xp")),
                net: true,
            };
            fs::write(vm.marker(), suspend_config(&model)).expect("marker");
            let config = fs::read_to_string(vm.marker()).expect("read marker");
            assert!(config.contains(&format!("tag={SUSPEND_TAG}")));
            assert!(config.contains("suspended="));
            assert_eq!(read_marker(&vm).expect("read"), Some(model));

            fs::write(vm.marker(), "not a marker\n").expect("bad marker");
            assert!(read_marker(&vm).is_err());
            let _ = fs::remove_dir_all(dir);
        }

        #[test]
        fn device_model_is_rebuilt_from_the_running_command_line() {
            let argv = [
                "-name",
                "bevel-xp",
                "-drive",
                "file=disk.qcow2,format=qcow2,if=ide,index=0,media=disk",
                "-cdrom",
                "/isos/xp.iso",
                "-drive",
                "file=/drivers/driver.iso,format=raw,if=ide,index=3,media=cdrom,readonly=on",
                "-drive",
                "file=fat:rw:/drivers,format=raw,if=ide,index=1,media=disk",
                "-vga",
                "cirrus",
                "-nic",
                "user,model=rtl8139",
            ]
            .map(String::from);
            assert_eq!(
                DeviceModel::from_qemu_argv(&argv),
                DeviceModel {
                    vga: "cirrus".into(),
                    install: Some(PathBuf::from("/isos/xp.iso")),
                    cdrom: Some(PathBuf::from("/drivers/driver.iso")),
                    share: Some(PathBuf::from("/drivers")),
                    net: true,
                }
            );

            let plain = qemu_args(Guest::Xp, &plain_model(), "none", None).expect("args");
            assert_eq!(DeviceModel::from_qemu_argv(&plain), plain_model());
            assert_eq!(
                DeviceModel::from_qemu_argv(&[]),
                plain_model(),
                "an unreadable /proc falls back to the defaults"
            );
        }

        #[test]
        fn hmp_output_is_detected_and_unescaped() {
            let line = "{\"return\": \"Error: \\\"ide1-cd0\\\" is writable\\nsecond line\"}";
            assert_eq!(
                json_string(line, "return").as_deref(),
                Some("Error: \"ide1-cd0\" is writable\nsecond line")
            );
            assert_eq!(
                json_string("{\"return\": \"\"}", "return").as_deref(),
                Some("")
            );
            assert_eq!(json_string("{\"return\": 1}", "return"), None);

            assert_eq!(snapshot_error(""), None);
            assert_eq!(snapshot_error("\n"), None);
            assert_eq!(
                snapshot_error(
                    "Error: Device 'ide1-cd0' is writable but does not support snapshots\n"
                )
                .as_deref(),
                Some("Error: Device 'ide1-cd0' is writable but does not support snapshots")
            );
        }

        #[test]
        fn removable_devices_are_read_from_query_block() {
            let line = "{\"return\": [{\"device\": \"ide0-hd0\", \"removable\": false, \
                        \"locked\": false}, {\"device\": \"ide1-cd0\", \"removable\": true, \
                        \"locked\": false, \"inserted\": {\"file\": \"/isos/xp.iso\", \"ro\": true}}]}";
            assert_eq!(removable_devices(line), vec!["ide1-cd0".to_owned()]);
            assert!(removable_devices("{\"return\": []}").is_empty());
        }

        #[test]
        fn driver_directory_has_xp_and_vista_sections() {
            let dir = test_dir("qxl");
            for name in QXL_DRIVER_FILES {
                fs::write(dir.join(name), b"MZ").expect("driver file");
            }
            fs::write(dir.join("qxl.sys"), b"MZ qxl.sys").expect("qxl.sys");
            fs::write(dir.join("qxldd.dll"), b"MZ qxldd.dll").expect("qxldd.dll");
            fs::write(
                dir.join("qxl.inf"),
                "[Version]\nDriverVer = 07/17/2013,5.1.0.10018\n\
                 [q.NTx86]\n[q.NTx86.6.0]\n\
                 HKR,, DefaultSettings.BitsPerPel, %REG_DWORD%, 32\n",
            )
            .expect("qxl.inf");

            verify_driver_dir(&dir, Guest::Xp).expect("XP section");
            verify_driver_dir(&dir, Guest::Vista).expect("Vista section");

            fs::write(dir.join("qxl.inf"), "[Version]\nDriverVer = x\n[q.NTx86]\n")
                .expect("inf without Vista");
            assert!(verify_driver_dir(&dir, Guest::Vista).is_err());
            let _ = fs::remove_dir_all(dir);
        }
    }
}
