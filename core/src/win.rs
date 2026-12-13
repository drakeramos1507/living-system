// Minimal Win32 bindings used by the telemetry collector.
// Deliberately narrow: no external Windows crate, no shelling out to netstat.
#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::ffi::{c_void, OsStr};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr;

pub type HANDLE = *mut c_void;
pub type BOOL = i32;

const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
const PROCESS_QUERY_INFORMATION: u32 = 0x0400;
const PROCESS_VM_READ: u32 = 0x0010;
const TH32CS_SNAPPROCESS: u32 = 0x00000002;
const TOKEN_QUERY: u32 = 0x0008;
const TOKEN_USER_CLASS: i32 = 1;
const TOKEN_ELEVATION_CLASS: i32 = 20;
pub const AF_INET: u32 = 2;
pub const AF_INET6: u32 = 23;
pub const TCP_TABLE_OWNER_PID_ALL: u32 = 5;
pub const UDP_TABLE_OWNER_PID: u32 = 1;
const ERROR_INSUFFICIENT_BUFFER: u32 = 122;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FILETIME {
    pub dwLowDateTime: u32,
    pub dwHighDateTime: u32,
}

#[repr(C)]
pub struct PROCESSENTRY32W {
    pub dwSize: u32,
    pub cntUsage: u32,
    pub th32ProcessID: u32,
    pub th32DefaultHeapID: usize,
    pub th32ModuleID: u32,
    pub cntThreads: u32,
    pub th32ParentProcessID: u32,
    pub pcParentClassBase: i32,
    pub dwFlags: u32,
    pub szExeFile: [u16; 260],
}

