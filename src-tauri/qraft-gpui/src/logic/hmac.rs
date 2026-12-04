//! HMAC 摘要：SHA-1/224/256/384/512 × hex/base64/base64url。

use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use hmac::{Hmac, Mac};
use sha1::Sha1;
use sha2::{Sha224, Sha256, Sha384, Sha512};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Algorithm {
    Sha1,
    Sha224,
    Sha256,
    Sha384,
    Sha512,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    Hex,
    Base64,
    Base64Url,
}

pub fn compute(message: &str, secret: &str, algorithm: Algorithm, encoding: Encoding) -> String {
    macro_rules! mac {
        ($digest:ty) => {{
            let mut mac = <Hmac<$digest> as Mac>::new_from_slice(secret.as_bytes())
                .expect("HMAC accepts any key");
            mac.update(message.as_bytes());
            mac.finalize().into_bytes().to_vec()
        }};
    }
    let bytes = match algorithm {
        Algorithm::Sha1 => mac!(Sha1),
        Algorithm::Sha224 => mac!(Sha224),
        Algorithm::Sha256 => mac!(Sha256),
        Algorithm::Sha384 => mac!(Sha384),
        Algorithm::Sha512 => mac!(Sha512),
    };
    match encoding {
        Encoding::Hex => {
            use std::fmt::Write as _;
            bytes.iter().fold(String::new(), |mut out, byte| {
                let _ = write!(out, "{byte:02x}");
                out
            })
        }
        Encoding::Base64 => STANDARD.encode(bytes),
        Encoding::Base64Url => URL_SAFE_NO_PAD.encode(bytes),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hmac_sha256_matches_rfc4231_example() {
        // RFC 4231 Test Case 1
        let result = compute("Hi There", "Jefe", Algorithm::Sha256, Encoding::Hex);
        assert_eq!(
            result,
            "6bfb115ca30df3be0dfdffe79a51cbee88186db55acc287af148d7ff6220f92e"
        );
    }

    #[test]
    fn encodings_agree_on_bytes() {
        let hex = compute("m", "k", Algorithm::Sha256, Encoding::Hex);
        let b64 = compute("m", "k", Algorithm::Sha256, Encoding::Base64);
        assert_eq!(
            hex,
            STANDARD
                .decode(b64)
                .unwrap()
                .iter()
                .fold(String::new(), |mut out, b| {
                    use std::fmt::Write as _;
                    let _ = write!(out, "{b:02x}");
                    out
                })
        );
    }

    #[test]
    fn algorithms_have_expected_lengths() {
        for (algorithm, bytes) in [
            (Algorithm::Sha1, 20),
            (Algorithm::Sha224, 28),
            (Algorithm::Sha256, 32),
            (Algorithm::Sha384, 48),
            (Algorithm::Sha512, 64),
        ] {
            let hex = compute("x", "y", algorithm, Encoding::Hex);
            assert_eq!(hex.len(), bytes * 2);
        }
    }
}
