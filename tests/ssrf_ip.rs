use std::net::IpAddr;

use app::ssrf::is_public_ip;

fn ip(text: &str) -> IpAddr {
    text.parse().unwrap_or_else(|_| panic!("{text} is not an IP address"))
}

#[test]
fn public_ipv4_addresses_are_allowed() {
    for text in [
        "8.8.8.8",
        "1.1.1.1",
        "93.184.216.34",
        "172.15.255.255", // just below 172.16.0.0/12
        "172.32.0.0",     // just above 172.16.0.0/12
        "100.63.255.255", // just below 100.64.0.0/10
        "100.128.0.0",    // just above 100.64.0.0/10
        "169.253.255.255",
        "169.255.0.0",
        "198.17.255.255",
        "198.20.0.0",
        "223.255.255.254",
    ] {
        assert!(is_public_ip(ip(text)), "{text} should be public");
    }
}

#[test]
fn private_and_reserved_ipv4_addresses_are_blocked() {
    for text in [
        "0.0.0.0",
        "0.255.255.255",
        "10.0.0.1",
        "10.255.255.255",
        "100.64.0.1",
        "100.127.255.255",
        "127.0.0.1",
        "127.255.255.254",
        "169.254.169.254", // cloud metadata
        "169.254.0.1",
        "172.16.0.1",
        "172.31.255.255",
        "192.0.0.1",
        "192.0.2.1",
        "192.88.99.1",
        "192.168.0.1",
        "192.168.255.255",
        "198.18.0.1",
        "198.19.255.255",
        "198.51.100.1",
        "203.0.113.1",
        "224.0.0.1",
        "239.255.255.255",
        "240.0.0.1",
        "255.255.255.255",
    ] {
        assert!(!is_public_ip(ip(text)), "{text} should be blocked");
    }
}

#[test]
fn public_ipv6_addresses_are_allowed() {
    for text in [
        "2606:4700:4700::1111", // Cloudflare
        "2001:4860:4860::8888", // Google
        "2a00:1450:4001:81b::200e",
        "2001:200::1", // just above 2001::/23
    ] {
        assert!(is_public_ip(ip(text)), "{text} should be public");
    }
}

#[test]
fn private_and_reserved_ipv6_addresses_are_blocked() {
    for text in [
        "::",
        "::1",
        "fc00::1",       // unique local
        "fd12:3456::1",  // unique local
        "fe80::1",       // link-local
        "fec0::1",       // deprecated site-local
        "ff02::1",       // multicast
        "2001:db8::1",   // documentation
        "2001::1",       // Teredo
        "2001:2::1",     // benchmarking
        "3fff::1",       // documentation
        "100::1",        // discard-only
        "1::1",          // outside 2000::/3
    ] {
        assert!(!is_public_ip(ip(text)), "{text} should be blocked");
    }
}

#[test]
fn ipv4_hidden_inside_ipv6_is_checked_as_ipv4() {
    for text in [
        "::ffff:127.0.0.1",
        "::ffff:10.0.0.1",
        "::ffff:169.254.169.254",
        "::ffff:192.168.1.1",
        "::127.0.0.1",           // IPv4-compatible
        "::8.8.8.8",             // IPv4-compatible, even with a public IPv4 inside
        "::808:808",
        "64:ff9b::7f00:1",       // NAT64 of 127.0.0.1
        "64:ff9b::a9fe:a9fe",    // NAT64 of 169.254.169.254
        "2002:7f00:1::1",        // 6to4 of 127.0.0.1
        "2002:c0a8:101::1",      // 6to4 of 192.168.1.1
    ] {
        assert!(!is_public_ip(ip(text)), "{text} should be blocked");
    }

    for text in [
        "::ffff:8.8.8.8",
        "64:ff9b::808:808",  // NAT64 of 8.8.8.8
        "2002:808:808::1",   // 6to4 of 8.8.8.8
    ] {
        assert!(is_public_ip(ip(text)), "{text} should be public");
    }
}