#[repr(C)]
pub struct PROCESS_MEMORY_COUNTERS {
    pub cb: u32,
    pub PageFaultCount: u32,
    pub PeakWorkingSetSize: usize,
    pub WorkingSetSize: usize,
    pub QuotaPeakPagedPoolUsage: usize,
    pub QuotaPagedPoolUsage: usize,
    pub QuotaPeakNonPagedPoolUsage: usize,
    pub QuotaNonPagedPoolUsage: usize,
    pub PagefileUsage: usize,
    pub PeakPagefileUsage: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MIB_TCPROW_OWNER_PID {
    pub dwState: u32,
    pub dwLocalAddr: u32,
    pub dwLocalPort: u32,
    pub dwRemoteAddr: u32,
    pub dwRemotePort: u32,
    pub dwOwningPid: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MIB_TCP6ROW_OWNER_PID {
    pub ucLocalAddr: [u8; 16],
    pub dwLocalScopeId: u32,
    pub dwLocalPort: u32,
    pub ucRemoteAddr: [u8; 16],
    pub dwRemoteScopeId: u32,
    pub dwRemotePort: u32,
    pub dwState: u32,
    pub dwOwningPid: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MIB_UDPROW_OWNER_PID {
    pub dwLocalAddr: u32,
    pub dwLocalPort: u32,
    pub dwOwningPid: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MIB_UDP6ROW_OWNER_PID {
    pub ucLocalAddr: [u8; 16],
    pub dwLocalScopeId: u32,
    pub dwLocalPort: u32,
    pub dwOwningPid: u32,
}

#[repr(C)]
pub struct SID_AND_ATTRIBUTES {
    pub Sid: *mut c_void,
    pub Attributes: u32,
}

#[repr(C)]
pub struct UNICODE_STRING {
    pub Length: u16,
    pub MaximumLength: u16,
    pub Buffer: *mut u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct IP_ADDR_STRING {
    pub Next: *mut IP_ADDR_STRING,
    pub IpAddress: [u8; 16],
    pub IpMask: [u8; 16],
    pub Context: u32,
}

#[repr(C)]
pub struct IP_ADAPTER_INFO {
    pub Next: *mut IP_ADAPTER_INFO,
    pub ComboIndex: u32,
    pub AdapterName: [u8; 260],
    pub Description: [u8; 132],
    pub AddressLength: u32,
    pub Address: [u8; 8],
    pub Index: u32,
    pub Type: u32,
    pub DhcpEnabled: u32,
    pub CurrentIpAddress: *mut IP_ADDR_STRING,
    pub IpAddressList: IP_ADDR_STRING,
    pub GatewayList: IP_ADDR_STRING,
    pub DhcpServer: IP_ADDR_STRING,
    pub HaveWins: i32,
    pub PrimaryWinsServer: IP_ADDR_STRING,
    pub SecondaryWinsServer: IP_ADDR_STRING,
    pub LeaseObtained: i64,
    pub LeaseExpires: i64,
}

#[repr(C)]
pub struct FIXED_INFO {
    pub HostName: [u8; 132],
    pub DomainName: [u8; 132],
    pub CurrentDnsServer: *mut IP_ADDR_STRING,
    pub DnsServerList: IP_ADDR_STRING,
    pub NodeType: u32,
    pub ScopeId: [u8; 260],
    pub EnableRouting: u32,
    pub EnableProxy: u32,
    pub EnableDns: u32,
}

#[repr(C)]
pub struct TOKEN_USER {
    pub User: SID_AND_ATTRIBUTES,
}

#[repr(C)]
pub struct TOKEN_ELEVATION {
    pub TokenIsElevated: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct GUID {
    pub Data1: u32,
    pub Data2: u16,
    pub Data3: u16,
    pub Data4: [u8; 8],
}

#[repr(C)]
pub struct WINTRUST_FILE_INFO {
    pub cbStruct: u32,
    pub pcwszFilePath: *const u16,
    pub hFile: HANDLE,
    pub pgKnownSubject: *const GUID,
}

#[repr(C)]
pub struct WINTRUST_DATA {
    pub cbStruct: u32,
    pub pPolicyCallbackData: *mut c_void,
    pub pSIPClientData: *mut c_void,
    pub dwUIChoice: u32,
    pub fdwRevocationChecks: u32,
    pub dwUnionChoice: u32,
    pub pFile: *mut WINTRUST_FILE_INFO,
    pub dwStateAction: u32,
    pub hWVTStateData: HANDLE,
    pub pwszURLReference: *const u16,
    pub dwProvFlags: u32,
    pub dwUIContext: u32,
    pub pSignatureSettings: *mut c_void,
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateToolhelp32Snapshot(dwFlags: u32, th32ProcessID: u32) -> HANDLE;
    fn Process32FirstW(hSnapshot: HANDLE, lppe: *mut PROCESSENTRY32W) -> BOOL;
    fn Process32NextW(hSnapshot: HANDLE, lppe: *mut PROCESSENTRY32W) -> BOOL;
    fn OpenProcess(dwDesiredAccess: u32, bInheritHandle: BOOL, dwProcessId: u32) -> HANDLE;
    fn CloseHandle(hObject: HANDLE) -> BOOL;
    fn QueryFullProcessImageNameW(
        hProcess: HANDLE,
        dwFlags: u32,
        lpExeName: *mut u16,
        lpdwSize: *mut u32,
    ) -> BOOL;
    fn GetCurrentThread() -> HANDLE;
    fn SetThreadPriority(hThread: HANDLE, nPriority: i32) -> BOOL;
    fn GetProcessTimes(
        hProcess: HANDLE,
        lpCreationTime: *mut FILETIME,
        lpExitTime: *mut FILETIME,
        lpKernelTime: *mut FILETIME,
        lpUserTime: *mut FILETIME,
    ) -> BOOL;
    fn GetCurrentProcess() -> HANDLE;
    fn GetCurrentProcessId() -> u32;
    fn GetSystemTimes(
        lpIdleTime: *mut FILETIME,
        lpKernelTime: *mut FILETIME,
        lpUserTime: *mut FILETIME,
    ) -> BOOL;
}

#[link(name = "psapi")]
extern "system" {
    fn GetProcessMemoryInfo(
        hProcess: HANDLE,
        pPsapiCounters: *mut PROCESS_MEMORY_COUNTERS,
        cb: u32,
    ) -> BOOL;
}

#[link(name = "advapi32")]
extern "system" {
    fn OpenProcessToken(ProcessHandle: HANDLE, DesiredAccess: u32, TokenHandle: *mut HANDLE)
        -> BOOL;
    fn GetTokenInformation(
        TokenHandle: HANDLE,
        TokenInformationClass: i32,
        TokenInformation: *mut c_void,
        TokenInformationLength: u32,
        ReturnLength: *mut u32,
    ) -> BOOL;
    fn LookupAccountSidW(
        lpSystemName: *const u16,
        lpSid: *mut c_void,
        Name: *mut u16,
        cchName: *mut u32,
        ReferencedDomainName: *mut u16,
        cchReferencedDomainName: *mut u32,
        peUse: *mut i32,
    ) -> BOOL;
}

#[link(name = "iphlpapi")]
extern "system" {
    fn GetExtendedTcpTable(
        pTcpTable: *mut c_void,
        pdwSize: *mut u32,
        bOrder: BOOL,
        ulAf: u32,
        TableClass: u32,
        Reserved: u32,
    ) -> u32;
    fn GetExtendedUdpTable(
        pUdpTable: *mut c_void,
        pdwSize: *mut u32,
        bOrder: BOOL,
        ulAf: u32,
        TableClass: u32,
        Reserved: u32,
    ) -> u32;
    fn GetAdaptersInfo(pAdapterInfo: *mut IP_ADAPTER_INFO, pOutBufLen: *mut u32) -> u32;
    fn GetNetworkParams(pFixedInfo: *mut FIXED_INFO, pOutBufLen: *mut u32) -> u32;
}

#[link(name = "ntdll")]
extern "system" {
    fn NtQueryInformationProcess(
        ProcessHandle: HANDLE,
        ProcessInformationClass: u32,
        ProcessInformation: *mut c_void,
        ProcessInformationLength: u32,
        ReturnLength: *mut u32,
    ) -> i32;
}

#[link(name = "wintrust")]
extern "system" {
    fn WinVerifyTrust(hwnd: HANDLE, pgAction: *const GUID, pWVTData: *mut c_void) -> i32;
}

static WINTRUST_ACTION_GENERIC_VERIFY_V2: GUID = GUID {
    Data1: 0x00AA_C56B,
    Data2: 0xCD44,
    Data3: 0x11D0,
    Data4: [0x8C, 0xC2, 0x00, 0xC0, 0x4F, 0xC2, 0x95, 0xEE],
};

pub fn wide(value: &str) -> Vec<u16> {
    OsStr::new(value).encode_wide().chain(std::iter::once(0)).collect()
}

fn wide_path(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
}

pub fn filetime_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | ft.dwLowDateTime as u64
}

pub fn filetime_iso(ft: FILETIME) -> Option<String> {
    let ticks = filetime_u64(ft);
    if ticks == 0 {
        return None;
    }
    let unix_100ns = ticks as i128 - 116_444_736_000_000_000i128;
    let secs = (unix_100ns / 10_000_000) as i64;
    chrono::DateTime::from_timestamp(secs, 0).map(|d| d.to_rfc3339())
}

#[derive(Clone)]
pub struct RawProcess {
    pub pid: u32,
    pub name: String,
    pub exe: Option<PathBuf>,
    pub parent_pid: u32,
    pub user: Option<String>,
    pub created: Option<String>,
    /// Raw creation FILETIME. Used together with the PID as the process identity.
    pub created_ticks: u64,
    pub kernel_100ns: u64,
    pub user_100ns: u64,
    pub working_set: u64,
}

fn process_name(entry: &PROCESSENTRY32W) -> String {
    let len = entry
        .szExeFile
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(entry.szExeFile.len());
    String::from_utf16_lossy(&entry.szExeFile[..len])
}

fn image_path(handle: HANDLE) -> Option<PathBuf> {
    let mut buf = vec![0u16; 32_768];
    let mut size = buf.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut size) };
    if ok == 0 || size == 0 {
        return None;
    }
    Some(PathBuf::from(String::from_utf16_lossy(&buf[..size as usize])))
}

fn times(handle: HANDLE) -> Option<(FILETIME, u64, u64)> {
    let mut creation = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut exit = creation;
    let mut kernel = creation;
    let mut user = creation;
    let ok = unsafe { GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user) };
    if ok == 0 {
        return None;
    }
    Some((
        creation,
        filetime_u64(kernel),
        filetime_u64(user),
    ))
}

fn memory_handle(handle: HANDLE) -> u64 {
    if handle.is_null() {
        return 0;
    }
    let mut counters: PROCESS_MEMORY_COUNTERS = unsafe { std::mem::zeroed() };
    counters.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    let ok = unsafe {
        GetProcessMemoryInfo(
            handle,
            &mut counters,
            std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        )
    };
    if ok == 0 {
        0
    } else {
        counters.WorkingSetSize as u64
    }
}

fn account_name_handle(handle: HANDLE) -> Option<String> {
    if handle.is_null() {
        return None;
    }
    let mut token: HANDLE = ptr::null_mut();
    let opened = unsafe { OpenProcessToken(handle, TOKEN_QUERY, &mut token) };
    if opened == 0 {
        return None;
    }
    let mut size = 0u32;
    unsafe {
        GetTokenInformation(token, TOKEN_USER_CLASS, ptr::null_mut(), 0, &mut size);
    }
    if size == 0 {
        unsafe { CloseHandle(token) };
        return None;
    }
    let mut buf = vec![0u8; size as usize];
    let ok = unsafe {
        GetTokenInformation(
            token,
            TOKEN_USER_CLASS,
            buf.as_mut_ptr() as *mut c_void,
            size,
            &mut size,
        )
    };
    unsafe { CloseHandle(token) };
    if ok == 0 {
        return None;
    }
    let token_user = unsafe { &*(buf.as_ptr() as *const TOKEN_USER) };
    let sid = token_user.User.Sid;
    let mut name = vec![0u16; 256];
    let mut name_len = name.len() as u32;
    let mut domain = vec![0u16; 256];
    let mut domain_len = domain.len() as u32;
    let mut sid_type = 0i32;
    let ok = unsafe {
        LookupAccountSidW(
            ptr::null(),
            sid,
            name.as_mut_ptr(),
            &mut name_len,
            domain.as_mut_ptr(),
            &mut domain_len,
            &mut sid_type,
        )
    };
    if ok == 0 {
        return None;
    }
    let account = String::from_utf16_lossy(&name[..name_len as usize]);
    let domain_name = String::from_utf16_lossy(&domain[..domain_len as usize]);
    if domain_name.is_empty() {
        Some(account)
    } else {
        Some(format!("{}\\{}", domain_name, account))
    }
}

fn cstr(bytes: &[u8]) -> String {
    let len = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..len]).to_string()
}

