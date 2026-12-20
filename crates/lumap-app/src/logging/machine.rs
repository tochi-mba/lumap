//! What the machine is, and how busy it and lumap are: the numbers that tell a starved lumap
//! from a slow one. Read through the `sysinfo` crate, off the frame loop.

use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

const MB: u64 = 1024 * 1024;

/// The system, asked again and again.
pub struct Machine {
    system: System,
    pid: Option<sysinfo::Pid>,
    cpus: usize,
}

impl std::fmt::Debug for Machine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Machine")
            .field("cpus", &self.cpus)
            .finish_non_exhaustive()
    }
}

/// How busy things are right now.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Load {
    /// The share of the whole machine's processors lumap uses, in percent.
    pub lumap_cpu: f32,
    /// The share of them everything uses, lumap included, in percent.
    pub machine_cpu: f32,
    /// Memory lumap holds, in megabytes.
    pub lumap_mb: u64,
    /// Memory the machine still has to give, in megabytes.
    pub free_mb: u64,
}

impl Load {
    /// What everything but lumap uses of the processors, in percent.
    pub fn others_cpu(&self) -> f32 {
        (self.machine_cpu - self.lumap_cpu).max(0.0)
    }
}

impl Machine {
    /// Opens the system; `None` where it cannot be read.
    pub fn new() -> Option<Self> {
        let mut system = System::new().ok()?;
        system.refresh_cpu_usage();
        system.refresh_memory();
        let cpus = system.cpus().len().max(1);
        Some(Self {
            system,
            pid: sysinfo::get_current_pid().ok(),
            cpus,
        })
    }

    /// Processors the system has.
    pub fn cpus(&self) -> usize {
        self.cpus
    }

    /// Memory the system has, in megabytes.
    pub fn memory_mb(&self) -> u64 {
        self.system.total_memory() / MB
    }

    /// The system's own name and version, such as `Windows 11 Pro`.
    pub fn os_version() -> String {
        System::long_os_version().unwrap_or_default()
    }

    /// Reads the load since the last call (the first call has nothing to compare with and
    /// reads no processor use).
    pub fn sample(&mut self) -> Load {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        let (mut lumap_cpu, mut lumap_mb) = (0.0, 0);
        if let Some(pid) = self.pid {
            self.system.refresh_processes_specifics(
                ProcessesToUpdate::Some(&[pid]),
                false,
                ProcessRefreshKind::nothing().with_cpu().with_memory(),
            );
            if let Some(process) = self.system.process(pid) {
                // sysinfo counts one processor as 100.
                lumap_cpu = process.cpu_usage() / self.cpus as f32;
                lumap_mb = process.memory() / MB;
            }
        }
        Load {
            lumap_cpu,
            machine_cpu: self.system.global_cpu_usage(),
            lumap_mb,
            free_mb: self.system.available_memory() / MB,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_machine_has_processors_and_memory_and_this_test_holds_some() {
        let Some(mut machine) = Machine::new() else {
            // A system sysinfo cannot read: nothing to check.
            return;
        };
        assert!(machine.cpus() >= 1);
        assert!(machine.memory_mb() > 0);
        let load = machine.sample();
        assert!(load.lumap_cpu >= 0.0 && load.machine_cpu >= 0.0);
        assert!(load.others_cpu() >= 0.0);
        let _ = Machine::os_version();
        assert!(format!("{machine:?}").contains("cpus"));
        let starved = Load {
            lumap_cpu: 6.0,
            machine_cpu: 99.0,
            ..Load::default()
        };
        assert!((starved.others_cpu() - 93.0).abs() < 0.001);
    }
}
