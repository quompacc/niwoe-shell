//! What the Hub's "Dieses Gerät" shows: processor, graphics, memory, disk
//! and system. Read once when the Hub first opens; none of it changes while
//! the session runs (DESIGN.md, "Ruhe statt Live-Werte"). A value that
//! cannot be read is left out, not shown as a dash.

use niwoe_i18n::t;
use std::fs;
use std::path::{Path, PathBuf};

/// Where the PCI name list lives on Void (`hwids`) and elsewhere.
const PCI_IDS: [&str; 2] = ["/usr/share/hwdata/pci.ids", "/usr/share/misc/pci.ids"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    Processor,
    Graphics,
    Memory,
    Disk,
    System,
}

impl Part {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Part::Processor => t!("Processor"),
            Part::Graphics => t!("Graphics"),
            Part::Memory => t!("Memory##RAM"),
            Part::Disk => t!("Disk"),
            Part::System => t!("System"),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Hardware {
    pub parts: Vec<(Part, String)>,
}

impl Hardware {
    pub(crate) fn gather(os_name: &str) -> Self {
        let read = |path: &str| fs::read_to_string(path).ok();
        let mut parts = Vec::new();
        if let Some(cpu) = read("/proc/cpuinfo").and_then(|s| processor(&s)) {
            parts.push((Part::Processor, cpu));
        }
        if let Some(gpu) = graphics() {
            parts.push((Part::Graphics, gpu));
        }
        if let Some(kib) = read("/proc/meminfo").and_then(|s| mem_total_kib(&s)) {
            parts.push((Part::Memory, memory(kib)));
        }
        if let Some(disk) = read("/proc/self/mounts").and_then(|s| root_disk(&s)) {
            parts.push((Part::Disk, disk));
        }
        parts.push((Part::System, system(os_name)));
        Self { parts }
    }
}

/// "NIWOE 0.28.9"; on another system its name comes first ("Void Linux ·
/// NIWOE 0.28.9").
fn system(os_name: &str) -> String {
    let niwoe = concat!("NIWOE ", env!("CARGO_PKG_VERSION"));
    if os_name == "NIWOE" {
        niwoe.to_string()
    } else {
        format!("{os_name} · {niwoe}")
    }
}

/// "Intel Core i9-14900 · 32 Threads" from /proc/cpuinfo.
fn processor(cpuinfo: &str) -> Option<String> {
    let model = cpuinfo
        .lines()
        .find_map(|l| l.strip_prefix("model name"))
        .and_then(|rest| rest.split_once(':'))
        .map(|(_, v)| clean_cpu_name(v))
        .filter(|v| !v.is_empty())?;
    let threads = cpuinfo
        .lines()
        .filter(|l| l.starts_with("processor"))
        .count();
    Some(if threads > 1 {
        t!(
            "{model} · {threads} threads",
            model = model,
            threads = threads
        )
    } else {
        model
    })
}

fn clean_cpu_name(name: &str) -> String {
    let name = name.split('@').next().unwrap_or(name);
    let name = name
        .replace("(R)", "")
        .replace("(TM)", "")
        .replace("(tm)", "");
    name.split_whitespace()
        .filter(|w| !matches!(*w, "CPU" | "Processor"))
        .filter(|w| !w.ends_with("-Core"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn mem_total_kib(meminfo: &str) -> Option<u64> {
    meminfo
        .lines()
        .find_map(|l| l.strip_prefix("MemTotal:"))?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

/// "62 GiB", or with one German decimal below 10 GiB ("7,8 GiB").
fn memory(kib: u64) -> String {
    let gib = kib as f64 / 1_048_576.0;
    if gib >= 10.0 {
        format!("{} GiB", gib.round() as u64)
    } else {
        format!("{} GiB", niwoe_i18n::decimal(gib, 1))
    }
}

/// The first graphics card's name: the NVIDIA driver's own, else the PCI
/// name list, else nothing.
fn graphics() -> Option<String> {
    if let Some(name) = nvidia_model() {
        return Some(name);
    }
    let card = fs::read_dir("/sys/class/drm")
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("card") && !n.contains('-'))
        })
        .min()?;
    let id = |file: &str| {
        fs::read_to_string(card.join("device").join(file))
            .ok()
            .map(|s| s.trim().trim_start_matches("0x").to_lowercase())
    };
    let (vendor, device) = (id("vendor")?, id("device")?);
    let ids = PCI_IDS.iter().find_map(|p| fs::read_to_string(p).ok())?;
    pci_name(&ids, &vendor, &device)
}

fn nvidia_model() -> Option<String> {
    let dir = fs::read_dir("/proc/driver/nvidia/gpus").ok()?;
    dir.flatten().find_map(|e| {
        let info = fs::read_to_string(e.path().join("information")).ok()?;
        info.lines()
            .find_map(|l| l.strip_prefix("Model:"))
            .map(|m| m.trim().to_string())
            .filter(|m| !m.is_empty())
    })
}

/// Look a card up in pci.ids: "NVIDIA GeForce RTX 4070 SUPER" from vendor
/// "NVIDIA Corporation" and device "AD104 [GeForce RTX 4070 SUPER]".
fn pci_name(ids: &str, vendor: &str, device: &str) -> Option<String> {
    let mut lines = ids.lines();
    // Find the vendor's line, then its device lines below it.
    lines.find(|l| {
        l.strip_prefix(vendor)
            .is_some_and(|rest| rest.starts_with("  "))
    })?;
    let device_name = lines
        .take_while(|l| l.starts_with('\t') || l.starts_with('#') || l.is_empty())
        .find_map(|l| {
            l.strip_prefix('\t')
                .and_then(|l| l.strip_prefix(device))
                .filter(|rest| rest.starts_with("  "))
                .map(str::trim)
        })?;
    // Only the big three are named; for others (virtual cards) the model
    // says enough and the company name would only add noise.
    let short_vendor = match vendor {
        "10de" => Some("NVIDIA"),
        "1002" => Some("AMD"),
        "8086" => Some("Intel"),
        _ => None,
    };
    let model = device_name
        .split_once('[')
        .and_then(|(_, rest)| rest.split_once(']'))
        .map_or(device_name, |(inner, _)| inner);
    Some(match short_vendor {
        Some(v) if !model.contains(v) => format!("{v} {model}"),
        _ => model.to_string(),
    })
}

/// "WD_BLACK SN770 · 2 TB" for the disk that holds `/`.
fn root_disk(mounts: &str) -> Option<String> {
    let device = mounts
        .lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>())
        .find(|f| f.get(1) == Some(&"/"))?
        .first()?
        .to_string();
    let name = fs::canonicalize(&device)
        .ok()?
        .file_name()?
        .to_str()?
        .to_string();
    let disk = whole_disk(&name)?;
    let base = Path::new("/sys/block").join(&disk);
    let sectors: u64 = fs::read_to_string(base.join("size"))
        .ok()?
        .trim()
        .parse()
        .ok()?;
    let size = disk_size(sectors * 512);
    let model = fs::read_to_string(base.join("device/model"))
        .ok()
        .map(|m| m.trim().to_string())
        .filter(|m| !m.is_empty());
    Some(match model {
        Some(model) => format!("{model} · {size}"),
        None => size,
    })
}

/// The disk under a partition or a mapped device (LUKS, LVM).
fn whole_disk(name: &str) -> Option<String> {
    let class = PathBuf::from("/sys/class/block").join(name);
    if let Some(slave) = fs::read_dir(class.join("slaves"))
        .ok()
        .and_then(|mut d| d.next())
        .and_then(|e| e.ok())
    {
        return whole_disk(slave.file_name().to_str()?);
    }
    if class.join("partition").exists() {
        let real = fs::canonicalize(&class).ok()?;
        return Some(real.parent()?.file_name()?.to_str()?.to_string());
    }
    Some(name.to_string())
}

/// Sizes as the box says them: decimal, "2 TB", "512 GB", "1,5 TB".
fn disk_size(bytes: u64) -> String {
    let tb = bytes as f64 / 1e12;
    if tb >= 1.0 {
        let rounded = (tb * 10.0).round() / 10.0;
        if (rounded - rounded.round()).abs() < f64::EPSILON {
            format!("{} TB", rounded as u64)
        } else {
            format!("{} TB", niwoe_i18n::decimal(rounded, 1))
        }
    } else {
        format!("{} GB", (bytes as f64 / 1e9).round() as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn processor_name_is_cleaned_and_counts_threads() {
        let info = "processor\t: 0\nmodel name\t: Intel(R) Core(TM) i9-14900 CPU @ 2.00GHz\nprocessor\t: 1\n";
        assert_eq!(
            processor(info).as_deref(),
            Some("Intel Core i9-14900 · 2 Threads")
        );
        let amd = "processor : 0\nmodel name : AMD Ryzen 7 7800X3D 8-Core Processor\n";
        assert_eq!(processor(amd).as_deref(), Some("AMD Ryzen 7 7800X3D"));
        assert_eq!(processor("flags : fpu\n"), None);
    }

    #[test]
    fn system_names_niwoe_once() {
        let niwoe = concat!("NIWOE ", env!("CARGO_PKG_VERSION"));
        assert_eq!(system("NIWOE"), niwoe);
        assert_eq!(system("Void Linux"), format!("Void Linux · {niwoe}"));
    }

    #[test]
    fn memory_rounds_like_a_label() {
        assert_eq!(memory(65_000_000), "62 GiB");
        assert_eq!(memory(8_178_000), "7,8 GiB");
        assert_eq!(mem_total_kib("MemTotal:  8178000 kB\n"), Some(8_178_000));
    }

    #[test]
    fn pci_names_use_the_bracketed_model() {
        let ids = "# comment\n10de  NVIDIA Corporation\n\t2783  AD104 [GeForce RTX 4070 SUPER]\n\t2784  AD104\n1af4  Red Hat, Inc.\n\t1050  Virtio 1.0 GPU\n";
        assert_eq!(
            pci_name(ids, "10de", "2783").as_deref(),
            Some("NVIDIA GeForce RTX 4070 SUPER")
        );
        assert_eq!(
            pci_name(ids, "1af4", "1050").as_deref(),
            Some("Virtio 1.0 GPU")
        );
        assert_eq!(pci_name(ids, "10de", "1050"), None);
        assert_eq!(pci_name(ids, "8086", "1050"), None);
    }

    #[test]
    fn disk_sizes_read_like_the_box() {
        assert_eq!(disk_size(2_000_398_934_016), "2 TB");
        assert_eq!(disk_size(1_500_000_000_000), "1,5 TB");
        assert_eq!(disk_size(512_110_190_592), "512 GB");
    }
}