/// Reads the command line via NtQueryInformationProcess(ProcessCommandLineInformation).
/// Requires only PROCESS_QUERY_LIMITED_INFORMATION. Returns None when Windows denies access.
pub fn command_line(pid: u32) -> Option<String> {
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return None;
    }
    let mut size = 0u32;
    unsafe {
        NtQueryInformationProcess(handle, 60, ptr::null_mut(), 0, &mut size);
    }
    if size == 0 {
        unsafe { CloseHandle(handle) };
        return None;
    }
    let mut buf = vec![0u8; size as usize];
    let status = unsafe {
        NtQueryInformationProcess(
            handle,
            60,
            buf.as_mut_ptr() as *mut c_void,
            size,
            &mut size,
        )
    };
    unsafe { CloseHandle(handle) };
    if status < 0 {
        return None;
    }
    let value = unsafe { &*(buf.as_ptr() as *const UNICODE_STRING) };
    if value.Buffer.is_null() || value.Length == 0 {
        return None;
    }
    let slice = unsafe { std::slice::from_raw_parts(value.Buffer, value.Length as usize / 2) };
    Some(String::from_utf16_lossy(slice))
}

/// Keep slow, optional work (file hashing, signature checks) below normal
/// priority so it cannot starve collection or the UI.
pub fn set_current_thread_low_priority() {
    unsafe {
        SetThreadPriority(GetCurrentThread(), -2);
    }
}

