use sigma_core::report::{save_chart_png_base64, save_chart_svg};

#[test]
fn save_chart_png_base64_validates_and_writes_png() {
    let dir = std::env::temp_dir().join(format!(
        "sigmastudio_plot_png_{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let valid_path = dir.join("valid.png");
    let invalid_path = dir.join("invalid.png");

    // Minimal valid 1x1 transparent PNG
    let valid_b64 = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
    let (w, h) = save_chart_png_base64(valid_b64, &valid_path).expect("save valid png");
    assert_eq!((w, h), (1, 1));
    let written = std::fs::read(&valid_path).expect("read written png");
    assert_eq!(&written[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]);

    // Corrupted / non-PNG bytes must return Err without writing file
    assert!(save_chart_png_base64("data:image/png;base64,AAAA", &invalid_path).is_err());
    assert!(!invalid_path.exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn save_chart_svg_validates_and_blocks_script_injection() {
    let dir = std::env::temp_dir().join(format!(
        "sigmastudio_plot_svg_{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let valid_path = dir.join("plot.svg");
    let blocked_path = dir.join("evil.svg");

    let good_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><rect width="50" height="50" fill="#0f766e"/></svg>"##;
    let bytes = save_chart_svg(good_svg, &valid_path).expect("save valid svg");
    assert_eq!(bytes, good_svg.len());
    assert_eq!(std::fs::read_to_string(&valid_path).expect("read svg"), good_svg);

    let script_svg = r#"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script></svg>"#;
    assert!(save_chart_svg(script_svg, &blocked_path).is_err());
    assert!(!blocked_path.exists());

    for bad_svg in [
        r#"<svg xmlns="http://www.w3.org/2000/svg"><foreignObject><div>x</div></foreignObject></svg>"#,
        r#"<svg xmlns="http://www.w3.org/2000/svg"><a href="javascript:alert(1)">x</a></svg>"#,
        r#"<svg xmlns="http://www.w3.org/2000/svg" onload="alert(1)"></svg>"#,
        r#"<svg xmlns="http://www.w3.org/2000/svg"><image onerror="alert(1)"/></svg>"#,
    ] {
        assert!(save_chart_svg(bad_svg, &blocked_path).is_err());
        assert!(!blocked_path.exists());
    }

    assert!(save_chart_svg("not an svg at all", &blocked_path).is_err());
    assert!(!blocked_path.exists());

    let _ = std::fs::remove_dir_all(&dir);
}
