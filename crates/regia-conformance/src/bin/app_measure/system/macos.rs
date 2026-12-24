//! macOS: libproc for the processes and their footprint, Mach for the processor's load, sysctl for the machine.

use std::ffi::{CStr, CString, c_int, c_void};
use std::mem::MaybeUninit;

use super::{Listed, Machine};

/// What the `footprint` tool and the Activity Monitor call a process's memory: `phys_footprint`.
pub const MEMORY: &str = "phys_footprint";

pub fn processes() -> Vec<Listed> {
    // SAFETY: with no buffer the call answers how many there are.
    let count = unsafe { libc::proc_listallpids(std::ptr::null_mut(), 0) };
    // Room for the ones that start meanwhile.
    let mut pids = vec![0 as c_int; usize::try_from(count).unwrap_or(0) + 64];
    let size = size_of_val(pids.as_slice()) as c_int;
    // SAFETY: the buffer is as long as the size says.
    let count = unsafe { libc::proc_listallpids(pids.as_mut_ptr().cast(), size) };
    pids.truncate(usize::try_from(count).unwrap_or(0));
    pids.iter()
        .filter_map(|pid| {
            let info = info(u32::try_from(*pid).ok()?)?;
            // The longer name when there is one: the other is cut at 15 characters.
            let long = text(&info.pbi_name);
            Some(Listed {
                pid: info.pbi_pid,
                parent: info.pbi_ppid,
                name: if long.is_empty() {
                    text(&info.pbi_comm)
                } else {
                    long
                },
            })
        })
        .collect()
}

fn text(units: &[libc::c_char]) -> String {
    let bytes: Vec<u8> = units
        .iter()
        .take_while(|unit| **unit != 0)
        .map(|unit| *unit as u8)
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

fn info(pid: u32) -> Option<libc::proc_bsdinfo> {
    let mut info = MaybeUninit::<libc::proc_bsdinfo>::zeroed();
    let size = size_of::<libc::proc_bsdinfo>() as c_int;
    // SAFETY: the buffer is the struct this flavour fills, with its size; it is read only when all of it was written.
    unsafe {
        let written = libc::proc_pidinfo(
            c_int::try_from(pid).ok()?,
            libc::PROC_PIDTBSDINFO,
            0,
            info.as_mut_ptr().cast(),
            size,
        );
        (written == size).then(|| info.assume_init())
    }
}

/// When a process that still runs started, in microseconds.
pub fn started(pid: u32) -> Option<u64> {
    let info = info(pid)?;
    (info.pbi_status != libc::SZOMB)
        .then(|| info.pbi_start_tvsec * 1_000_000 + info.pbi_start_tvusec)
}

/// The process the system holds responsible for `pid`, or none where the system does not say. The function is in the
/// system's library and in no header, so it is looked up.
fn responsible(pid: u32) -> Option<u32> {
    type Ask = unsafe extern "C" fn(c_int) -> c_int;
    // SAFETY: the name ends with a zero; a symbol that is there has had this signature since 10.14.
    let answer = unsafe {
        let symbol = libc::dlsym(
            libc::RTLD_DEFAULT,
            c"responsibility_get_pid_responsible_for_pid".as_ptr(),
        );
        if symbol.is_null() {
            return None;
        }
        std::mem::transmute::<*mut c_void, Ask>(symbol)(c_int::try_from(pid).ok()?)
    };
    u32::try_from(answer).ok().filter(|answer| *answer > 0)
}

/// WebKit's processes are launchd's children: the app's are the ones the system holds the app responsible for, or the
/// terminal the app was started from. Where the system does not say, any that started after the app.
pub fn on_behalf(root: u32, process: &Listed) -> bool {
    if !process.name.starts_with("com.apple.WebKit") {
        return false;
    }
    match responsible(process.pid) {
        Some(answer) => answer == root || Some(answer) == responsible(root),
        None => true,
    }
}

pub fn memory(pid: u32) -> Option<u64> {
    let mut usage = MaybeUninit::<libc::rusage_info_v4>::zeroed();
    // SAFETY: the buffer is the struct of the version asked for, read only when the call filled it.
    unsafe {
        let status = libc::proc_pid_rusage(
            c_int::try_from(pid).ok()?,
            libc::RUSAGE_INFO_V4,
            usage.as_mut_ptr().cast(),
        );
        (status == 0).then(|| usage.assume_init().ri_phys_footprint)
    }
}

/// Busy and total time of every processor since the boot, in ticks.
#[allow(
    deprecated,
    reason = "libc points at another crate for Mach's calls, for this one use"
)]
pub fn processor_times() -> Option<(u64, u64)> {
    let mut load = MaybeUninit::<libc::host_cpu_load_info>::zeroed();
    let mut count = libc::HOST_CPU_LOAD_INFO_COUNT;
    // SAFETY: the buffer is the struct this flavour fills, with its length in words.
    let ticks = unsafe {
        let status = libc::host_statistics64(
            libc::mach_host_self(),
            libc::HOST_CPU_LOAD_INFO,
            load.as_mut_ptr().cast(),
            &mut count,
        );
        if status != libc::KERN_SUCCESS {
            return None;
        }
        load.assume_init().cpu_ticks
    };
    let total: u64 = ticks.iter().copied().map(u64::from).sum();
    let idle = u64::from(ticks[libc::CPU_STATE_IDLE as usize]);
    Some((total - idle, total))
}

/// Not read here: only Windows says it with one call.
pub fn window_shown(_pid: u32) -> Option<bool> {
    None
}

fn sysctl(name: &str) -> Option<Vec<u8>> {
    let name = CString::new(name).ok()?;
    let mut bytes = vec![0_u8; 256];
    let mut size = bytes.len();
    // SAFETY: the name ends with a zero, and `size` is the buffer's.
    let status = unsafe {
        libc::sysctlbyname(
            name.as_ptr(),
            bytes.as_mut_ptr().cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    bytes.truncate(size);
    (status == 0).then_some(bytes)
}

fn sysctl_text(name: &str) -> Option<String> {
    let bytes = sysctl(name)?;
    let text = CStr::from_bytes_until_nul(&bytes).ok()?;
    Some(text.to_string_lossy().trim().to_owned())
}

fn sysctl_number(name: &str) -> Option<u64> {
    let bytes = sysctl(name)?;
    match bytes.len() {
        4 => Some(u64::from(u32::from_ne_bytes(bytes.try_into().ok()?))),
        8 => Some(u64::from_ne_bytes(bytes.try_into().ok()?)),
        _ => None,
    }
}

pub fn machine() -> Machine {
    Machine {
        system: format!(
            "macOS {}",
            sysctl_text("kern.osproductversion").unwrap_or_else(|| "unknown".to_owned())
        ),
        processor: sysctl_text("machdep.cpu.brand_string")
            .unwrap_or_else(|| std::env::consts::ARCH.to_owned()),
        memory_gb: sysctl_number("hw.memsize").unwrap_or(0) as f64 / f64::from(1 << 30),
        not_a_reference: if sysctl_number("kern.hv_vmm_present") == Some(1) {
            vec!["a virtual machine".to_owned()]
        } else {
            Vec::new()
        },
    }
}
