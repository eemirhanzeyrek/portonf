use std::collections::HashMap;
use std::process::Command;

use crate::model::Protocol;

/// Metadata for a running Docker container publishing a host port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockerContainer {
    pub name: String,
    pub image: String,
}

impl DockerContainer {
    /// Compact label for the TUI framework column, e.g. `Docker · postgres:16`.
    pub fn framework_label(&self) -> String {
        let short_image = self.image.rsplit('/').next().unwrap_or(&self.image);
        format!("Docker · {short_image}")
    }
}

/// Query running Docker containers and build a `(host_port, Protocol) -> DockerContainer` map.
/// Silently returns an empty map if `docker` is not installed or the daemon is not running.
pub fn discover_container_ports() -> HashMap<(u16, Protocol), DockerContainer> {
    let Ok(output) = Command::new("docker")
        .args(["ps", "--format", "{{.Names}}\t{{.Image}}\t{{.Ports}}"])
        .output()
    else {
        return HashMap::new();
    };

    if !output.status.success() {
        return HashMap::new();
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_docker_ps_output(&stdout)
}

/// Parse tab-separated `docker ps --format "{{.Names}}\t{{.Image}}\t{{.Ports}}"` output.
pub fn parse_docker_ps_output(stdout: &str) -> HashMap<(u16, Protocol), DockerContainer> {
    let mut map = HashMap::new();

    for line in stdout.lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() < 3 {
            continue;
        }
        let name = parts[0].trim();
        let image = parts[1].trim();
        let ports_str = parts[2].trim();
        if name.is_empty() || ports_str.is_empty() {
            continue;
        }

        let container = DockerContainer {
            name: name.to_string(),
            image: image.to_string(),
        };

        for mapping in ports_str.split(',') {
            if let Some((port, proto)) = parse_port_mapping(mapping.trim()) {
                map.entry((port, proto))
                    .or_insert_with(|| container.clone());
            }
        }
    }

    map
}

/// Parse a single Docker port mapping entry like:
/// - `0.0.0.0:5432->5432/tcp`
/// - `[::]:5432->5432/tcp`
/// - `127.0.0.1:6379->6379/tcp`
/// - `0.0.0.0:5353->5353/udp`
/// - `8080/tcp` (not published to host -> returns None)
fn parse_port_mapping(mapping: &str) -> Option<(u16, Protocol)> {
    let (host_side, container_side) = mapping.split_once("->")?;
    let proto = if container_side.to_lowercase().contains("/udp") {
        Protocol::Udp
    } else {
        Protocol::Tcp
    };

    let (_, port_part) = host_side.rsplit_once(':')?;
    // Handle single port (`5432`) or first port of a range (`8000-8010`)
    let port_str = port_part.split('-').next()?.trim();
    let port = port_str.parse::<u16>().ok()?;
    if port == 0 {
        return None;
    }

    Some((port, proto))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_docker_ps_port_mappings() {
        let sample = "\
my-postgres-1\tpostgres:16-alpine\t0.0.0.0:5432->5432/tcp, [::]:5432->5432/tcp
local-redis\tredis:7\t127.0.0.1:6379->6379/tcp
internal-worker\tghcr.io/org/worker:latest\t8080/tcp
dns-helper\tcoredns/coredns:latest\t0.0.0.0:5353->5353/udp
";
        let map = parse_docker_ps_output(sample);
        assert_eq!(map.len(), 3);

        let pg = map.get(&(5432, Protocol::Tcp)).unwrap();
        assert_eq!(pg.name, "my-postgres-1");
        assert_eq!(pg.framework_label(), "Docker · postgres:16-alpine");

        let redis = map.get(&(6379, Protocol::Tcp)).unwrap();
        assert_eq!(redis.name, "local-redis");

        let dns = map.get(&(5353, Protocol::Udp)).unwrap();
        assert_eq!(dns.name, "dns-helper");
        assert_eq!(dns.framework_label(), "Docker · coredns:latest");

        assert!(!map.contains_key(&(8080, Protocol::Tcp)));
    }
}
