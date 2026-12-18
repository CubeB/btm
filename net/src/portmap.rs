//! Asking the host's own router to forward its port (docs/multiplayer-implementation.md, section 5.9): the messages of NAT-PMP (RFC 6886) and of
//! UPnP's Internet Gateway Device (SSDP discovery, the device description, the SOAP actions of WANIPConnection). Nothing here opens a
//! socket; `btm-netplay` talks only to the machine's default gateway (NAT-PMP) or to the device on the local network that answered its
//! SSDP search (UPnP). Every reply is read with its bounds checked: it comes from the local network.
use std::net::Ipv4Addr;

// ---- NAT-PMP (RFC 6886) ------------------------------------------------------------------------------------------------------------

/// The port a NAT-PMP gateway listens on.
pub const NATPMP_PORT: u16 = 5351;
const NATPMP_VERSION: u8 = 0;
const OP_ADDRESS: u8 = 0;
const OP_MAP_UDP: u8 = 1;

/// Why a NAT-PMP reply is not the answer asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PmpError {
    /// not a reply of this version and opcode, or of the wrong size
    Malformed,
    /// the gateway refused, with this result code (RFC 6886 section 3.5: 1 unsupported version, 2 refused, 3 network failure,
    /// 4 out of resources, 5 unsupported opcode)
    Refused(u16),
    /// a reply about another internal port than the one asked about
    OtherPort,
}

/// The request of the gateway's external address (2 bytes).
pub fn pmp_address_request() -> [u8; 2] {
    [NATPMP_VERSION, OP_ADDRESS]
}

/// The external address in a reply to `pmp_address_request`.
pub fn pmp_address_reply(d: &[u8]) -> Result<Ipv4Addr, PmpError> {
    if d.len() != 12 || d[0] != NATPMP_VERSION || d[1] != 128 + OP_ADDRESS {
        return Err(PmpError::Malformed);
    }
    let code = u16::from_be_bytes([d[2], d[3]]);
    if code != 0 {
        return Err(PmpError::Refused(code));
    }
    Ok(Ipv4Addr::new(d[8], d[9], d[10], d[11]))
}

/// The request to map UDP port `internal` (12 bytes): `external` is the port asked for outside (0: any), `lifetime` in seconds (0 with
/// `external` 0 deletes the mapping).
pub fn pmp_map_request(internal: u16, external: u16, lifetime: u32) -> [u8; 12] {
    let mut r = [0u8; 12];
    r[0] = NATPMP_VERSION;
    r[1] = OP_MAP_UDP;
    r[4..6].copy_from_slice(&internal.to_be_bytes());
    r[6..8].copy_from_slice(&external.to_be_bytes());
    r[8..12].copy_from_slice(&lifetime.to_be_bytes());
    r
}

/// The external port and the lifetime the gateway gave in a reply to `pmp_map_request` for `internal`.
pub fn pmp_map_reply(d: &[u8], internal: u16) -> Result<(u16, u32), PmpError> {
    if d.len() != 16 || d[0] != NATPMP_VERSION || d[1] != 128 + OP_MAP_UDP {
        return Err(PmpError::Malformed);
    }
    let code = u16::from_be_bytes([d[2], d[3]]);
    if code != 0 {
        return Err(PmpError::Refused(code));
    }
    if u16::from_be_bytes([d[8], d[9]]) != internal {
        return Err(PmpError::OtherPort);
    }
    Ok((u16::from_be_bytes([d[10], d[11]]), u32::from_be_bytes([d[12], d[13], d[14], d[15]])))
}

// ---- UPnP IGD --------------------------------------------------------------------------------------------------------------------

/// Where an SSDP search goes.
pub const SSDP_ADDR: (Ipv4Addr, u16) = (Ipv4Addr::new(239, 255, 255, 250), 1900);
/// The device searched for.
pub const IGD: &str = "urn:schemas-upnp-org:device:InternetGatewayDevice:1";
/// The services that can map a port, in the order they are taken.
pub const SERVICES: [&str; 3] = ["urn:schemas-upnp-org:service:WANIPConnection:2", "urn:schemas-upnp-org:service:WANIPConnection:1", "urn:schemas-upnp-org:service:WANPPPConnection:1"];
/// The most bytes of an HTTP reply read.
pub const MAX_HTTP: usize = 64 * 1024;

