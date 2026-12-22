//! A push to this device (ADR 0081, decision 6; ADR 0202): the keys a
//! machine seals one to, and the one function that opens it.
//!
//! A machine pushes as to a browser (`platform/network/engine`, `push`):
//! a body sealed to the device's keys (RFC 8291, `aes128gcm`), signed
//! with the device's push key (RFC 8292). A browser has both from its own
//! push service. A phone makes them here, keeps them as it keeps its
//! seed, and opens what a push carried here too: on Android in the
//! handler of a data message, on an iPhone in the notification's
//! extension, the same call.
//!
//! The keys are one text, `<private>.<secret>.<signs>`, each base64url:
//! the P-256 private key a push is sealed to, the 16-byte secret, and the
//! private half of the push key. The frame keeps the text and never reads
//! it; [`push_says`] gives what a machine is told.

use crate::{LinkError, bytes_of, failed};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use p256::{PublicKey, SecretKey};
use ring::rand::{SecureRandom as _, SystemRandom};
use ring::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair as _};
use ring::{aead, hmac};

/// The keys, read.
struct Keys {
    private: SecretKey,
    secret: Vec<u8>,
    signs: SecretKey,
}

/// A P-256 public key as a push names one: uncompressed, base64url.
fn public(of: &SecretKey) -> String {
    URL_SAFE_NO_PAD.encode(of.public_key().to_sec1_bytes())
}

fn read(keys: &str) -> Result<Keys, LinkError> {
    let none = || failed("not a device's push keys");
    let mut parts = keys.split('.').map(bytes_of);
    let mut next = || parts.next().ok_or_else(none)?;
    let (private, secret, signs) = (next()?, next()?, next()?);
    if secret.len() != 16 || parts.next().is_some() {
        return Err(none());
    }
    Ok(Keys {
        private: SecretKey::from_slice(&private).map_err(|_| none())?,
        secret,
        signs: SecretKey::from_slice(&signs).map_err(|_| none())?,
    })
}

/// A P-256 private key the system's random bytes give.
fn made(rng: &SystemRandom) -> Result<SecretKey, LinkError> {
    let mut bytes = [0u8; 32];
    // A scalar out of the curve's order is one draw in 2^32.
    for _ in 0..8 {
        rng.fill(&mut bytes)
            .map_err(|_| failed("the system gave no random bytes"))?;
        if let Ok(key) = SecretKey::from_slice(&bytes) {
            return Ok(key);
        }
    }
    Err(failed("the system's random bytes gave no key"))
}

/// Makes a device's keys for pushes, once: the text the frame keeps.
pub fn push_keys() -> Result<String, LinkError> {
    let rng = SystemRandom::new();
    let (private, signs) = (made(&rng)?, made(&rng)?);
    let mut secret = [0u8; 16];
    rng.fill(&mut secret)
        .map_err(|_| failed("the system gave no random bytes"))?;
    let text = |bytes: &[u8]| URL_SAFE_NO_PAD.encode(bytes);
    Ok(format!(
        "{}.{}.{}",
        text(&private.to_bytes()),
        text(&secret),
        text(&signs.to_bytes())
    ))
}

/// What a machine is told of `keys`, as JSON: the contract's
/// `Subscription` but for its `endpoint`, which a push service gives.
pub fn push_says(keys: &str) -> Result<String, LinkError> {
    let keys = read(keys)?;
    Ok(format!(
        r#"{{"p256dh":"{}","auth":"{}","key":"{}","signs":"{}"}}"#,
        public(&keys.private),
        URL_SAFE_NO_PAD.encode(&keys.secret),
        public(&keys.signs),
        URL_SAFE_NO_PAD.encode(keys.signs.to_bytes()),
    ))
}

