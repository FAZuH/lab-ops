use std::net::IpAddr;

use bollard::Docker;
use color_eyre::Result;
use color_eyre::eyre::eyre;

use crate::models::DockerPortMap;
use crate::models::DockerPortMapRequest;

pub fn connect() -> Result<Docker> {
    lab_ops_lab_lib::docker::connect()
}

pub async fn get_container_ip(docker: &Docker, c_id: &str) -> Result<IpAddr> {
    let inspect = docker.inspect_container(c_id, None).await?;
    lab_ops_lab_lib::docker::parse_container_inspect(&inspect)
        .ip
        .ok_or_else(|| eyre!("container {c_id} has no IP address"))
}

pub async fn get_port_mappings(docker: &Docker, c_id: &str) -> Result<Vec<DockerPortMap>> {
    let inspect = docker.inspect_container(c_id, None).await?;
    let name = lab_ops_lab_lib::docker::parse_container_inspect(&inspect).name;

    Ok(lab_ops_lab_lib::docker::parse_port_mappings(&inspect)
        .into_iter()
        .map(|mapping| mapping_from_port_mapping(mapping, c_id, &name))
        .collect())
}

/// The rule comment format (`natmap:<container_id>:<host_port>`) depends on `c_id`.
fn mapping_from_port_mapping(
    mapping: lab_ops_lab_lib::docker::PortMapping,
    c_id: &str,
    name: &str,
) -> DockerPortMap {
    let container_name = if name.is_empty() {
        "unknown".to_string()
    } else {
        name.to_string()
    };
    DockerPortMap::new(
        0,
        DockerPortMapRequest {
            host_addr: mapping.host_addr,
            container_addr: mapping.container_addr,
            proto: mapping.proto,
        },
        c_id.to_string(),
        container_name,
    )
}

#[cfg(test)]
mod tests {
    use std::net::IpAddr;
    use std::net::SocketAddr;
    use std::str::FromStr;

    use lab_ops_lab_lib::docker::PortMapping;

    use super::*;
    use crate::models::TransportProtocol;

    fn make_mapping() -> PortMapping {
        PortMapping {
            host_addr: SocketAddr::new(IpAddr::from_str("0.0.0.0").unwrap(), 8080),
            container_addr: SocketAddr::new(IpAddr::from_str("172.17.0.2").unwrap(), 80),
            proto: TransportProtocol::Tcp,
        }
    }

    #[test]
    fn mapping_carries_fields_and_comment_uses_c_id() {
        let m = mapping_from_port_mapping(make_mapping(), "abc123", "my-nginx");

        assert_eq!(m.id, 0);
        assert_eq!(m.container_id, "abc123");
        assert_eq!(m.container_name, "my-nginx");
        assert_eq!(m.rule_comment, "natmap:abc123:8080");
        assert_eq!(
            m.request.host_addr,
            SocketAddr::new(IpAddr::from_str("0.0.0.0").unwrap(), 8080)
        );
        assert_eq!(
            m.request.container_addr,
            SocketAddr::new(IpAddr::from_str("172.17.0.2").unwrap(), 80)
        );
        assert_eq!(m.request.proto, TransportProtocol::Tcp);
    }

    #[test]
    fn mapping_empty_name_falls_back_to_unknown() {
        let m = mapping_from_port_mapping(make_mapping(), "c-id", "");

        assert_eq!(m.container_name, "unknown");
        assert_eq!(m.rule_comment, "natmap:c-id:8080");
    }

    #[test]
    fn mapping_ipv6_udp_preserved() {
        let m = mapping_from_port_mapping(
            PortMapping {
                host_addr: SocketAddr::new(IpAddr::from_str("::").unwrap(), 8443),
                container_addr: SocketAddr::new(IpAddr::from_str("::1").unwrap(), 443),
                proto: TransportProtocol::Udp,
            },
            "v6-id",
            "v6-svc",
        );

        assert!(m.request.is_ipv6());
        assert_eq!(m.request.proto, TransportProtocol::Udp);
        assert_eq!(m.rule_comment, "natmap:v6-id:8443");
        assert_eq!(m.container_name, "v6-svc");
    }
}
