use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// Whether `ip` is a public internet address that a monitor may request.
///
/// This is an allow-list for IPv6 (only global unicast outside special ranges) and a
/// block-list of every reserved range for IPv4. When in doubt, the answer is `false`.
pub fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => is_public_v4(ip),
        IpAddr::V6(ip) => is_public_v6(ip),
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();

    !(a == 0                                    // 0.0.0.0/8 "this network"
        || a == 10                              // 10.0.0.0/8 private
        || (a == 100 && (64..=127).contains(&b)) // 100.64.0.0/10 carrier-grade NAT
        || a == 127                             // 127.0.0.0/8 loopback
        || (a == 169 && b == 254)               // 169.254.0.0/16 link-local, cloud metadata
        || (a == 172 && (16..=31).contains(&b)) // 172.16.0.0/12 private
        || (a == 192 && b == 0 && c == 0)       // 192.0.0.0/24 IETF protocol assignments
        || (a == 192 && b == 0 && c == 2)       // 192.0.2.0/24 documentation
        || (a == 192 && b == 88 && c == 99)     // 192.88.99.0/24 6to4 relay
        || (a == 192 && b == 168)               // 192.168.0.0/16 private
        || (a == 198 && (b == 18 || b == 19))   // 198.18.0.0/15 benchmarking
        || (a == 198 && b == 51 && c == 100)    // 198.51.100.0/24 documentation
        || (a == 203 && b == 0 && c == 113)     // 203.0.113.0/24 documentation
        || a >= 224) // 224.0.0.0/4 multicast, 240.0.0.0/4 reserved, 255.255.255.255 broadcast
}

fn is_public_v6(ip: Ipv6Addr) -> bool {
    // ::ffff:a.b.c.d (mapped) is IPv4 in disguise. The deprecated "compatible" form ::a.b.c.d
    // is not: it falls outside 2000::/3 below, so it is never public (also ::1 and ::).
    if let Some(v4) = ip.to_ipv4_mapped() {
        return is_public_v4(v4);
    }

    let s = ip.segments();

    // 64:ff9b::/96 (NAT64) carries an IPv4 address in its last 32 bits.
    if s[0] == 0x0064 && s[1] == 0xff9b && s[2..6].iter().all(|&segment| segment == 0) {
        return is_public_v4(embedded_v4(s[6], s[7]));
    }

    // 2002::/16 (6to4) carries an IPv4 address in bits 16..48.
    if s[0] == 0x2002 {
        return is_public_v4(embedded_v4(s[1], s[2]));
    }

    // Only global unicast (2000::/3) can be public, minus the special ranges inside it.
    if s[0] & 0xe000 != 0x2000 {
        return false;
    }

    !(s[0] == 0x2001 && s[1] < 0x0200            // 2001::/23 IETF assignments, Teredo, benchmarking
        || (s[0] == 0x2001 && s[1] == 0x0db8)    // 2001:db8::/32 documentation
        || (s[0] == 0x3fff && s[1] < 0x1000)) // 3fff::/20 documentation
}

fn embedded_v4(high: u16, low: u16) -> Ipv4Addr {
    let [a, b] = high.to_be_bytes();
    let [c, d] = low.to_be_bytes();

    Ipv4Addr::new(a, b, c, d)
}
