//! Who listens on the daemon's loopback TCP port (SEC-19, SEC-26).

use std::io;

/// Result of looking up the LISTEN socket on `127.0.0.1:<port>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ownership {
    Mine,
    Other,
    Absent,
}

const LISTEN: &str = "0A";
const LOOPBACK: &str = "0100007F";

/// Pure parse of `/proc/net/tcp` text: LISTEN on `127.0.0.1:<port>` only.
pub fn owner(proc_net_tcp: &str, port: u16, uid: u32) -> Ownership {
    let want = format!("{LOOPBACK}:{port:04X}");
    let mut found_other = false;
    for line in proc_net_tcp.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 8 {
            continue;
        }
        if !cols[1].eq_ignore_ascii_case(&want) || !cols[3].eq_ignore_ascii_case(LISTEN) {
            continue;
        }
        let Ok(line_uid) = cols[7].parse::<u32>() else {
            continue;
        };
        if line_uid == uid {
            return Ownership::Mine;
        }
        found_other = true;
    }
    if found_other {
        Ownership::Other
    } else {
        Ownership::Absent
    }
}

/// Reads `/proc/net/tcp` and the effective uid from `/proc/self`.
pub fn check(port: u16) -> io::Result<Ownership> {
    let text = std::fs::read_to_string("/proc/net/tcp")?;
    let uid = effective_uid()?;
    Ok(owner(&text, port, uid))
}

fn effective_uid() -> io::Result<u32> {
    let status = std::fs::read_to_string("/proc/self/status")?;
    for line in status.lines() {
        let Some(rest) = line.strip_prefix("Uid:") else {
            continue;
        };
        let mut nums = rest.split_whitespace();
        let _real = nums.next();
        let euid = nums
            .next()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing effective uid"))?;
        return euid
            .parse()
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e));
    }
    Err(io::Error::new(
        io::ErrorKind::InvalidData,
        "Uid: line missing",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &str =
        "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode";

    fn line(local: &str, st: &str, uid: u32) -> String {
        format!(
            "   0: {local} 00000000:0000 {st} 00000000:00000000 00:00000000 00000000 {uid:>5}        0 12345 1 0000000000000000 100 0 0 10 0"
        )
    }

    fn table(lines: &[String]) -> String {
        std::iter::once(HEADER.to_string())
            .chain(lines.iter().cloned())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn listener_matches_loopback_port_listen_and_uid() {
        let port = 7777u16;
        let local = format!("0100007F:{port:04X}");
        let mine = table(&[line(&local, "0A", 1000)]);
        assert_eq!(owner(&mine, port, 1000), Ownership::Mine);
        assert_eq!(owner(&mine, port, 1001), Ownership::Other);

        let other_port = table(&[line("0100007F:1F90", "0A", 1000)]);
        assert_eq!(owner(&other_port, port, 1000), Ownership::Absent);

        let any = table(&[line(&format!("00000000:{port:04X}"), "0A", 1000)]);
        assert_eq!(owner(&any, port, 1000), Ownership::Absent);

        assert_eq!(owner(HEADER, port, 1000), Ownership::Absent);
        assert_eq!(owner("", port, 1000), Ownership::Absent);
    }

    #[test]
    fn only_listen_line_decides() {
        let port = 7777u16;
        let local = format!("0100007F:{port:04X}");
        let text = table(&[line(&local, "06", 1001), line(&local, "0A", 1000)]);
        assert_eq!(owner(&text, port, 1000), Ownership::Mine);
        assert_eq!(
            owner(&table(&[line(&local, "06", 1001)]), port, 1000),
            Ownership::Absent
        );
    }
}
