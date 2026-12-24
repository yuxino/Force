//! Stable, actionable descriptions. Never display a provider's arbitrary error body.
pub(crate) fn describe_service_error(
    status: u16,
    code: Option<&str>,
    kind: Option<&str>,
) -> String {
    let has = |expected: &str| code == Some(expected) || kind == Some(expected);
    let action = if status == 402 || has("insufficient_quota") || has("insufficient_balance") {
        "账号余额或额度不足，请检查服务商账户。"
    } else if status == 401 || has("invalid_api_key") {
        "认证失败，请在设置中检查 API Key。"
    } else if status == 403 || has("permission_denied") {
        "请求未获授权，请检查账号权限和服务商限制。"
    } else if has("model_not_found") || has("invalid_model") {
        "所选模型不可用，请在设置中填写服务商当前支持的模型。"
    } else {
        match status {
            300..=399 => "服务返回重定向，已拒绝请求。请检查接口地址。",
            400 | 422 => "服务无法处理请求，请检查模型或接口配置。",
            404 => "接口或模型不存在，请检查设置。",
            408 | 504 => "服务请求超时，请稍后重试。",
            429 => "请求频率或并发达到限制，请稍后重试。",
            500..=599 => "服务暂时不可用，请稍后重试。",
            _ => "服务请求失败，请检查配置或联系服务商。",
        }
    };
    format!("{action}（HTTP {status}）")
}

#[cfg(test)]
mod tests {
    use super::describe_service_error as describe;

    #[test]
    fn balance_and_quota_are_not_rate_limit() {
        assert!(describe(402, None, None).contains("余额"));
        assert!(describe(429, Some("insufficient_quota"), None).contains("额度"));
        assert!(describe(429, None, Some("insufficient_quota")).contains("额度"));
        assert!(describe(429, None, None).contains("频率"));
        assert!(describe(429, Some("rate_limit_exceeded"), None).contains("频率"));
    }

    #[test]
    fn statuses_give_distinct_recovery_actions() {
        for (status, expected) in [
            (301, "重定向"),
            (400, "配置"),
            (401, "API Key"),
            (403, "权限"),
            (404, "接口或模型"),
            (408, "超时"),
            (422, "配置"),
            (500, "暂时不可用"),
            (503, "暂时不可用"),
            (504, "超时"),
        ] {
            let output = describe(status, None, None);
            assert!(output.contains(expected), "{output}");
            assert!(output.contains(&status.to_string()));
        }
        assert!(describe(404, Some("model_not_found"), None).contains("所选模型不可用"));
    }

    #[test]
    fn unexpected_provider_fields_are_not_disclosed() {
        let output = describe(400, Some("secret-key"), Some("private user text"));
        assert!(!output.contains("secret-key"));
        assert!(!output.contains("private user text"));
        assert!(describe(418, None, None).contains("HTTP 418"));
    }
}