/// Per-process token elevation. None when the token cannot be opened (protected process).
pub fn process_elevation(pid: u32) -> Option<bool> {
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return None;
    }
    let mut token: HANDLE = ptr::null_mut();
    let opened = unsafe { OpenProcessToken(handle, TOKEN_QUERY, &mut token) };
    unsafe { CloseHandle(handle) };
    if opened == 0 || token.is_null() {
        return None;
    }
    let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
    let mut size = 0u32;
    let ok = unsafe {
        GetTokenInformation(
            token,
            TOKEN_ELEVATION_CLASS,
            &mut elevation as *mut TOKEN_ELEVATION as *mut c_void,
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut size,
        )
    };
    unsafe { CloseHandle(token) };
    if ok == 0 {
        None
    } else {
        Some(elevation.TokenIsElevated != 0)
    }
}

pub struct InterfaceInfo {
    pub name: String,
    pub description: String,
    pub mac: String,
    pub ipv4: Vec<String>,
    pub gateways: Vec<String>,
}

fn addr_list(mut list: *const IP_ADDR_STRING) -> Vec<String> {
    let mut out = Vec::new();
    let mut guard = 0;
    while !list.is_null() && guard < 64 {
        let item = unsafe { &*list };
        let value = cstr(&item.IpAddress);
        if !value.is_empty() && value != "0.0.0.0" {
            out.push(value);
        }
        list = item.Next;
        guard += 1;
    }
    out
}

