//! Tear property tests for the BIND zone parser helpers.
//!
//! Stateless properties over biased generators: strip_zone honors its
//! prefix contract and never panics (including names whose case folding
//! changes byte length), parse_zone never panics on token soup, valid
//! generated zone lines round-trip record for record, and the SRV/TLSA
//! name and TXT/proxied helpers keep their output contracts.
//!
//! Run with: cargo test -p lab-ops_tear-tests --test tear_dns

use lab_ops::cmd::dns_parser::can_proxy;
use lab_ops::cmd::dns_parser::parse_srv_name;
use lab_ops::cmd::dns_parser::parse_tlsa_name;
use lab_ops::cmd::dns_parser::parse_txt_data;
use lab_ops::cmd::dns_parser::parse_zone;
use lab_ops::cmd::dns_parser::split_data_and_proxied;
use lab_ops::cmd::dns_parser::strip_zone;
use tear_pbt::prelude::*;

/// FQDN/zone pairs biased toward suffix matches: a real suffix join, a
/// case-folded suffix join, the apex, and a no-separator near miss, with
/// trailing dots sprinkled in. Fully random strings almost never match.
fn fqdn_zone_gen() -> Gen<(String, String)> {
    r#gen::tuple((
        r#gen::string().max_len(6),
        r#gen::constant_from(["example.com", "K", "k", "İ", "ﬀ.de", "a.b", "EXAMPLE"]),
        r#gen::u8_range(0..=3),
        r#gen::u8_range(0..=2),
    ))
    .map(|(head, zone, variant, dots)| {
        let dot_str = ".".repeat(dots as usize);
        let fqdn = match variant {
            0 => format!("{head}.{zone}{dot_str}"),
            1 => format!("{head}.{}{dot_str}", zone.to_uppercase()),
            2 => format!("{zone}{dot_str}"),
            _ => format!("{head}{zone}"),
        };
        (fqdn, zone.to_owned())
    })
}

/// Regression pins below cover foldings whose byte length changes under
/// case folding (zone "k" vs FQDN tail ".K", "İ" vs "i̇"); strip_zone must
/// strip on a char boundary and never panic.
#[tear_pbt::test]
fn strip_zone_contract() {
    property(fqdn_zone_gen(), |cx, (fqdn, zone)| {
        let stripped = strip_zone(&fqdn, &zone);
        let f = fqdn.trim_end_matches('.');
        let z = zone.trim_end_matches('.');
        let suffix = format!(".{z}");
        let matched = f.to_lowercase().ends_with(&suffix.to_lowercase()) && !z.is_empty();
        cx.collect(if matched {
            "suffix-matched"
        } else {
            "suffix-unmatched"
        });
        if f == z {
            cx.collect("apex");
            prop_assert_eq!(&stripped, z, "apex-returns-zone");
        } else if matched {
            prop_assert!(
                f.get(..stripped.len()) == Some(stripped.as_str()),
                "matched-prefix: fqdn={fqdn:?} zone={zone:?} stripped={stripped:?}"
            );
            let tail = &f[stripped.len()..];
            prop_assert_eq!(
                tail.to_lowercase(),
                suffix.to_lowercase(),
                "matched-tail: fqdn={fqdn:?} zone={zone:?} stripped={stripped:?}"
            );
        } else {
            prop_assert_eq!(&stripped, f, "unmatched-unchanged");
        }
    })
    .example(("a.K".to_owned(), "K".to_owned()))
    .example(("www.K.example".to_owned(), "K.example".to_owned()))
    .example(("a.K".to_owned(), "k".to_owned()))
    .example(("a.İ".to_owned(), "i̇".to_owned()))
    .failure_dir("none")
    .check();
}

