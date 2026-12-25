use std::net::UdpSocket;

fn main() {
    let addr = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "127.0.0.1:9000".to_string());
    let socket = UdpSocket::bind(&addr).expect("Failed to bind client socket");
    println!("Listening on {addr}");

    let mut buf = [0u8; 1024];
    loop {
        let (len, from) = socket.recv_from(&mut buf).expect("Failed to receive stats");
        println!("--- {from} ---");
        println!("{}", String::from_utf8_lossy(&buf[..len]));
    }
}
