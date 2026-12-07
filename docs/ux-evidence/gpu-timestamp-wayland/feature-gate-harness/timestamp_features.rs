pub(crate) const GPU_TIMESTAMP_QUERY_ENV: &str = "ELECTROCAD_GPU_TIMESTAMP_QUERIES";
pub(crate) const GPU_TIMESTAMP_FEATURES: wgpu::Features =
    wgpu::Features::TIMESTAMP_QUERY.union(wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TimestampFeatureRequest {
    Disabled,
    Enabled(wgpu::Features),
    Unsupported(wgpu::Features),
}

pub(crate) fn timestamp_feature_request(
    opted_in: bool,
    adapter_features: wgpu::Features,
) -> TimestampFeatureRequest {
    if !opted_in {
        return TimestampFeatureRequest::Disabled;
    }
    let missing = GPU_TIMESTAMP_FEATURES.difference(adapter_features);
    if missing.is_empty() {
        TimestampFeatureRequest::Enabled(GPU_TIMESTAMP_FEATURES)
    } else {
        TimestampFeatureRequest::Unsupported(missing)
    }
}

#[cfg(test)]
mod tests {
    use super::{TimestampFeatureRequest, timestamp_feature_request};

    #[test]
    fn diagnostic_timestamp_feature_request_is_opt_in_and_requires_both_features() {
        let timestamp = wgpu::Features::TIMESTAMP_QUERY;
        let encoder = wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
        let required = timestamp | encoder;

        assert_eq!(
            timestamp_feature_request(false, required),
            TimestampFeatureRequest::Disabled
        );
        assert_eq!(
            timestamp_feature_request(true, wgpu::Features::empty()),
            TimestampFeatureRequest::Unsupported(required)
        );
        assert_eq!(
            timestamp_feature_request(true, timestamp),
            TimestampFeatureRequest::Unsupported(encoder)
        );
        assert_eq!(
            timestamp_feature_request(true, required),
            TimestampFeatureRequest::Enabled(required)
        );
    }
}
