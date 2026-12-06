use super::*;

#[test]
fn resolves_relative_urls() {
    assert_eq!(
        absolute("/api/wallpapers/a/preview?size=800"),
        "https://mcblock.top/api/wallpapers/a/preview?size=800"
    );
}

#[test]
fn rewrites_preview_size() {
    assert_eq!(
        with_size("https://mcblock.top/a?size=800&v=1", 1920),
        "https://mcblock.top/a?size=1920&v=1"
    );
    assert_eq!(
        with_size("https://mcblock.top/a", 1920),
        "https://mcblock.top/a?size=1920"
    );
}

#[test]
fn rejects_foreign_hosts() {
    assert!(download("https://example.com/a.jpg", 1024, None).is_err());
}

#[test]
fn parses_list_response() {
    let body = br#"{"success":true,"data":{"wallpapers":[{"id":"wp_1","title":"A","type":"static","thumbnailUrl":"/t.jpg","previewUrl":"/p.jpg?size=1920","resolution":"1920x1080"}],"pagination":{"page":1,"limit":20,"total":1,"totalPages":1,"hasNext":false,"hasPrev":false}}}"#;
    let envelope: Envelope = serde_json::from_slice(body).unwrap();
    let data = envelope.data.unwrap();
    assert_eq!(data.wallpapers[0].id, "wp_1");
    assert_eq!(data.pagination.total_pages, 1);
}
