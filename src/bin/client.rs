use std::io::{self, BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PAGE: &str = include_str!("dashboard.html");

struct Sample {
    seq: u64,
    from: String,
    at: Instant,
    text: String,
}

type Latest = Arc<Mutex<Option<Sample>>>;

fn main() {
    let mut args = std::env::args().skip(1);
    let udp_addr = args.next().unwrap_or_else(|| "127.0.0.1:9000".to_string());
    let web_addr = args.next().unwrap_or_else(|| "127.0.0.1:8080".to_string());

    let socket = UdpSocket::bind(&udp_addr).expect("Failed to bind client socket");
    let listener = TcpListener::bind(&web_addr).expect("Failed to bind web server");
    println!("Listening for stats on {udp_addr}");
    println!("Dashboard at http://{web_addr}");

    let latest: Latest = Arc::default();
    let received = Arc::clone(&latest);
    std::thread::spawn(move || receive(socket, received));

    for stream in listener.incoming().flatten() {
        let latest = Arc::clone(&latest);
        // One thread per connection, so an idle browser connection cannot block the others.
        std::thread::spawn(move || {
            if let Err(e) = serve(stream, &latest) {
                eprintln!("Web request failed: {e}");
            }
        });
    }
}

fn receive(socket: UdpSocket, latest: Latest) {
    let mut buf = [0u8; 1024];
    let mut seq = 0;
    loop {
        match socket.recv_from(&mut buf) {
            Ok((len, from)) => {
                seq += 1;
                *latest.lock().unwrap() = Some(Sample {
                    seq,
                    from: from.to_string(),
                    at: Instant::now(),
                    text: String::from_utf8_lossy(&buf[..len]).into_owned(),
                });
            }
            Err(e) => eprintln!("Failed to receive stats: {e}"),
        }
    }
}

fn serve(mut stream: TcpStream, latest: &Latest) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut reader = BufReader::new(&stream);
    let mut request = String::new();
    reader.read_line(&mut request)?;
    // Drain the headers; closing with unread input can reset the connection.
    let mut header = String::new();
    while reader.read_line(&mut header)? > 2 {
        header.clear();
    }

    let response = respond(&request, latest.lock().unwrap().as_ref());
    stream.write_all(response.as_bytes())
}

fn respond(request: &str, sample: Option<&Sample>) -> String {
    let (status, headers, body) = match request.split_whitespace().nth(1) {
        Some("/") => ("200 OK", "Content-Type: text/html; charset=utf-8\r\n".into(), PAGE),
        Some("/stats") => match sample {
            Some(s) => (
                "200 OK",
                format!(
                    "Content-Type: text/plain; charset=utf-8\r\nX-Seq: {}\r\nX-From: {}\r\nX-Age-Ms: {}\r\n",
                    s.seq,
                    s.from,
                    s.at.elapsed().as_millis()
                ),
                s.text.as_str(),
            ),
            None => ("204 No Content", String::new(), ""),
        },
        _ => ("404 Not Found", String::new(), ""),
    };
    format!(
        "HTTP/1.1 {status}\r\n{headers}Content-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes() {
        let sample = Sample {
            seq: 1,
            from: "127.0.0.1:1".into(),
            at: Instant::now(),
            text: "CPU Usage: 1.00%".into(),
        };
        assert!(respond("GET / HTTP/1.1", None).contains("<!doctype html>"));
        assert!(respond("GET /stats HTTP/1.1", None).starts_with("HTTP/1.1 204"));
        assert!(respond("GET /stats HTTP/1.1", Some(&sample)).ends_with("CPU Usage: 1.00%"));
        assert!(respond("", None).starts_with("HTTP/1.1 404"));
    }
}