pub fn interfaces() -> Vec<InterfaceInfo> {
    let mut size = 0u32;
    let rc = unsafe { GetAdaptersInfo(ptr::null_mut(), &mut size) };
    // 111 = ERROR_BUFFER_OVERFLOW, which is the expected first call result.
    if rc != 111 || size == 0 {
        return Vec::new();
    }
    for _ in 0..3 {
        let mut buf = vec![0u8; size as usize];
        let rc = unsafe { GetAdaptersInfo(buf.as_mut_ptr() as *mut IP_ADAPTER_INFO, &mut size) };
        if rc == 0 {
            let mut out = Vec::new();
            let mut current = buf.as_ptr() as *const IP_ADAPTER_INFO;
            let mut guard = 0;
            while !current.is_null() && guard < 128 {
                let adapter = unsafe { &*current };
                let mut mac = String::new();
                let len = (adapter.AddressLength as usize).min(8);
                for (i, byte) in adapter.Address[..len].iter().enumerate() {
                    if i > 0 {
                        mac.push(':');
                    }
                    mac.push_str(&format!("{:02X}", byte));
                }
                out.push(InterfaceInfo {
                    name: cstr(&adapter.Description),
                    description: cstr(&adapter.Description),
                    mac,
                    ipv4: addr_list(&adapter.IpAddressList),
                    gateways: addr_list(&adapter.GatewayList),
                });
                current = adapter.Next;
                guard += 1;
            }
            return out;
        }
        if rc != 111 {
            return Vec::new();
        }
    }
    Vec::new()
}

pub struct NetworkConfig {
    pub hostname: String,
    pub domain: String,
    pub dns_servers: Vec<String>,
}

pub fn network_config() -> Option<NetworkConfig> {
    let mut size = 0u32;
    let rc = unsafe { GetNetworkParams(ptr::null_mut(), &mut size) };
    if rc != 111 || size == 0 {
        return None;
    }
    let mut buf = vec![0u8; size as usize];
    let rc = unsafe { GetNetworkParams(buf.as_mut_ptr() as *mut FIXED_INFO, &mut size) };
    if rc != 0 {
        return None;
    }
    let info = unsafe { &*(buf.as_ptr() as *const FIXED_INFO) };
    let mut dns = Vec::new();
    let mut current: *const IP_ADDR_STRING = &info.DnsServerList;
    let mut guard = 0;
    while !current.is_null() && guard < 16 {
        let item = unsafe { &*current };
        let value = cstr(&item.IpAddress);
        if !value.is_empty() && value != "0.0.0.0" {
            dns.push(value);
        }
        current = item.Next;
        guard += 1;
    }
    Some(NetworkConfig {
        hostname: cstr(&info.HostName),
        domain: cstr(&info.DomainName),
        dns_servers: dns,
    })
}

