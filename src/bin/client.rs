use spytheserver::Packet;
use std::collections::BTreeMap;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PAGE: &str = include_str!("dashboard.html");

/// A packet whose timestamp is further than this from our clock is rejected as a replay.
const MAX_SKEW_MS: u64 = 60_000;

struct Agent {
    id: String,
    secret: String,
    name: String,
}

struct Sample {
    time: u64,
    from: SocketAddr,
    at: Instant,
    text: String,
}

/// Last accepted sample per agent id.
type Hosts = Arc<Mutex<BTreeMap<String, Sample>>>;

// shortcut: the file is re-read for every packet and page poll so `add` needs no restart; cache it if hosts reach the hundreds.
fn agents() -> Vec<Agent> {
    let content = spytheserver::config_path("agents").and_then(std::fs::read_to_string);
    match content {
        Ok(content) => parse_agents(&content),
        Err(e) => {
            if e.kind() != io::ErrorKind::NotFound {
                eprintln!("Failed to read agents: {e}");
            }
            Vec::new()
        }
    }
}

fn parse_agents(content: &str) -> Vec<Agent> {
    content
        .lines()
        .filter_map(|line| {
            let mut parts = line.splitn(3, ' ');
            Some(Agent {
                id: parts.next()?.to_string(),
                secret: parts.next()?.to_string(),
                name: parts.next()?.to_string(),
            })
        })
        .collect()
}

fn add(name: &str, udp_port: &str) -> io::Result<()> {
    let invalid = |why| Err(io::Error::new(io::ErrorKind::InvalidInput, why));
    if name.trim().is_empty() || name.chars().any(char::is_control) {
        return invalid("the name must not be empty or contain control characters");
    }
    if agents().iter().any(|agent| agent.name == name) {
        return invalid("an agent with this name already exists");
    }
    let mut random = [0u8; 40];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut random)?;
    let (id, secret) = (spytheserver::hex(&random[..8]), spytheserver::hex(&random[8..]));
    spytheserver::write_private("agents", &format!("{id} {secret} {name}\n"), true)?;
    println!("Added {name}. Run this on that server:\n");
    println!("  agent register --url <this-machine>:{udp_port} --token {id}.{secret}");
    Ok(())
}

/// The agents file without `name`, or None if no agent has that name.
fn without(content: &str, name: &str) -> Option<String> {
    let kept: String = content
        .lines()
        .filter(|line| line.splitn(3, ' ').nth(2) != Some(name))
        .map(|line| format!("{line}\n"))
        .collect();
    (kept.lines().count() < content.lines().count()).then_some(kept)
}

fn remove(name: &str) -> io::Result<()> {
    let path = spytheserver::config_path("agents")?;
    let kept = without(&std::fs::read_to_string(&path)?, name)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no agent has this name"))?;
    // Write a copy and rename it, so a failed write cannot lose the other agents.
    spytheserver::write_private("agents.tmp", &kept, false)?;
    std::fs::rename(spytheserver::config_path("agents.tmp")?, path)?;
    println!("Removed {name}. Stop the agent on that server.");
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(command @ ("add" | "remove")) = args.first().map(String::as_str) {
        let result = match &args[1..] {
            [name] if command == "add" => add(name, "9000"),
            [name] => remove(name),
            _ => Err(io::Error::other(format!("usage: client {command} <name>"))),
        };
        if let Err(e) = result {
            eprintln!("Failed to {command} agent: {e}");
            std::process::exit(1);
        }
        return;
    }

    let mut args = args.into_iter();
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
    loop {
        match socket.recv_from(&mut buf) {
            Ok((len, from)) => {
                let text = String::from_utf8_lossy(&buf[..len]);
                let now = spytheserver::now_ms();
                store(&mut hosts.lock().unwrap(), &agents(), from, &text, now);
            }
            Err(e) => eprintln!("Failed to receive stats: {e}"),
        }
    }
}

/// Keeps the packet only if a registered agent signed it and it is newer than the last one.
fn store(
    hosts: &mut BTreeMap<String, Sample>,
    agents: &[Agent],
    from: SocketAddr,
    text: &str,
    now: u64,
) {
    let Some(packet) = Packet::parse(text) else {
        return;
    };
    let Some(agent) = agents.iter().find(|agent| agent.id == packet.id) else {
        return;
    };
    if !packet.signed_with(&agent.secret) {
        return;
    }
    if packet.time.abs_diff(now) > MAX_SKEW_MS {
        eprintln!("Rejected {}: check the clocks on both machines", agent.name);
        return;
    }
    if hosts.get(&agent.id).is_some_and(|last| packet.time <= last.time) {
        return;
    }
    // Blank lines separate hosts in /stats, so a packet must not contain any.
    let lines: Vec<&str> = packet.body.lines().filter(|line| !line.is_empty()).collect();
    let sample = Sample {
        time: packet.time,
        from,
        at: Instant::now(),
        text: lines.join("\n"),
    };
    hosts.insert(agent.id.clone(), sample);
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

    let response = respond(&request, &agents(), &hosts.lock().unwrap());
    stream.write_all(response.as_bytes())
}

fn respond(request: &str, agents: &[Agent], hosts: &BTreeMap<String, Sample>) -> String {
    let (status, content_type, body) = match request.split_whitespace().nth(1) {
        Some("/") => ("200 OK", "text/html", PAGE.to_string()),
        Some("/stats") => {
            let blocks: Vec<String> = agents
                .iter()
                .map(|agent| {
                    let head = format!("Id: {}\nName: {}", agent.id, agent.name);
                    match hosts.get(&agent.id) {
                        Some(s) => format!(
                            "{head}\nSeq: {}\nFrom: {}\nAge-Ms: {}\n{}",
                            s.time,
                            s.from,
                            s.at.elapsed().as_millis(),
                            s.text
                        ),
                        None => head,
                    }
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
    fn routes() {
        let hosts = BTreeMap::new();
        let agents = parse_agents("id1 s web one\nbroken\n");
        assert!(respond("GET / HTTP/1.1", &agents, &hosts).contains("<!doctype html>"));
        assert!(respond("GET /stats HTTP/1.1", &agents, &hosts).ends_with("Id: id1\nName: web one"));
        assert!(respond("", &agents, &hosts).starts_with("HTTP/1.1 404"));
    }

    #[test]
    fn removes_only_the_exact_name() {
        let file = "a s web\nb s web one\n";
        assert_eq!(without(file, "web").as_deref(), Some("b s web one\n"));
        assert_eq!(without(file, "we"), None);
    }

    #[test]
    fn accepts_only_fresh_signed_packets() {
        let from: SocketAddr = "127.0.0.1:1".parse().unwrap();
        let agents = parse_agents("id1 s web");
        let mut hosts = BTreeMap::new();
        let mut send = |id, secret, time, body| {
            let packet = spytheserver::sign(id, secret, time, body);
            store(&mut hosts, &agents, from, &packet, 100_000);
            hosts.get("id1").map(|s| s.text.clone())
        };

        assert_eq!(send("id2", "s", 100_000, "unknown id"), None);
        assert_eq!(send("id1", "x", 100_000, "wrong secret"), None);
        assert_eq!(send("id1", "s", 1, "too old"), None);
        assert_eq!(send("id1", "s", 100_000, "a\n\nb").as_deref(), Some("a\nb"));
        assert_eq!(send("id1", "s", 100_000, "replay").as_deref(), Some("a\nb"));
        assert_eq!(send("id1", "s", 100_001, "next").as_deref(), Some("next"));
    }
}
