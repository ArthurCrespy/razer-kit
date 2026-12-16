use serde::Deserialize;

const BASE_URL: &str = "https://github.com/ArthurCrespy/razer-kit";

/// External pages the UI can open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Link {
    Source,
    Devices,
    AddDevice,
    ReportBug,
}

impl Link {
    pub fn url(self) -> String {
        let path = match self {
            Link::Source => "",
            Link::Devices => "/blob/master/README.md#supported-devices",
            Link::AddDevice => "/blob/master/docs/ADDING_DEVICES.md",
            Link::ReportBug => "/issues/new",
        };
        format!("{BASE_URL}{path}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls() {
        assert_eq!(
            Link::Source.url(),
            "https://github.com/ArthurCrespy/razer-kit"
        );
        assert_eq!(
            Link::Devices.url(),
            "https://github.com/ArthurCrespy/razer-kit/blob/master/README.md#supported-devices"
        );
        assert_eq!(
            Link::AddDevice.url(),
            "https://github.com/ArthurCrespy/razer-kit/blob/master/docs/ADDING_DEVICES.md"
        );
        assert_eq!(
            Link::ReportBug.url(),
            "https://github.com/ArthurCrespy/razer-kit/issues/new"
        );
    }

    #[test]
    fn deserializes_snake_case() {
        let link: Link = serde_json::from_str(r#""add_device""#).unwrap();
        assert_eq!(link, Link::AddDevice);
        let link: Link = serde_json::from_str(r#""report_bug""#).unwrap();
        assert_eq!(link, Link::ReportBug);
    }
}
