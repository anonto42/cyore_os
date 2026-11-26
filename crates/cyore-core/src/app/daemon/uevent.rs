//! Netlink kobject uevent socket listener (docs/plans/52 Part 2 A, hotplug-drivers).
use rustix::fd::OwnedFd;
use rustix::net::netlink::SocketAddrNetlink;
use rustix::net::{
    bind, recv, socket_with, AddressFamily, Protocol, RecvFlags, SocketFlags, SocketType,
};
use std::io;
use std::num::NonZeroU32;

const NETLINK_KOBJECT_UEVENT: NonZeroU32 = match NonZeroU32::new(15) {
    Some(n) => n,
    None => unreachable!(),
};

pub struct UeventSocket {
    fd: OwnedFd,
}

impl UeventSocket {
    /// Open and bind a non-blocking NETLINK_KOBJECT_UEVENT socket.
    pub fn open() -> io::Result<Self> {
        let proto = Protocol::from_raw(NETLINK_KOBJECT_UEVENT);
        let fd = socket_with(
            AddressFamily::NETLINK,
            SocketType::RAW,
            SocketFlags::NONBLOCK | SocketFlags::CLOEXEC,
            Some(proto),
        )?;
        // Multicast group 1 receives kernel kobject uevents
        let addr = SocketAddrNetlink::new(0, 1);
        bind(&fd, &addr)?;
        Ok(Self { fd })
    }

    pub fn fd(&self) -> &OwnedFd {
        &self.fd
    }

    /// Read pending uevent packet into buffer, if any.
    pub fn read_packet(&self, buf: &mut [u8]) -> io::Result<usize> {
        recv(&self.fd, buf, RecvFlags::empty())
            .map(|(n, _)| n)
            .map_err(io::Error::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_uevent_socket_succeeds_or_returns_permission_denied() {
        match UeventSocket::open() {
            Ok(sock) => {
                let mut buf = [0u8; 1024];
                let res = sock.read_packet(&mut buf);
                assert!(res.is_err());
            }
            Err(e) => {
                assert!(
                    e.kind() == io::ErrorKind::PermissionDenied
                        || e.raw_os_error() == Some(1)
                        || e.raw_os_error() == Some(13)
                );
            }
        }
    }
}
