//! Compound API types.

/// The host owns object storage. A probe returns the same URI and tag as an upload.
pub type BundleStorage = std::sync::Arc<
    dyn Fn(
            &str,
            i64,
            Option<axum::body::Bytes>,
        ) -> Result<Option<(String, String)>, crate::api::errors::ApiError>
        + Send
        + Sync,
>;

/// A JSON parser over a gzip request body that stops past its decompressed-size bound.
pub type GzipJsonDeserializer<'body, 'reader> = serde_json::Deserializer<
    serde_json::de::IoRead<
        std::io::BufReader<
            &'reader mut crate::api::models::BoundedReader<
                flate2::read::MultiGzDecoder<&'body [u8]>,
            >,
        >,
    >,
>;