/// Static process facts (image path, account name) are immutable for a given
/// PID + creation time, so callers can pass a cache to avoid re-opening tokens
/// and querying image paths on every tick.
pub type IdentityCache = std::collections::HashMap<String, (Option<PathBuf>, Option<String>)>;

pub fn enumerate_processes() -> Vec<RawProcess> {
    let mut cache = IdentityCache::new();
    enumerate_processes_cached(&mut cache)
}

pub fn enumerate_processes_cached(cache: &mut IdentityCache) -> Vec<RawProcess> {
    let mut out = Vec::new();
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == usize::MAX as HANDLE || snapshot.is_null() {
        return out;
    }
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    let mut ok = unsafe { Process32FirstW(snapshot, &mut entry) };
    while ok != 0 {
        let pid = entry.th32ProcessID;
        let name = process_name(&entry);
        let mut exe = None;
        let mut user = None;
        let mut created = None;
        let mut created_ticks = 0u64;
        let mut kernel_100ns = 0;
        let mut user_100ns = 0;
        let mut working_set = 0u64;
        if pid != 0 {
            // One handle per process: full access first, then the limited fallback
            // used for protected processes.
            let mut handle = unsafe {
                OpenProcess(
                    PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_QUERY_INFORMATION | PROCESS_VM_READ,
                    0,
                    pid,
                )
            };
            if handle.is_null() {
                handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
            }
            if !handle.is_null() {
                if let Some((creation, kernel, user_time)) = times(handle) {
                    created_ticks = filetime_u64(creation);
                    created = filetime_iso(creation);
                    kernel_100ns = kernel;
                    user_100ns = user_time;
                }
                let identity = if created_ticks > 0 {
                    Some(format!("{}:{:x}", pid, created_ticks))
                } else {
                    None
                };
                match identity {
                    Some(key) => {
                        if let Some((cached_exe, cached_user)) = cache.get(&key) {
                            exe = cached_exe.clone();
                            user = cached_user.clone();
                        } else {
                            exe = image_path(handle);
                            user = account_name_handle(handle);
                            cache.insert(key, (exe.clone(), user.clone()));
                        }
                    }
                    None => {
                        exe = image_path(handle);
                        user = account_name_handle(handle);
                    }
                }
                working_set = memory_handle(handle);
                unsafe { CloseHandle(handle) };
            }
        }
        out.push(RawProcess {
            pid,
            name,
            exe,
            parent_pid: entry.th32ParentProcessID,
            user,
            created,
            created_ticks,
            kernel_100ns,
            user_100ns,
            working_set,
        });
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        ok = unsafe { Process32NextW(snapshot, &mut entry) };
    }
    unsafe { CloseHandle(snapshot) };
    out
}

pub fn is_elevated() -> bool {
    let handle = unsafe { GetCurrentProcess() };
    let mut token: HANDLE = ptr::null_mut();
    let ok = unsafe { OpenProcessToken(handle, TOKEN_QUERY, &mut token) };
    if ok == 0 {
        return false;
    }
    let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
    let mut size = 0u32;
    let ok = unsafe {
        GetTokenInformation(
            token,
            TOKEN_ELEVATION_CLASS,
            &mut elevation as *mut TOKEN_ELEVATION as *mut c_void,
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut size,
        )
    };
    unsafe { CloseHandle(token) };
    ok != 0 && elevation.TokenIsElevated != 0
}

pub fn own_pid() -> u32 {
    unsafe { GetCurrentProcessId() }
}

pub fn own_times() -> (u64, u64) {
    let handle = unsafe { GetCurrentProcess() };
    match times(handle) {
        Some((_, kernel, user)) => (kernel, user),
        None => (0, 0),
    }
}

pub fn own_memory() -> u64 {
    memory_handle(unsafe { GetCurrentProcess() })
}

pub fn system_times() -> Option<(u64, u64, u64)> {
    let mut idle = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut kernel = idle;
    let mut user = idle;
    let ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
    if ok == 0 {
        return None;
    }
    Some((
        filetime_u64(idle),
        filetime_u64(kernel),
        filetime_u64(user),
    ))
}

