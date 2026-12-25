//! Windows: the tool help snapshot, each process's Private Bytes, the system's times and the registry.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use windows_sys::Win32::Foundation::{ERROR_SUCCESS, FILETIME, HWND, INVALID_HANDLE_VALUE, LPARAM};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOBOBJECT_BASIC_ACCOUNTING_INFORMATION,
    JobObjectBasicAccountingInformation, QueryInformationJobObject,
};
use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetExitCodeProcess, GetProcessTimes, GetSystemTimes, OpenProcess,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowThreadProcessId, IsWindowVisible,
};

use super::{Listed, Machine};

pub const MEMORY: &str = "Private Bytes";

/// What a process that has not ended answers as its exit code.
const STILL_ACTIVE: u32 = 259;

pub fn processes() -> Vec<Listed> {
    let mut found = Vec::new();
    // SAFETY: the snapshot's handle is owned here from its creation and closed on drop; the entry is the struct these
    // calls fill, with its size.
    unsafe {
        let raw = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if raw == INVALID_HANDLE_VALUE {
            return found;
        }
        let snapshot = OwnedHandle::from_raw_handle(raw);
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(snapshot.as_raw_handle(), &mut entry);
        while more != 0 {
            let file = wide(&entry.szExeFile);
            found.push(Listed {
                pid: entry.th32ProcessID,
                parent: entry.th32ParentProcessID,
                name: file.strip_suffix(".exe").unwrap_or(&file).to_owned(),
            });
            more = Process32NextW(snapshot.as_raw_handle(), &mut entry);
        }
    }
    found
}

/// A string up to its first zero.
fn wide(units: &[u16]) -> String {
    let end = units.iter().position(|unit| *unit == 0);
    String::from_utf16_lossy(&units[..end.unwrap_or(units.len())])
}

fn open(pid: u32) -> Option<OwnedHandle> {
    // SAFETY: plain values; the handle is owned from here.
    unsafe {
        let raw = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        (!raw.is_null()).then(|| OwnedHandle::from_raw_handle(raw))
    }
}

fn ticks(time: FILETIME) -> u64 {
    (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime)
}

/// When a process that still runs started, in the system's ticks.
pub fn started(pid: u32) -> Option<u64> {
    let process = open(pid)?;
    let mut code = 0;
    let mut times = [FILETIME::default(); 4];
    let [created, exited, kernel, user] = &mut times;
    // SAFETY: the handle is open and owned here, and the calls write to the locals given.
    let read = unsafe {
        GetExitCodeProcess(process.as_raw_handle(), &mut code) != 0
            && GetProcessTimes(process.as_raw_handle(), created, exited, kernel, user) != 0
    };
    (read && code == STILL_ACTIVE).then(|| ticks(times[0]))
}

/// Nothing on Windows starts on another's behalf: the webview's processes are the app's children.
pub fn on_behalf(_root: u32, _process: &Listed) -> bool {
    false
}

/// The memory a process asked for and shares with nobody, in bytes: the commit charge, as the prototype's
/// `PrivateMemorySize64`.
pub fn memory(pid: u32) -> Option<u64> {
    let process = open(pid)?;
    let size = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    let mut counters = PROCESS_MEMORY_COUNTERS_EX {
        cb: size,
        ..Default::default()
    };
    // SAFETY: the handle is open and owned here; the longer struct begins as the one the call names, and its size says
    // which it is.
    let read =
        unsafe { GetProcessMemoryInfo(process.as_raw_handle(), (&raw mut counters).cast(), size) };
    (read != 0).then_some(counters.PrivateUsage as u64)
}

/// This process and what it starts from now on, counted by the system in a job of its own: whether a child still runs is
/// one call, with no search through the machine's processes.
pub struct Children(OwnedHandle);

