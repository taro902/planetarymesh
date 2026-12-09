#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IpAddrFamily {
    Ipv4 = 4,
    Ipv6 = 6,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EndpointAddress {
    pub family: IpAddrFamily,
    pub public_bytes: [u8; 16],
    pub local_bytes: [u8; 16],
    pub local_port: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HairpinDecision {
    UseDirectLanCandidate { target_port: u16 },
    UsePublicNatTraversal,
}

#[must_use]
pub const fn is_private_ipv4(bytes: [u8; 4]) -> bool {
    let b0 = bytes[0];
    let b1 = bytes[1];
    b0 == 10
        || (b0 == 172 && b1 >= 16 && b1 <= 31)
        || (b0 == 192 && b1 == 168)
        || (b0 == 100 && (b1 & 0xC0) == 64)
}

#[must_use]
pub const fn is_private_ipv6(bytes: [u8; 16]) -> bool {
    (bytes[0] & 0xFE) == 0xFC || (bytes[0] == 0xFE && (bytes[1] & 0xC0) == 0x80)
}

#[must_use]
pub const fn evaluate_lan_hairpin_bypass(
    local: EndpointAddress,
    remote: EndpointAddress,
) -> HairpinDecision {
    if (local.family as u8) != (remote.family as u8) {
        return HairpinDecision::UsePublicNatTraversal;
    }

    match local.family {
        IpAddrFamily::Ipv4 => {
            let same_pub = local.public_bytes[0] == remote.public_bytes[0]
                && local.public_bytes[1] == remote.public_bytes[1]
                && local.public_bytes[2] == remote.public_bytes[2]
                && local.public_bytes[3] == remote.public_bytes[3];
            if !same_pub {
                return HairpinDecision::UsePublicNatTraversal;
            }
            let loc_priv = is_private_ipv4([
                local.local_bytes[0],
                local.local_bytes[1],
                local.local_bytes[2],
                local.local_bytes[3],
            ]);
            let rem_priv = is_private_ipv4([
                remote.local_bytes[0],
                remote.local_bytes[1],
                remote.local_bytes[2],
                remote.local_bytes[3],
            ]);
            let same_subnet24 = local.local_bytes[0] == remote.local_bytes[0]
                && local.local_bytes[1] == remote.local_bytes[1]
                && local.local_bytes[2] == remote.local_bytes[2];
            if loc_priv && rem_priv && same_subnet24 {
                HairpinDecision::UseDirectLanCandidate {
                    target_port: remote.local_port,
                }
            } else {
                HairpinDecision::UsePublicNatTraversal
            }
        }
        IpAddrFamily::Ipv6 => {
            let mut i = 0;
            while i < 8 {
                if local.public_bytes[i] != remote.public_bytes[i] {
                    return HairpinDecision::UsePublicNatTraversal;
                }
                i += 1;
            }
            if is_private_ipv6(local.local_bytes) && is_private_ipv6(remote.local_bytes) {
                HairpinDecision::UseDirectLanCandidate {
                    target_port: remote.local_port,
                }
            } else {
                HairpinDecision::UsePublicNatTraversal
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lan_hairpin_bypass_matches_same_public_and_rfc1918_subnet() {
        let mut a = EndpointAddress {
            family: IpAddrFamily::Ipv4,
            public_bytes: [0; 16],
            local_bytes: [0; 16],
            local_port: 51000,
        };
        a.public_bytes[0..4].copy_from_slice(&[203, 0, 113, 42]);
        a.local_bytes[0..4].copy_from_slice(&[192, 168, 1, 10]);

        let mut b = a;
        b.local_bytes[3] = 25;
        b.local_port = 52000;

        assert_eq!(
            evaluate_lan_hairpin_bypass(a, b),
            HairpinDecision::UseDirectLanCandidate { target_port: 52000 }
        );
        b.public_bytes[3] = 99;
        assert_eq!(
            evaluate_lan_hairpin_bypass(a, b),
            HairpinDecision::UsePublicNatTraversal
        );
    }
}