fn tcp_table(af: u32) -> Vec<u8> {
    let mut size = 0u32;
    unsafe {
        GetExtendedTcpTable(
            ptr::null_mut(),
            &mut size,
            0,
            af,
            TCP_TABLE_OWNER_PID_ALL,
            0,
        );
    }
    if size == 0 {
        return Vec::new();
    }
    for _ in 0..4 {
        let mut buf = vec![0u8; size as usize];
        let rc = unsafe {
            GetExtendedTcpTable(
                buf.as_mut_ptr() as *mut c_void,
                &mut size,
                0,
                af,
                TCP_TABLE_OWNER_PID_ALL,
                0,
            )
        };
        if rc == 0 {
            return buf;
        }
        if rc != ERROR_INSUFFICIENT_BUFFER {
            return Vec::new();
        }
    }
    Vec::new()
}

fn udp_table(af: u32) -> Vec<u8> {
    let mut size = 0u32;
    unsafe {
        GetExtendedUdpTable(
            ptr::null_mut(),
            &mut size,
            0,
            af,
            UDP_TABLE_OWNER_PID,
            0,
        );
    }
    if size == 0 {
        return Vec::new();
    }
    for _ in 0..4 {
        let mut buf = vec![0u8; size as usize];
        let rc = unsafe {
            GetExtendedUdpTable(
                buf.as_mut_ptr() as *mut c_void,
                &mut size,
                0,
                af,
                UDP_TABLE_OWNER_PID,
                0,
            )
        };
        if rc == 0 {
            return buf;
        }
        if rc != ERROR_INSUFFICIENT_BUFFER {
            return Vec::new();
        }
    }
    Vec::new()
}

pub struct RawTcp {
    pub v6: bool,
    pub state: u32,
    pub local_addr: [u8; 16],
    pub local_port: u16,
    pub remote_addr: [u8; 16],
    pub remote_port: u16,
    pub pid: u32,
}

pub struct RawUdp {
    pub v6: bool,
    pub local_addr: [u8; 16],
    pub local_port: u16,
    pub pid: u32,
}

pub fn tcp_connections() -> Vec<RawTcp> {
    let mut out = Vec::new();
    let v4 = tcp_table(AF_INET);
    if v4.len() >= 4 {
        let count = u32::from_ne_bytes(v4[0..4].try_into().unwrap()) as usize;
        let row_size = std::mem::size_of::<MIB_TCPROW_OWNER_PID>();
        for i in 0..count {
            let offset = 4 + i * row_size;
            if offset + row_size > v4.len() {
                break;
            }
            let row = unsafe { ptr::read_unaligned(v4[offset..].as_ptr() as *const MIB_TCPROW_OWNER_PID) };
            let mut local = [0u8; 16];
            local[..4].copy_from_slice(&row.dwLocalAddr.to_ne_bytes());
            let mut remote = [0u8; 16];
            remote[..4].copy_from_slice(&row.dwRemoteAddr.to_ne_bytes());
            out.push(RawTcp {
                v6: false,
                state: row.dwState,
                local_addr: local,
                local_port: port_from_mib(row.dwLocalPort),
                remote_addr: remote,
                remote_port: port_from_mib(row.dwRemotePort),
                pid: row.dwOwningPid,
            });
        }
    }
    let v6 = tcp_table(AF_INET6);
    if v6.len() >= 4 {
        let count = u32::from_ne_bytes(v6[0..4].try_into().unwrap()) as usize;
        let row_size = std::mem::size_of::<MIB_TCP6ROW_OWNER_PID>();
        for i in 0..count {
            let offset = 4 + i * row_size;
            if offset + row_size > v6.len() {
                break;
            }
            let row = unsafe { ptr::read_unaligned(v6[offset..].as_ptr() as *const MIB_TCP6ROW_OWNER_PID) };
            out.push(RawTcp {
                v6: true,
                state: row.dwState,
                local_addr: row.ucLocalAddr,
                local_port: port_from_mib(row.dwLocalPort),
                remote_addr: row.ucRemoteAddr,
                remote_port: port_from_mib(row.dwRemotePort),
                pid: row.dwOwningPid,
            });
        }
    }
    out
}

