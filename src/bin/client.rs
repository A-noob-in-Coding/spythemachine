use std::collections::BTreeMap;
use std::io::{self, BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PAGE: &str = include_str!("dashboard.html");

const MAX_HOSTS: usize = 64;

struct Sample {
    seq: u64,
    from: SocketAddr,
    at: Instant,
    text: String,
}

// shortcut: hosts are keyed by the self-reported name, so equal names merge; use the token once agents have one.
type Hosts = Arc<Mutex<BTreeMap<String, Sample>>>;

fn main() {
    let mut args = std::env::args().skip(1);
    let udp_addr = args.next().unwrap_or_else(|| "127.0.0.1:9000".to_string());
    let web_addr = args.next().unwrap_or_else(|| "127.0.0.1:8080".to_string());

    let socket = UdpSocket::bind(&udp_addr).expect("Failed to bind client socket");
    let listener = TcpListener::bind(&web_addr).expect("Failed to bind web server");
    println!("Listening for stats on {udp_addr}");
    println!("Dashboard at http://{web_addr}");

    let hosts: Hosts = Arc::default();
    let received = Arc::clone(&hosts);
    std::thread::spawn(move || receive(socket, received));

    for stream in listener.incoming().flatten() {
        let hosts = Arc::clone(&hosts);
        // One thread per connection, so an idle browser connection cannot block the others.
        std::thread::spawn(move || {
            if let Err(e) = serve(stream, &hosts) {
                eprintln!("Web request failed: {e}");
            }
        });
    }
}

fn receive(socket: UdpSocket, hosts: Hosts) {
    let mut buf = [0u8; 1024];
    let mut seq = 0;
    loop {
        match socket.recv_from(&mut buf) {
            Ok((len, from)) => {
                seq += 1;
                let text = String::from_utf8_lossy(&buf[..len]);
                store(&mut hosts.lock().unwrap(), seq, from, &text);
            }
            Err(e) => eprintln!("Failed to receive stats: {e}"),
        }
    }
}

fn store(hosts: &mut BTreeMap<String, Sample>, seq: u64, from: SocketAddr, text: &str) {
    let name: String = text
        .lines()
        .find_map(|line| line.strip_prefix("Host: "))
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control())
        .take(64)
        .collect();
    let name = if name.is_empty() {
        from.ip().to_string()
    } else {
        name
    };
    // Packets are unauthenticated, so cap how many hosts they can create.
    if hosts.len() >= MAX_HOSTS && !hosts.contains_key(&name) {
        return;
    }
    // Blank lines separate hosts in /stats, so a packet must not contain any.
    let lines: Vec<&str> = text.lines().filter(|line| !line.is_empty()).collect();
    let sample = Sample {
        seq,
        from,
        at: Instant::now(),
        text: lines.join("\n"),
    };
    hosts.insert(name, sample);
}

fn serve(mut stream: TcpStream, hosts: &Hosts) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut reader = BufReader::new(&stream);
    let mut request = String::new();
    reader.read_line(&mut request)?;
    // Drain the headers; closing with unread input can reset the connection.
    let mut header = String::new();
    while reader.read_line(&mut header)? > 2 {
        header.clear();
    }

    let response = respond(&request, &hosts.lock().unwrap());
    stream.write_all(response.as_bytes())
}

fn respond(request: &str, hosts: &BTreeMap<String, Sample>) -> String {
    let (status, content_type, body) = match request.split_whitespace().nth(1) {
        Some("/") => ("200 OK", "text/html", PAGE.to_string()),
        Some("/stats") => {
            let blocks: Vec<String> = hosts
                .iter()
                .map(|(name, s)| {
                    format!(
                        "Name: {name}\nSeq: {}\nFrom: {}\nAge-Ms: {}\n{}",
                        s.seq,
                        s.from,
                        s.at.elapsed().as_millis(),
                        s.text
                    )
                })
                .collect();
            ("200 OK", "text/plain", blocks.join("\n\n"))
        }
        _ => ("404 Not Found", "text/plain", String::new()),
    };
    format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_and_hosts() {
        let from: SocketAddr = "127.0.0.1:1".parse().unwrap();
        let mut hosts = BTreeMap::new();
        assert!(respond("GET / HTTP/1.1", &hosts).contains("<!doctype html>"));
        assert!(respond("GET /stats HTTP/1.1", &hosts).ends_with("\r\n\r\n"));
        assert!(respond("", &hosts).starts_with("HTTP/1.1 404"));

        store(&mut hosts, 1, from, "Host: a\n\nCPU Usage: 1.00%");
        store(&mut hosts, 2, from, "Host: b");
        store(&mut hosts, 3, from, "no name");
        assert_eq!(hosts.keys().collect::<Vec<_>>(), ["127.0.0.1", "a", "b"]);
        assert_eq!(hosts["a"].text, "Host: a\nCPU Usage: 1.00%");

        for i in 0..100 {
            store(&mut hosts, 4, from, &format!("Host: {i}"));
        }
        store(&mut hosts, 5, from, "Host: a");
        assert_eq!(hosts.len(), MAX_HOSTS);
        assert_eq!(hosts["a"].seq, 5);
    }
}