/// A push service's Authorization header (RFC 8292). The machine
/// signs a push and the device gives back its endpoint with the same
/// request signature. `audience` is the service's origin, `now` Unix
/// seconds. A token lasts twelve hours.
pub fn vapid(signs: &EcdsaKeyPair, audience: &str, now: i64) -> Result<String, String> {
    let part = |json: serde_json::Value| URL_SAFE_NO_PAD.encode(json.to_string());
    let token = format!(
        "{}.{}",
        part(serde_json::json!({ "typ": "JWT", "alg": "ES256" })),
        part(serde_json::json!({
            "aud": audience,
            "exp": now + 12 * 60 * 60,
            // Whom the push service may write to about this sender.
            "sub": "https://banda.so",
        })),
    );
    let signature =
        (signs.sign(&SystemRandom::new(), token.as_bytes())).map_err(|error| error.to_string())?;
    Ok(format!(
        "vapid t={token}.{}, k={}",
        URL_SAFE_NO_PAD.encode(signature.as_ref()),
        URL_SAFE_NO_PAD.encode(signs.public_key().as_ref())
    ))
}

/// The phone returns an endpoint to the gateway named by its build.
pub fn push_release(keys: &str, gateway: &str, now: i64) -> Result<String, LinkError> {
    let key = read(keys)?.signs;
    let signs = EcdsaKeyPair::from_private_key_and_public_key(
        &ECDSA_P256_SHA256_FIXED_SIGNING,
        &key.to_bytes(),
        &key.public_key().to_sec1_bytes(),
        &SystemRandom::new(),
    )
    .map_err(failed)?;
    vapid(&signs, gateway, now).map_err(failed)
}

/// The one record's key and nonce (RFC 8291, section 3.4). The
/// sending machine and receiving phone have the same shared secret.
/// The device's public key comes first on both sides.
pub fn push_record(
    ua_public: &[u8],
    auth: &[u8],
    salt: &[u8],
    as_public: &[u8],
    ecdh_secret: &[u8],
) -> Result<(aead::LessSafeKey, aead::Nonce), String> {
    let mac = |key: &[u8], parts: &[&[u8]]| {
        let mut signing = hmac::Context::with_key(&hmac::Key::new(hmac::HMAC_SHA256, key));
        parts.iter().for_each(|part| signing.update(part));
        signing.sign()
    };
    let prk_key = mac(auth, &[ecdh_secret]);
    let ikm = mac(
        prk_key.as_ref(),
        &[b"WebPush: info\0", ua_public, as_public, &[1]],
    );
    let prk = mac(salt, &[ikm.as_ref()]);
    let cek = mac(prk.as_ref(), &[b"Content-Encoding: aes128gcm\0", &[1]]);
    let nonce = mac(prk.as_ref(), &[b"Content-Encoding: nonce\0", &[1]]);

    let key = aead::UnboundKey::new(&aead::AES_128_GCM, &cek.as_ref()[..16])
        .map_err(|error| error.to_string())?;
    let nonce = aead::Nonce::try_assume_unique_for_key(&nonce.as_ref()[..12])
        .map_err(|error| error.to_string())?;
    Ok((aead::LessSafeKey::new(key), nonce))
}

