pub mod join;
pub mod packet;
pub mod queue;
pub mod rate;
pub mod split;

use anyhow::Result;
use socket2::{Domain, Protocol, SockAddr, Socket, Type};
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::time::Duration;

const BUFFER: usize = 4 * 1024 * 1024;

pub fn socket(own: IpAddr) -> Result<UdpSocket> {
    let address = SocketAddr::new(own, 0);
    let socket = Socket::new(Domain::for_address(address), Type::DGRAM, Some(Protocol::UDP))?;
    socket.set_recv_buffer_size(BUFFER)?;
    socket.set_send_buffer_size(BUFFER)?;
    socket.bind(&SockAddr::from(address))?;
    socket.set_read_timeout(Some(Duration::from_millis(3)))?;
    Ok(socket.into())
}