impl Children {
    pub fn count() -> Option<Children> {
        // SAFETY: the job's handle is owned from its creation, and the process's is the pseudo handle of this one.
        unsafe {
            let raw = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if raw.is_null() {
                return None;
            }
            let job = OwnedHandle::from_raw_handle(raw);
            (AssignProcessToJobObject(job.as_raw_handle(), GetCurrentProcess()) != 0)
                .then_some(Children(job))
        }
    }

    /// How many run now, this process left out.
    pub fn running(&self) -> Option<u32> {
        let mut info = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
        // SAFETY: the job is open and owned by `self`, and the struct is the one this class fills, with its size.
        let read = unsafe {
            QueryInformationJobObject(
                self.0.as_raw_handle(),
                JobObjectBasicAccountingInformation,
                (&raw mut info).cast(),
                size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>() as u32,
                std::ptr::null_mut(),
            )
        };
        (read != 0).then(|| info.ActiveProcesses.saturating_sub(1))
    }
}

/// Busy and total time of every processor since the start.
pub fn processor_times() -> Option<(u64, u64)> {
    let mut times = [FILETIME::default(); 3];
    let [idle, kernel, user] = &mut times;
    // SAFETY: the call writes to the locals given.
    if unsafe { GetSystemTimes(idle, kernel, user) } == 0 {
        return None;
    }
    // The kernel's time counts the idle one.
    let total = ticks(times[1]) + ticks(times[2]);
    Some((total.saturating_sub(ticks(times[0])), total))
}

/// Whether `pid` shows a window.
pub fn window_shown(pid: u32) -> Option<bool> {
    struct Look {
        pid: u32,
        seen: bool,
    }
    unsafe extern "system" fn each(window: HWND, look: LPARAM) -> i32 {
        // SAFETY: `look` is the address of the struct below, alive and unshared while EnumWindows runs.
        let look = unsafe { &mut *(look as *mut Look) };
        let mut owner = 0;
        // SAFETY: a window the system just named; the call writes to the local.
        let shown = unsafe {
            GetWindowThreadProcessId(window, &mut owner);
            IsWindowVisible(window) != 0
        };
        look.seen |= owner == look.pid && shown;
        i32::from(!look.seen)
    }
    let mut look = Look { pid, seen: false };
    // SAFETY: the callback matches the type and reads only `look`, which outlives the call. It returns zero when the
    // callback stops it, which is no error here.
    unsafe { EnumWindows(Some(each), &raw mut look as LPARAM) };
    Some(look.seen)
}

fn registry(key: &str, value: &str) -> Option<String> {
    let units = |text: &str| -> Vec<u16> { text.encode_utf16().chain([0]).collect() };
    let (key, value) = (units(key), units(value));
    let mut text = [0_u16; 256];
    let mut size = size_of_val(&text) as u32;
    // SAFETY: both names end with a zero, and `size` is the buffer's.
    let read = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            text.as_mut_ptr().cast(),
            &mut size,
        )
    };
    (read == ERROR_SUCCESS).then(|| wide(&text).trim().to_owned())
}

pub fn machine() -> Machine {
    let version = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let bios = r"HARDWARE\DESCRIPTION\System\BIOS";
    let mut memory = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: the struct has its length set, and the call fills it.
    unsafe { GlobalMemoryStatusEx(&mut memory) };
    // The model, never the processor's hypervisor bit: a Windows that hosts WSL has the bit too.
    let model = [
        registry(bios, "SystemManufacturer"),
        registry(bios, "SystemProductName"),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" ");
    Machine {
        system: format!(
            "Windows, build {}",
            registry(version, "CurrentBuildNumber").unwrap_or_else(|| "unknown".to_owned())
        ),
        processor: registry(
            r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
            "ProcessorNameString",
        )
        .unwrap_or_else(|| "unknown processor".to_owned()),
        memory_gb: memory.ullTotalPhys as f64 / f64::from(1 << 30),
        not_a_reference: if crate::is_virtual(&model) {
            vec!["a virtual machine".to_owned()]
        } else {
            Vec::new()
        },
    }
}
