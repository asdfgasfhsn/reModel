//! `remodel bezel check FRAME --placement WxH --aspect RULE` through the real command line:
//! the global `--aspect` (the render view's) must not take the rule's place.

use std::process::Command;

/// A 400x300 frame with a 4:3 window and extend spans on both side borders.
fn frame(name: &str) -> std::path::PathBuf {
    let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../out/scratch/test-bezel-cli")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let mut px = vec![255u8; 400 * 300 * 4];
    for y in 50..200 {
        for x in 100..300 {
            px[(y * 400 + x) * 4 + 3] = 0;
        }
    }
    let p = d.join("f.png");
    std::fs::write(&p, png::encode_rgba(400, 300, &px)).unwrap();
    std::fs::write(
        d.join("f.txt"),
        "window = 100,50,200,150\nextend = top 20-80, 320-380\nextend = bottom 20-80, 320-380\n",
    )
    .unwrap();
    p
}

fn check(p: &std::path::Path, aspect: &str) -> serde_json::Value {
    let out = Command::new(env!("CARGO_BIN_EXE_remodel"))
        .args(["bezel", "check"])
        .arg(p)
        .args(["--placement", "3440x1440", "--wide", "follow", "--aspect", aspect])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn the_aspect_rule_shapes_the_picture_of_an_extend_frame() {
    let p = frame("aspect");
    let (fit, four3, wide) = (check(&p, "fit"), check(&p, "4:3"), check(&p, "16:9"));
    let pa = |j: &serde_json::Value| j["picture_aspect"].as_f64().unwrap();
    assert!((pa(&fit) - 3440.0 / 1440.0).abs() < 0.01, "{fit}");
    assert!((pa(&four3) - 4.0 / 3.0).abs() < 0.01, "{four3}");
    assert!((pa(&wide) - 16.0 / 9.0).abs() < 0.01, "{wide}");
    // Fit widens the frame to the window; 4:3 is the frame as made (nothing to extend).
    assert!(fit["extension"]["art_px"].as_f64().unwrap() > 0.0, "{fit}");
    assert!(four3.get("extension").is_none(), "{four3}");
    let ext = |j: &serde_json::Value| j["extension"]["art_px"].as_f64().unwrap();
    assert!(ext(&wide) > 0.0 && ext(&wide) < ext(&fit), "{wide}");
    assert!(four3["picture"]["w"].as_f64().unwrap() < fit["picture"]["w"].as_f64().unwrap());
}