/// An SSDP M-SEARCH for an Internet Gateway Device.
pub fn ssdp_search() -> String {
    format!("M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 1\r\nST: {IGD}\r\n\r\n")
}

/// The `LOCATION` of an SSDP reply (an HTTP 200 whose `ST` is the device searched for, or a service of one).
pub fn ssdp_location(d: &[u8]) -> Option<String> {
    let t = std::str::from_utf8(d).ok()?;
    let mut lines = t.split("\r\n");
    let first = lines.next()?;
    if !first.starts_with("HTTP/1.1 200") && !first.starts_with("HTTP/1.0 200") {
        return None;
    }
    let mut loc = None;
    let mut st_ok = false;
    for l in lines {
        let Some((k, v)) = l.split_once(':') else { continue };
        let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
        if k == "location" && v.len() < 512 {
            loc = Some(v.to_string());
        }
        if k == "st" && (v == IGD || v.contains("InternetGatewayDevice") || SERVICES.contains(&v)) {
            st_ok = true;
        }
    }
    if st_ok {
        loc
    } else {
        None
    }
}

/// An `http://` URL: its host (an IPv4 address: a name is not looked up), its port and its path.
pub fn parse_url(url: &str) -> Option<(Ipv4Addr, u16, String)> {
    let rest = url.strip_prefix("http://").or_else(|| url.strip_prefix("HTTP://"))?;
    let (hostport, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let (host, port) = match hostport.rsplit_once(':') {
        Some((h, p)) => (h, p.parse::<u16>().ok()?),
        None => (hostport, 80),
    };
    if port == 0 || path.chars().any(|c| c.is_control() || c == ' ') {
        return None;
    }
    Some((host.parse().ok()?, port, path.to_string()))
}

/// The text of the first element `<tag>` (without regard to a namespace prefix) in `xml` from `from` on: (its text, where it ends).
fn element(xml: &str, tag: &str, from: usize) -> Option<(String, usize)> {
    let mut i = from;
    while let Some(o) = xml.get(i..)?.find('<') {
        let start = i + o + 1;
        let end_name = start + xml.get(start..)?.find(|c: char| c == '>' || c == ' ' || c == '/')?;
        let name = &xml[start..end_name];
        let local = name.rsplit(':').next().unwrap_or(name);
        if local.eq_ignore_ascii_case(tag) {
            let open_end = start + xml.get(start..)?.find('>')?;
            if xml[..open_end].ends_with('/') {
                return Some((String::new(), open_end + 1));
            }
            let body = open_end + 1;
            let close = body + xml.get(body..)?.find("</")?;
            return Some((xml[body..close].trim().to_string(), close));
        }
        i = end_name;
    }
    None
}

/// The control URL of the first service of the description `xml` that can map a port, and the service's type. A relative URL is
/// left as it is (the caller joins it to the description's address).
pub fn control_url(xml: &str) -> Option<(String, String)> {
    for want in SERVICES {
        let mut i = 0;
        while let Some((ty, after)) = element(xml, "serviceType", i) {
            if ty == want {
                let (url, _) = element(xml, "controlURL", after)?;
                if url.is_empty() || url.len() > 512 {
                    return None;
                }
                return Some((url, ty));
            }
            i = after;
        }
    }
    None
}

/// Escapes text for XML.
fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The body of a SOAP action `action` of `service` with the arguments given.
pub fn soap_body(service: &str, action: &str, args: &[(&str, String)]) -> String {
    let mut a = String::new();
    for (k, v) in args {
        a.push_str(&format!("<{k}>{}</{k}>", esc(v)));
    }
    format!("<?xml version=\"1.0\"?>\r\n<s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body><u:{action} xmlns:u=\"{service}\">{a}</u:{action}></s:Body></s:Envelope>\r\n")
}

/// The arguments of `AddPortMapping` for UDP port `port` of `client` (the same port outside), with a lease of `lease` seconds.
pub fn add_mapping_args(port: u16, client: Ipv4Addr, lease: u32) -> Vec<(&'static str, String)> {
    vec![
        ("NewRemoteHost", String::new()),
        ("NewExternalPort", port.to_string()),
        ("NewProtocol", "UDP".to_string()),
        ("NewInternalPort", port.to_string()),
        ("NewInternalClient", client.to_string()),
        ("NewEnabled", "1".to_string()),
        ("NewPortMappingDescription", "btm-playtest".to_string()),
        ("NewLeaseDuration", lease.to_string()),
    ]
}

/// The arguments of `DeletePortMapping` for UDP port `port`.
pub fn delete_mapping_args(port: u16) -> Vec<(&'static str, String)> {
    vec![("NewRemoteHost", String::new()), ("NewExternalPort", port.to_string()), ("NewProtocol", "UDP".to_string())]
}

/// An HTTP reply split: its status code and its body.
pub fn http_reply(d: &[u8]) -> Option<(u16, String)> {
    let t = String::from_utf8_lossy(d);
    let (head, body) = t.split_once("\r\n\r\n")?;
    let first = head.lines().next()?;
    let mut w = first.split_whitespace();
    if !w.next()?.starts_with("HTTP/1.") {
        return None;
    }
    let code = w.next()?.parse().ok()?;
    Some((code, body.to_string()))
}

/// The value of element `tag` in a SOAP reply (for example `NewExternalIPAddress`).
pub fn soap_value(xml: &str, tag: &str) -> Option<String> {
    element(xml, tag, 0).map(|(v, _)| v)
}

/// The UPnP error code of a SOAP fault (for example 725, only permanent leases).
pub fn soap_error(xml: &str) -> Option<u32> {
    soap_value(xml, "errorCode")?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natpmp_messages() {
        assert_eq!(pmp_address_request(), [0, 0]);
        let r = pmp_map_request(50123, 50123, 7200);
        assert_eq!(r, [0, 1, 0, 0, 0xc3, 0xcb, 0xc3, 0xcb, 0, 0, 0x1c, 0x20]);
        let ok = [0, 128, 0, 0, 0, 0, 0, 5, 203, 0, 113, 7];
        assert_eq!(pmp_address_reply(&ok), Ok(Ipv4Addr::new(203, 0, 113, 7)));
        let mut refused = ok;
        refused[3] = 2;
        assert_eq!(pmp_address_reply(&refused), Err(PmpError::Refused(2)));
        assert_eq!(pmp_address_reply(&ok[..11]), Err(PmpError::Malformed));
        let mut v = ok;
        v[0] = 2; // a PCP server answers a NAT-PMP request with its own version
        assert_eq!(pmp_address_reply(&v), Err(PmpError::Malformed));
        let map = [0, 129, 0, 0, 0, 0, 0, 5, 0xc3, 0xcb, 0xc3, 0xcc, 0, 0, 0x1c, 0x20];
        assert_eq!(pmp_map_reply(&map, 50123), Ok((50124, 7200)));
        assert_eq!(pmp_map_reply(&map, 50000), Err(PmpError::OtherPort));
        assert_eq!(pmp_map_reply(&map[..15], 50123), Err(PmpError::Malformed));
        let mut m = map;
        m[1] = 130;
        assert_eq!(pmp_map_reply(&m, 50123), Err(PmpError::Malformed));
        let mut m = map;
        m[3] = 4;
        assert_eq!(pmp_map_reply(&m, 50123), Err(PmpError::Refused(4)));
        assert_eq!(pmp_map_reply(&[], 1), Err(PmpError::Malformed));
    }

    #[test]
    fn ssdp_and_urls() {
        let s = ssdp_search();
        assert!(s.starts_with("M-SEARCH * HTTP/1.1\r\n") && s.ends_with("\r\n\r\n") && s.contains(IGD));
        let reply = format!("HTTP/1.1 200 OK\r\nCACHE-CONTROL: max-age=120\r\nST: {IGD}\r\nLocation: http://192.168.1.1:5000/rootDesc.xml\r\n\r\n");
        assert_eq!(ssdp_location(reply.as_bytes()).as_deref(), Some("http://192.168.1.1:5000/rootDesc.xml"));
        // another device, a notice, junk
        assert_eq!(ssdp_location(b"HTTP/1.1 200 OK\r\nST: urn:other\r\nLOCATION: http://1.2.3.4/\r\n\r\n"), None);
        assert_eq!(ssdp_location(b"NOTIFY * HTTP/1.1\r\n\r\n"), None);
        assert_eq!(ssdp_location(&[0xff, 0xfe, 0]), None);
        assert_eq!(parse_url("http://192.168.1.1:5000/rootDesc.xml"), Some((Ipv4Addr::new(192, 168, 1, 1), 5000, "/rootDesc.xml".to_string())));
        assert_eq!(parse_url("http://10.0.0.1/x"), Some((Ipv4Addr::new(10, 0, 0, 1), 80, "/x".to_string())));
        assert_eq!(parse_url("https://10.0.0.1/x"), None);
        assert_eq!(parse_url("http://router.lan/x"), None);
        assert_eq!(parse_url("http://10.0.0.1:0/x"), None);
        assert_eq!(parse_url("http://10.0.0.1:99999/x"), None);
        assert_eq!(parse_url("http://10.0.0.1/a b"), None);
    }

    #[test]
    fn description_and_soap() {
        let desc = r#"<?xml version="1.0"?><root><device><serviceList>
            <service><serviceType>urn:schemas-upnp-org:service:Layer3Forwarding:1</serviceType><controlURL>/l3f</controlURL></service>
            </serviceList><deviceList><device><deviceList><device><serviceList>
            <service><serviceType>urn:schemas-upnp-org:service:WANIPConnection:1</serviceType><serviceId>x</serviceId>
            <controlURL>/ctl/IPConn</controlURL><eventSubURL>/evt</eventSubURL></service></serviceList></device></deviceList></device></deviceList></device></root>"#;
        assert_eq!(control_url(desc), Some(("/ctl/IPConn".to_string(), SERVICES[1].to_string())));
        assert_eq!(control_url("<root><serviceType>urn:other</serviceType></root>"), None);
        assert_eq!(control_url("<serviceType>urn:schemas-upnp-org:service:WANIPConnection:1</serviceType>"), None);
        assert_eq!(control_url("<<<>>>"), None);
        assert_eq!(control_url(""), None);
        let b = soap_body(SERVICES[1], "AddPortMapping", &add_mapping_args(50123, Ipv4Addr::new(192, 168, 1, 20), 3600));
        assert!(b.contains("<u:AddPortMapping xmlns:u=\"urn:schemas-upnp-org:service:WANIPConnection:1\">"));
        assert!(b.contains("<NewExternalPort>50123</NewExternalPort>") && b.contains("<NewInternalClient>192.168.1.20</NewInternalClient>"));
        assert!(b.contains("<NewProtocol>UDP</NewProtocol>") && b.contains("<NewLeaseDuration>3600</NewLeaseDuration>"));
        let r = "HTTP/1.1 200 OK\r\nContent-Type: text/xml\r\n\r\n<s:Envelope><s:Body><u:GetExternalIPAddressResponse><NewExternalIPAddress>203.0.113.7</NewExternalIPAddress></u:GetExternalIPAddressResponse></s:Body></s:Envelope>";
        let (code, body) = http_reply(r.as_bytes()).unwrap();
        assert_eq!(code, 200);
        assert_eq!(soap_value(&body, "NewExternalIPAddress").as_deref(), Some("203.0.113.7"));
        let f = "HTTP/1.1 500 Internal Server Error\r\n\r\n<s:Envelope><s:Body><s:Fault><detail><UPnPError><errorCode>725</errorCode></UPnPError></detail></s:Fault></s:Body></s:Envelope>";
        let (code, body) = http_reply(f.as_bytes()).unwrap();
        assert_eq!((code, soap_error(&body)), (500, Some(725)));
        assert_eq!(http_reply(b"garbage"), None);
        assert_eq!(http_reply(b"HTTP/1.1 abc\r\n\r\n"), None);
        assert_eq!(soap_error("<errorCode>x</errorCode>"), None);
    }

    #[test]
    fn readers_never_panic_on_bytes() {
        let mut s = 0x2545_f491_4f6c_dd1du64;
        let mut next = || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            s
        };
        let alphabet = b"<>/: \r\nabcHTTP200serviceTypecontrolURLerrorCode1.-";
        for _ in 0..20000 {
            let n = (next() % 120) as usize;
            let d: Vec<u8> = (0..n).map(|_| if next() % 3 == 0 { next() as u8 } else { alphabet[(next() % alphabet.len() as u64) as usize] }).collect();
            let _ = pmp_address_reply(&d);
            let _ = pmp_map_reply(&d, 1);
            let _ = ssdp_location(&d);
            let _ = http_reply(&d);
            let t = String::from_utf8_lossy(&d);
            let _ = control_url(&t);
            let _ = soap_value(&t, "controlURL");
            let _ = parse_url(&t);
        }
    }
}
