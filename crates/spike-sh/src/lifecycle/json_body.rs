//! JSON encoding of request bodies and decoding of response bodies.
//!
//! Owns the mapping from serializer failures to `Error`. The serializer's
//! message is dropped: it can quote parts of the body. Depends on `domain`.

use std::io;

use serde::Serialize;
use serde::de::DeserializeOwned;
use zeroize::Zeroizing;

use crate::domain::Error;

/// Encodes `value` as a JSON request body, wiped on drop.
pub fn encode<T: Serialize>(value: &T) -> Result<Zeroizing<Vec<u8>>, Error> {
    // [SECURITY] The body can hold the integration token. It is measured
    // first and written into a buffer of the final size: a reallocation
    // would free a partial copy without wiping it.
    let mut size = ByteCount(0);
    serde_json::to_writer(&mut size, value).map_err(|_| Error::Encode)?;
    let mut body = Zeroizing::new(Vec::with_capacity(size.0));
    serde_json::to_writer(&mut *body, value).map_err(|_| Error::Encode)?;
    Ok(body)
}

/// Writer that counts bytes and stores none.
struct ByteCount(usize);

impl io::Write for ByteCount {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0 = self.0.saturating_add(bytes.len());
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Decodes the JSON response body of a read request.
pub fn decode<T: DeserializeOwned>(body: &[u8]) -> Result<T, Error> {
    serde_json::from_slice(body).map_err(|_| Error::Decode)
}

/// Decodes the JSON response body of a write request the API accepted.
pub fn decode_accepted<T: DeserializeOwned>(body: &[u8]) -> Result<T, Error> {
    serde_json::from_slice(body).map_err(|_| Error::AcceptedUnreadable { incident: None })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn body_is_allocated_once_at_its_final_size() {
        // A reallocation would free a buffer holding part of the token unwiped.
        for title_bytes in [1, 100, 300, 5_000] {
            let value = serde_json::json!({
                "integrationWebhook": "0000aaaa1111bbbb",
                "title": "t".repeat(title_bytes),
            });
            let body = encode(&value).unwrap();
            assert_eq!(body.capacity(), body.len(), "{title_bytes}");
            assert_eq!(
                serde_json::from_slice::<serde_json::Value>(&body).unwrap(),
                value
            );
        }
    }

    #[test]
    fn malformed_body_is_a_decode_error() {
        assert_eq!(decode::<Vec<u8>>(b"{not json").unwrap_err(), Error::Decode);
    }

    #[test]
    fn malformed_write_response_is_accepted_unreadable() {
        assert_eq!(
            decode_accepted::<Vec<u8>>(b"{not json").unwrap_err(),
            Error::AcceptedUnreadable { incident: None }
        );
    }
}