pub fn udp_endpoints() -> Vec<RawUdp> {
    let mut out = Vec::new();
    let v4 = udp_table(AF_INET);
    if v4.len() >= 4 {
        let count = u32::from_ne_bytes(v4[0..4].try_into().unwrap()) as usize;
        let row_size = std::mem::size_of::<MIB_UDPROW_OWNER_PID>();
        for i in 0..count {
            let offset = 4 + i * row_size;
            if offset + row_size > v4.len() {
                break;
            }
            let row = unsafe { ptr::read_unaligned(v4[offset..].as_ptr() as *const MIB_UDPROW_OWNER_PID) };
            let mut local = [0u8; 16];
            local[..4].copy_from_slice(&row.dwLocalAddr.to_ne_bytes());
            out.push(RawUdp {
                v6: false,
                local_addr: local,
                local_port: port_from_mib(row.dwLocalPort),
                pid: row.dwOwningPid,
            });
        }
    }
    let v6 = udp_table(AF_INET6);
    if v6.len() >= 4 {
        let count = u32::from_ne_bytes(v6[0..4].try_into().unwrap()) as usize;
        let row_size = std::mem::size_of::<MIB_UDP6ROW_OWNER_PID>();
        for i in 0..count {
            let offset = 4 + i * row_size;
            if offset + row_size > v6.len() {
                break;
            }
            let row = unsafe { ptr::read_unaligned(v6[offset..].as_ptr() as *const MIB_UDP6ROW_OWNER_PID) };
            out.push(RawUdp {
                v6: true,
                local_addr: row.ucLocalAddr,
                local_port: port_from_mib(row.dwLocalPort),
                pid: row.dwOwningPid,
            });
        }
    }
    out
}

fn port_from_mib(value: u32) -> u16 {
    ((value & 0xFFFF) as u16).to_be()
}

pub fn verify_signature(path: &Path) -> String {
    let wide_path = wide_path(path);
    let mut file_info = WINTRUST_FILE_INFO {
        cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: wide_path.as_ptr(),
        hFile: ptr::null_mut(),
        pgKnownSubject: ptr::null(),
    };
    let mut data = WINTRUST_DATA {
        cbStruct: std::mem::size_of::<WINTRUST_DATA>() as u32,
        pPolicyCallbackData: ptr::null_mut(),
        pSIPClientData: ptr::null_mut(),
        dwUIChoice: 2,
        fdwRevocationChecks: 0,
        dwUnionChoice: 1,
        pFile: &mut file_info,
        dwStateAction: 0,
        hWVTStateData: ptr::null_mut(),
        pwszURLReference: ptr::null(),
        // Offline verification only: use the local cache, never contact the network.
        dwProvFlags: 0x0000_1000 | 0x0000_0010,
        dwUIContext: 0,
        pSignatureSettings: ptr::null_mut(),
    };
    let status = unsafe {
        WinVerifyTrust(
            ptr::null_mut(),
            &WINTRUST_ACTION_GENERIC_VERIFY_V2,
            &mut data as *mut WINTRUST_DATA as *mut c_void,
        )
    };
    match status as u32 {
        0 => "Valid".to_string(),
        0x800B_0100 => "Unsigned".to_string(),
        0x800B_0109 => "Untrusted root".to_string(),
        0x800B_0101 => "Expired".to_string(),
        0x800B_010C => "Revoked".to_string(),
        0x800B_0110 => "Wrong usage".to_string(),
        0x8009_6010 => "Invalid (digest mismatch)".to_string(),
        0x8009_2006 => "Invalid signature".to_string(),
        other => format!("Unverified ({:#010X})", other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn port_decoding_is_network_order() {
        // 0x5000 in network byte order is port 80.
        assert_eq!(port_from_mib(0x5000), 80);
    }

    #[test]
    fn own_process_is_elevation_probe_safe() {
        let _ = is_elevated();
    }
}