/// What a push says: `sealed`, its body in base64url, opened with `keys`
/// (RFC 8291; RFC 8188, one record). One sealed to other keys, cut or
/// changed opens to nothing.
pub fn push_opened(keys: &str, sealed: &str) -> Result<String, LinkError> {
    let none = || failed("the push does not open");
    let keys = read(keys)?;
    let body = bytes_of(sealed)?;
    // The salt, the record's size, then the sender's key and its length.
    let (salt, rest) = body.split_at_checked(16).ok_or_else(none)?;
    let (size, rest) = rest.split_at_checked(4).ok_or_else(none)?;
    let (length, rest) = rest.split_first().ok_or_else(none)?;
    let (as_public, record) = rest.split_at_checked(*length as usize).ok_or_else(none)?;
    let size = u32::from_be_bytes(size.try_into().map_err(|_| none())?) as usize;
    if record.len() > size {
        return Err(failed("a push is one record"));
    }
    let theirs = PublicKey::from_sec1_bytes(as_public).map_err(|_| none())?;
    let shared = keys.private.diffie_hellman(&theirs);
    let ua_public = keys.private.public_key().to_sec1_bytes();

    let (key, nonce) = push_record(
        &ua_public,
        &keys.secret,
        salt,
        as_public,
        shared.raw_secret_bytes(),
    )
    .map_err(failed)?;
    let mut record = record.to_vec();
    let plain = key
        .open_in_place(nonce, aead::Aad::empty(), &mut record)
        .map_err(|_| none())?;
    // Its padding, then the delimiter of a last record, 2.
    let said = plain.iter().rposition(|byte| *byte != 0).ok_or_else(none)?;
    if plain[said] != 2 {
        return Err(none());
    }
    String::from_utf8(plain[..said].to_vec()).map_err(|_| failed("the push is not text"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RFC 8291, section 5 and appendix A: the receiver's private key and
    /// secret, and the push.
    const PRIVATE: &str = "q1dXpw3UpT5VOmu_cf_v6ih07Aems3njxI-JWgLcM94";
    const PUBLIC: &str =
        "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";
    const SECRET: &str = "BTBZMqHH6r4Tts7J_aSIgg";
    const SEALED: &str = "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPTpK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_Qulcy4a-fN";

    fn keys() -> String {
        format!("{PRIVATE}.{SECRET}.{PRIVATE}")
    }

    #[test]
    fn returning_an_address_uses_the_same_push_key_the_machine_received() {
        let keys = push_keys().unwrap();
        let says: serde_json::Value = serde_json::from_str(&push_says(&keys).unwrap()).unwrap();
        let header = push_release(&keys, "https://push.example", 1000).unwrap();
        let (_, public) = header.split_once(", k=").unwrap();
        assert_eq!(public, says["key"].as_str().unwrap());
    }

    #[test]
    fn a_push_sealed_as_the_rfc_s_example_opens_to_its_words() {
        assert_eq!(
            push_opened(&keys(), SEALED).unwrap(),
            "When I grow up, I want to be a watermelon"
        );
    }

    #[test]
    fn a_push_to_other_keys_cut_or_changed_does_not_open() {
        let others = push_keys().unwrap();
        assert!(push_opened(&others, SEALED).is_err());
        let other_secret = format!("{PRIVATE}.{}.{PRIVATE}", "AAAAAAAAAAAAAAAAAAAAAA");
        assert!(push_opened(&other_secret, SEALED).is_err());
        for cut in [0, 10, 20, 21, 86, SEALED.len() - 2] {
            assert!(push_opened(&keys(), &SEALED[..cut]).is_err(), "{cut}");
        }
        let mut changed = bytes_of(SEALED).unwrap();
        *changed.last_mut().unwrap() ^= 1;
        assert!(push_opened(&keys(), &URL_SAFE_NO_PAD.encode(changed)).is_err());
        assert!(push_opened(&keys(), "not base64url!").is_err());
    }

    #[test]
    fn the_keys_made_say_what_a_machine_is_told_and_no_private_key_but_the_one_that_signs() {
        let says = push_says(&keys()).unwrap();
        assert_eq!(
            says,
            format!(
                r#"{{"p256dh":"{PUBLIC}","auth":"{SECRET}","key":"{PUBLIC}","signs":"{PRIVATE}"}}"#
            )
        );
        let (one, other) = (push_keys().unwrap(), push_keys().unwrap());
        assert_ne!(one, other);
        let parts: Vec<_> = one.split('.').collect();
        assert_eq!(parts.len(), 3);
        // The key a push is sealed to stays here.
        assert!(!push_says(&one).unwrap().contains(parts[0]));
        for broken in [
            "",
            "no keys",
            &format!("{PRIVATE}.{SECRET}"),
            &format!("{one}.AAAA"),
        ] {
            assert!(push_says(broken).is_err(), "{broken}");
            assert!(push_opened(broken, SEALED).is_err(), "{broken}");
        }
    }
}
