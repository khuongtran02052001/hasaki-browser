//! Read listener endpoints without connecting to any service.
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

pub fn local_listener(ip: IpAddr, network_port: u32) -> Option<SocketAddr> {
    let port = u16::from_be(network_port as u16);
    if port == 0 {
        return None;
    }
    let host = match ip {
        IpAddr::V4(Ipv4Addr::UNSPECIFIED | Ipv4Addr::LOCALHOST) => IpAddr::V4(Ipv4Addr::LOCALHOST),
        IpAddr::V6(Ipv6Addr::LOCALHOST) => ip,
        _ => return None,
    };
    Some(SocketAddr::new(host, port))
}

#[cfg(windows)]
pub fn listeners() -> Vec<SocketAddr> {
    use windows_sys::Win32::{
        Foundation::ERROR_INSUFFICIENT_BUFFER,
        NetworkManagement::IpHelper::*,
        Networking::WinSock::{AF_INET, AF_INET6},
    };
    // Both OWNER_PID tables consist of one DWORD count and DWORD-aligned rows.
    let mut buffer = vec![0u32; 4096];
    let mut endpoints = vec![];
    for family in [AF_INET, AF_INET6] {
        for _ in 0..3 {
            let mut bytes = (buffer.len() * 4) as u32;
            let status = unsafe {
                GetExtendedTcpTable(
                    buffer.as_mut_ptr().cast(),
                    &mut bytes,
                    0,
                    family.into(),
                    TCP_TABLE_OWNER_PID_LISTENER,
                    0,
                )
            };
            if status == ERROR_INSUFFICIENT_BUFFER && bytes <= 16 * 1024 * 1024 {
                buffer.resize((bytes as usize).div_ceil(4), 0);
                continue;
            }
            if status != 0 || bytes < 4 {
                break;
            }
            let size = if family == AF_INET {
                size_of::<MIB_TCPROW_OWNER_PID>()
            } else {
                size_of::<MIB_TCP6ROW_OWNER_PID>()
            };
            let n = buffer[0] as usize;
            if n > (buffer.len() - 1) * 4 / size || n > (bytes as usize - 4) / size {
                break;
            }
            for i in 0..n {
                let ptr = buffer[1 + i * size / 4..].as_ptr();
                // The count and total size above bound each read. These ABI structs
                // consist solely of integers with no invalid bit patterns.
                let (ip, port) = if family == AF_INET {
                    let row = unsafe { ptr.cast::<MIB_TCPROW_OWNER_PID>().read_unaligned() };
                    (
                        IpAddr::V4(row.dwLocalAddr.to_ne_bytes().into()),
                        row.dwLocalPort,
                    )
                } else {
                    let row = unsafe { ptr.cast::<MIB_TCP6ROW_OWNER_PID>().read_unaligned() };
                    (IpAddr::V6(row.ucLocalAddr.into()), row.dwLocalPort)
                };
                endpoints.extend(local_listener(ip, port));
            }
            break;
        }
    }
    endpoints.sort_unstable_by_key(|a| (a.port(), a.ip()));
    endpoints.dedup();
    endpoints
}