/// Token soup biased toward zone-shaped text: random words reach the
/// parser's regexes and TTL overflow paths far more often than raw strings.
fn token_soup_gen() -> Gen<String> {
    r#gen::vec(
        r#gen::tuple((
            r#gen::constant_from(["example.com.", "", "x", "a.b."]),
            r#gen::constant_from(["3600", "0", "999999999999999999999", "abc", ""]),
            r#gen::constant_from(["IN", "in", "XX", ""]),
            r#gen::constant_from(["A", "AAAA", "SOA", "TXT", ""]),
            r#gen::constant_from(["1.2.3.4", "\"hi\"", "x", ""]),
            r#gen::option(r#gen::constant_from([
                " ; cf_tags=cf-proxied:true",
                " ; cf_tags=cf-proxied:false",
            ])),
        )),
        0..=6,
    )
    .map(|lines| {
        lines
            .iter()
            .map(|(name, ttl, class, rtype, data, annotation)| {
                format!(
                    "{name} {ttl} {class} {rtype} {data}{}",
                    annotation.unwrap_or("")
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    })
}

#[tear_pbt::test]
fn parse_zone_never_panics() {
    property(token_soup_gen(), |cx, content| {
        let records = parse_zone(&content);
        cx.collect(if records.is_empty() {
            "empty"
        } else {
            "has-records"
        });
        for record in &records {
            prop_assert!(record.rtype != "SOA", "soa-leaked: {record:?}");
            prop_assert!(!record.name.is_empty(), "nameless-record: {record:?}");
        }
    })
    .check();
}

#[tear_pbt::test]
fn parse_zone_round_trip() {
    let rows = r#gen::vec(
        r#gen::tuple((
            r#gen::alphanumeric()
                .min_len(1)
                .max_len(6)
                .map(|s| format!("{s}.example.com.")),
            r#gen::u32_range(0..=86400),
            r#gen::constant_from([
                "A", "AAAA", "CNAME", "MX", "TXT", "SRV", "TLSA", "NS", "SOA", "a",
            ]),
            r#gen::alphanumeric().min_len(1).max_len(8),
            r#gen::option(r#gen::bool()),
        )),
        0..=6,
    );
    property(rows, |cx, rows| {
        let mut text = String::new();
        for (name, ttl, rtype, data, proxied) in &rows {
            let annotation = match proxied {
                Some(flag) => format!(" ; cf_tags=cf-proxied:{flag}"),
                None => String::new(),
            };
            text.push_str(&format!("{name} {ttl} IN {rtype} {data}{annotation}\n"));
        }
        let records = parse_zone(&text);
        let expected: Vec<_> = rows
            .iter()
            .filter(|(_, _, rtype, _, _)| rtype.to_uppercase() != "SOA")
            .collect();
        cx.collect(if expected.is_empty() {
            "all-soa-or-empty"
        } else {
            "has-records"
        });
        prop_assert_eq!(records.len(), expected.len(), "count: text={text:?}");
        for (record, (name, ttl, rtype, data, proxied)) in records.iter().zip(&expected) {
            prop_assert_eq!(record.name.as_str(), name.as_str(), "name");
            prop_assert_eq!(record.ttl, *ttl, "ttl");
            prop_assert_eq!(&record.rtype, &rtype.to_uppercase(), "rtype");
            prop_assert_eq!(record.data.as_str(), data.as_str(), "data");
            prop_assert_eq!(record.proxied, *proxied, "proxied");
        }
    })
    .check();
}

/// Structured SRV/TLSA-style names under one zone: underscore and bare
/// service/proto labels, an optional extra label, and the apex. Built from
/// parts (not filtered) so every variant is common.
fn srv_parts_gen() -> Gen<(String, String, Option<String>, u8)> {
    r#gen::tuple((
        r#gen::constant_from(["sip", "mx", "xmpp"]),
        r#gen::constant_from(["tcp", "udp"]),
        r#gen::option(r#gen::constant_from(["region", "mc"])),
        r#gen::u8_range(0..=4),
    ))
    .map(|(svc, proto, rest, variant)| {
        (
            svc.to_owned(),
            proto.to_owned(),
            rest.map(str::to_owned),
            variant,
        )
    })
}

/// parse_srv_name strips the leading underscore from a present
/// service/proto label ("_sip" -> "sip", "_tcp" -> "tcp"); fallbacks for
/// apex and missing-underscore names return the same bare forms
/// ("unknown" / "tcp"). The pinned examples are the regression cases.
#[tear_pbt::test]
fn srv_name_contract() {
    property(srv_parts_gen(), |_cx, (svc, proto, rest, variant)| {
        let zone = "example.com";
        let tail = rest.as_ref().map_or_else(String::new, |r| format!("{r}."));
        let (fqdn, want_service, want_proto, want_name) = match variant {
            1 => (
                zone.to_owned(),
                "unknown".to_owned(),
                "tcp".to_owned(),
                zone.to_owned(),
            ),
            2 => (
                format!("{svc}._{proto}.{tail}{zone}"),
                "unknown".to_owned(),
                proto.clone(),
                rest.clone().unwrap_or_else(|| "@".to_owned()),
            ),
            3 => (
                format!("_{svc}.{proto}.{tail}{zone}"),
                svc.clone(),
                "tcp".to_owned(),
                rest.clone().unwrap_or_else(|| "@".to_owned()),
            ),
            4 => (
                format!("{svc}.{proto}.{tail}{zone}"),
                "unknown".to_owned(),
                "tcp".to_owned(),
                rest.clone().unwrap_or_else(|| "@".to_owned()),
            ),
            _ => (
                format!("_{svc}._{proto}.{tail}{zone}"),
                svc.clone(),
                proto.clone(),
                rest.clone().unwrap_or_else(|| "@".to_owned()),
            ),
        };
        let (name, service, got_proto) = parse_srv_name(&fqdn, zone);
        prop_assert_eq!(&service, &want_service, "srv-service: fqdn={fqdn:?}");
        prop_assert_eq!(&got_proto, &want_proto, "srv-proto: fqdn={fqdn:?}");
        prop_assert_eq!(&name, &want_name, "srv-name: fqdn={fqdn:?}");
    })
    .example(("sip".to_owned(), "tcp".to_owned(), None, 1))
    .example(("sip".to_owned(), "tcp".to_owned(), None, 2))
    .example(("sip".to_owned(), "tcp".to_owned(), None, 3))
    .failure_dir("none")
    .check();
}

