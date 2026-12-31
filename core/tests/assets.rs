//! Images in a Space (`docs/space-format/templates.md`, "Images"): saving a pasted
//! image beside its Page without replacing a file, the slug it is named by,
//! and the images a Page shows, in a Space in a temp dir.

mod support;

use slate_core::assets::{AssetError, image_slug};
use support::{TempSpace, block, example};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nfake";

#[test]
fn image_save() {
    let env = TempSpace::new();
    let folder = "projects/aeris/plans/2026-01-14-auth";
    env.put(&format!("{folder}/plan.md"), "# Auth\n");
    let first = env.dir().join(folder).join("assets/plan-1.png");
    std::fs::create_dir_all(first.parent().unwrap()).unwrap();
    std::fs::write(&first, b"already here").unwrap();
    let spaces = env.spaces();

    let saved = spaces
        .default_space()
        .save_image(&format!("{folder}/plan.md"), "png", PNG)
        .unwrap();

    let expected = &example("image-save")[0].text;
    let saved_path = format!("saved: {}", saved.path);
    let inserted = format!("inserted: \"{}\"", saved.markdown());
    assert!(expected.contains(&saved_path), "{saved_path}");
    assert!(expected.contains(&inserted), "{inserted}");
    assert_eq!(saved.link, "assets/plan-2.png");
    assert_eq!(saved.file, env.dir().join(&saved.path));
    assert_eq!(
        std::fs::read(&first).unwrap(),
        b"already here",
        "never replaced"
    );
    assert_eq!(std::fs::read(&saved.file).unwrap(), PNG);
}

#[test]
fn saving_again_takes_the_next_number_and_the_folder_is_made() {
    let env = TempSpace::new();
    env.put("Cache layer.md", "# Cache\n");
    let spaces = env.spaces();
    let space = spaces.default_space();

    let a = space.save_image("Cache layer.md", "png", PNG).unwrap();
    let b = space.save_image("Cache layer", "JPG", b"jpeg").unwrap();

    assert_eq!(a.path, "assets/cache-layer-1.png");
    assert_eq!(b.path, "assets/cache-layer-2.jpg");
    assert_eq!(b.markdown(), "![](assets/cache-layer-2.jpg)");
}

#[test]
fn image_slug_follows_the_format_doc() {
    let pairs = &example("image-slug")[0].text;
    for line in pairs.lines() {
        let (name, slug) = line.rsplit_once(": ").unwrap();
        let name = name.trim_matches('"');
        assert_eq!(image_slug(name), slug, "{name}");
    }
}

#[cfg(unix)]
#[test]
fn saving_refuses_other_kinds_a_missing_page_and_a_folder_outside_the_space() {
    let env = TempSpace::new();
    env.put("a.md", "# A\n");
    let outside = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(outside.path(), env.dir().join("assets")).unwrap();
    let spaces = env.spaces();
    let space = spaces.default_space();

    let kind = space.save_image("a.md", "svg", b"<svg/>").unwrap_err();
    let missing = space.save_image("nope.md", "png", PNG).unwrap_err();
    let out = space.save_image("a.md", "png", PNG).unwrap_err();

    assert!(matches!(kind, AssetError::Kind { .. }), "{kind}");
    assert_eq!(
        kind.to_string(),
        "slate saves png, jpg, jpeg, gif and webp images, not `svg`"
    );
    assert!(
        missing.to_string().contains("no Page `nope.md`"),
        "{missing}"
    );
    assert!(out.to_string().contains("leads outside Space"), "{out}");
    assert_eq!(std::fs::read_dir(outside.path()).unwrap().count(), 0);
}

#[test]
fn page_images() {
    let env = TempSpace::new();
    env.put("notes/Cache layer.md", &block("page-images", "Input"));
    for file in ["notes/assets/cache-layer-1.png", "shared/flow chart.png"] {
        let path = env.dir().join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, PNG).unwrap();
    }
    let spaces = env.spaces();

    let images = spaces
        .default_space()
        .page_images("notes/Cache layer.md")
        .unwrap();

    let expected: Vec<String> = block("page-images", "Reads as")
        .lines()
        .filter_map(|l| l.trim().strip_prefix("- ").map(str::to_string))
        .collect();
    let paths: Vec<&str> = images.iter().map(|i| i.path.as_str()).collect();
    assert_eq!(paths, expected);
    assert_eq!(
        images[0].file,
        env.dir().join("notes/assets/cache-layer-1.png")
    );
}

#[cfg(unix)]
#[test]
fn page_images_skip_a_symlink_out_of_the_space() {
    let env = TempSpace::new();
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("secret.png"), PNG).unwrap();
    std::os::unix::fs::symlink(outside.path(), env.dir().join("ext")).unwrap();
    env.put("a.md", "![](ext/secret.png)\n");
    let spaces = env.spaces();

    assert!(
        spaces
            .default_space()
            .page_images("a.md")
            .unwrap()
            .is_empty()
    );
}

#[test]
fn reading_an_image_of_a_page_gives_its_bytes_and_type() {
    let env = TempSpace::new();
    env.put("notes/a.md", "![](assets/a-1.png)\n");
    let spaces = env.spaces();
    let space = spaces.default_space();
    space.save_image("notes/a.md", "png", PNG).unwrap();
    std::fs::write(env.dir().join("notes/x.md.txt"), "text").unwrap();

    let image = space.read_image("notes/a.md", "assets/a-1.png").unwrap();
    let escaped = space.read_image("notes/a", "assets/a%2D1.png").unwrap();
    let not_image = space.read_image("notes/a.md", "x.md.txt").unwrap_err();
    let outside = space.read_image("notes/a.md", "../../x.png").unwrap_err();
    let remote = space
        .read_image("notes/a.md", "https://example.com/x.png")
        .unwrap_err();

    assert_eq!(image.mime, "image/png");
    assert_eq!(image.bytes, PNG);
    assert_eq!(escaped.bytes, PNG);
    assert!(matches!(not_image, AssetError::Kind { .. }), "{not_image}");
    assert!(matches!(outside, AssetError::NotLocal { .. }), "{outside}");
    assert!(matches!(remote, AssetError::NotLocal { .. }), "{remote}");
}