#[tear_pbt::test]
fn tlsa_name_contract() {
    let name_gen = r#gen::tuple((
        r#gen::constant_from(["443", "8443", "abc", "0"]),
        r#gen::constant_from(["tcp", "udp"]),
        r#gen::option(r#gen::constant_from(["region", "mc"])),
        r#gen::u8_range(0..=3),
    ));
    property(name_gen, |_cx, (port_label, proto, rest, variant)| {
        let proto = proto.to_owned();
        let zone = "example.com";
        let tail = rest.map_or_else(String::new, |r| format!("{r}."));
        let want_port: u32 = port_label.parse().unwrap_or(0);
        let (fqdn, want_p, want_proto, want_name) = match variant {
            1 => (zone.to_owned(), 0, "tcp".to_owned(), zone.to_owned()),
            2 => (
                format!("{port_label}._{proto}.{tail}{zone}"),
                0,
                proto.clone(),
                rest.map(str::to_owned).unwrap_or_else(|| "@".to_owned()),
            ),
            3 => (
                format!("_{port_label}.{proto}.{tail}{zone}"),
                want_port,
                "tcp".to_owned(),
                rest.map(str::to_owned).unwrap_or_else(|| "@".to_owned()),
            ),
            _ => (
                format!("_{port_label}._{proto}.{tail}{zone}"),
                want_port,
                proto.clone(),
                rest.map(str::to_owned).unwrap_or_else(|| "@".to_owned()),
            ),
        };
        let (name, port, got_proto) = parse_tlsa_name(&fqdn, zone);
        prop_assert_eq!(port, want_p, "tlsa-port: fqdn={fqdn:?}");
        prop_assert_eq!(&got_proto, &want_proto, "tlsa-proto: fqdn={fqdn:?}");
        prop_assert_eq!(&name, &want_name, "tlsa-name: fqdn={fqdn:?}");
    })
    .check();
}

#[tear_pbt::test]
fn txt_data_and_proxied_contract() {
    let segments = r#gen::vec(r#gen::alphanumeric().min_len(0).max_len(6), 0..=4);
    let input_gen = r#gen::tuple((
        segments,
        r#gen::bool(),
        r#gen::option(r#gen::bool()),
        r#gen::alphanumeric().min_len(1).max_len(6),
    ));
    property(input_gen, |_cx, (parts, unterminated, proxied, data)| {
        let mut raw: String = parts
            .iter()
            .map(|p| format!("\"{p}\""))
            .collect::<Vec<_>>()
            .join(" ");
        if unterminated {
            raw.push_str(" \"tail");
        }
        let want: String = parts.concat();
        prop_assert_eq!(&parse_txt_data(&raw), &want, "txt-concat: raw={raw:?}");

        let annotated = match proxied {
            Some(flag) => format!("{data} ; cf_tags=cf-proxied:{flag}"),
            None => data.clone(),
        };
        let (got_data, got_proxied) = split_data_and_proxied(&annotated);
        prop_assert_eq!(&got_data, &data, "proxied-data: raw={annotated:?}");
        prop_assert_eq!(got_proxied, proxied, "proxied-flag: raw={annotated:?}");
        prop_assert!(
            can_proxy("A") && can_proxy("AAAA") && can_proxy("CNAME"),
            "can-proxy-supported"
        );
        prop_assert!(!can_proxy("TXT"), "can-proxy-unsupported");
    })
    .check();
}
